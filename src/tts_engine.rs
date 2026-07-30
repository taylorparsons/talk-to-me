use crate::models::{AudioBuffer, StreamingChunk, TextSpan, TimedSegment, VoiceInfo};
use crate::text_tracker::split_sentences;
use anyhow::{bail, Context, Result};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

/// Maximum stderr output to include in error messages.
const MAX_STDERR_LEN: usize = 2048;

/// Activity timeout in seconds — if no data arrives from Piper for this long, assume it's stuck.
/// This is generous to cover the initial model load time.
const ACTIVITY_TIMEOUT_SECS: u64 = 60;

/// Check if the Piper binary exists and is executable.
pub fn is_piper_available(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = path.metadata() {
            let permissions = metadata.permissions();
            return permissions.mode() & 0o111 != 0;
        }
        false
    }

    #[cfg(not(unix))]
    {
        path.exists()
    }
}

/// Locate the Piper binary by checking common paths.
pub fn get_piper_path() -> PathBuf {
    // Try `which piper` first
    if let Ok(output) = Command::new("which").arg("piper").output() {
        if output.status.success() {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                return PathBuf::from(path_str);
            }
        }
    }

    let common_paths = [
        "/opt/homebrew/bin/piper",
        "/usr/local/bin/piper",
        "/usr/bin/piper",
    ];

    for p in &common_paths {
        let path = PathBuf::from(p);
        if is_piper_available(&path) {
            return path;
        }
    }

    // Default fallback
    PathBuf::from("piper")
}

/// Synthesize text in a streaming fashion using a SINGLE Piper process.
///
/// All sentences are fed to one Piper invocation via stdin. The raw PCM output
/// is read incrementally from stdout, and sentence boundaries are estimated
/// proportionally by character count. This avoids the per-sentence model load
/// penalty (10-20+ seconds) since the model only loads once.
///
/// As each sentence's estimated audio is accumulated, a `StreamingChunk::SentenceReady`
/// is sent on `chunk_tx`. When all audio is received, `StreamingChunk::Done` is sent.
/// If Piper fails, `StreamingChunk::Error` is sent.
pub fn synthesize_streaming(
    text: &str,
    voice: &VoiceInfo,
    length_scale: f32,
    chunk_tx: Sender<StreamingChunk>,
) -> Result<()> {
    // Validate input
    if text.trim().is_empty() {
        let _ = chunk_tx.send(StreamingChunk::Error(
            "Text is empty or contains only whitespace".to_string(),
        ));
        let _ = chunk_tx.send(StreamingChunk::Done);
        return Ok(());
    }

    let piper_path = get_piper_path();
    if !is_piper_available(&piper_path) {
        let _ = chunk_tx.send(StreamingChunk::Error(
            "Piper CLI binary not found or not executable.".to_string(),
        ));
        let _ = chunk_tx.send(StreamingChunk::Done);
        return Ok(());
    }

    // Split text into sentences
    let spans = split_sentences(text);
    if spans.is_empty() {
        let _ = chunk_tx.send(StreamingChunk::Error(
            "No valid sentences found in text".to_string(),
        ));
        let _ = chunk_tx.send(StreamingChunk::Done);
        return Ok(());
    }

    synthesize_single_process(text, voice, length_scale, &spans, &chunk_tx)
}

/// Core implementation: spawn one Piper process, feed all text, read PCM incrementally.
fn synthesize_single_process(
    text: &str,
    voice: &VoiceInfo,
    length_scale: f32,
    spans: &[TextSpan],
    chunk_tx: &Sender<StreamingChunk>,
) -> Result<()> {
    let piper_path = get_piper_path();

    let sample_rate: u32 = 22050;
    let channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let bytes_per_sample = (bits_per_sample / 8) as usize * channels as usize; // 2

    // Spawn a single Piper process with --output-raw
    let mut child = Command::new(&piper_path)
        .arg("--model")
        .arg(voice.model_path.to_str().unwrap_or(""))
        .arg("--config")
        .arg(voice.config_path.to_str().unwrap_or(""))
        .arg("--length-scale")
        .arg(format!("{}", length_scale))
        .arg("--output-raw")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Failed to spawn Piper CLI process")?;

    // Write all sentence text to stdin in a separate thread (to avoid deadlock with stdout reading)
    let stdin = child.stdin.take().unwrap();
    let sentences_for_stdin: Vec<String> = spans
        .iter()
        .map(|span| text[span.start..span.end].trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let stdin_thread = std::thread::spawn(move || {
        let mut stdin = stdin;
        for sentence in &sentences_for_stdin {
            // Piper processes one line at a time in --output-raw mode
            let line = format!("{}\n", sentence);
            if stdin.write_all(line.as_bytes()).is_err() {
                break;
            }
        }
        // stdin drops here, closing the pipe and signaling EOF to Piper
    });

    // Take stdout for reading in a separate thread
    let stdout = child.stdout.take().unwrap();

    // Reader thread: reads raw PCM from stdout in chunks and sends via channel
    let (read_tx, read_rx) = mpsc::channel::<Vec<u8>>();
    let reader_thread = std::thread::spawn(move || {
        let mut stdout = stdout;
        let mut buf = [0u8; 8192];
        loop {
            match stdout.read(&mut buf) {
                Ok(0) => break, // EOF
                Ok(n) => {
                    if read_tx.send(buf[..n].to_vec()).is_err() {
                        break; // receiver dropped
                    }
                }
                Err(_) => break,
            }
        }
    });

    // Calculate sentence character counts for proportional splitting
    let sentence_char_counts: Vec<usize> = spans
        .iter()
        .map(|span| text[span.start..span.end].trim().len().max(1))
        .collect();

    // Estimated bytes per character of text (rough heuristic for threshold-based streaming)
    // At 22050 Hz, 16-bit mono: 44100 bytes/sec of audio
    // Average speaking rate ~12.5 chars/sec → ~3528 bytes per char at length_scale=1.0
    let estimated_bytes_per_char = 3528.0 * (length_scale as f64);

    // Calculate cumulative byte thresholds for each sentence boundary
    let mut sentence_thresholds: Vec<usize> = Vec::with_capacity(spans.len());
    let mut cumulative_chars = 0usize;
    for count in &sentence_char_counts {
        cumulative_chars += count;
        let threshold = (cumulative_chars as f64 * estimated_bytes_per_char) as usize;
        // Align to sample boundary
        let threshold = (threshold / bytes_per_sample) * bytes_per_sample;
        sentence_thresholds.push(threshold);
    }

    let activity_timeout = Duration::from_secs(ACTIVITY_TIMEOUT_SECS);
    let mut all_pcm: Vec<u8> = Vec::new();
    let mut current_sentence_idx: usize = 0;
    let mut bytes_emitted: usize = 0;
    let mut cumulative_duration = Duration::ZERO;
    let mut timed_out = false;

    // Main loop: receive PCM data with activity timeout, emit sentence chunks as thresholds are crossed
    loop {
        match read_rx.recv_timeout(activity_timeout) {
            Ok(data) => {
                all_pcm.extend_from_slice(&data);

                // Emit sentence chunks as thresholds are crossed (all except last sentence)
                while current_sentence_idx < spans.len() - 1 {
                    let threshold = sentence_thresholds[current_sentence_idx];
                    if all_pcm.len() >= threshold {
                        // Emit this sentence's audio
                        let chunk_end = threshold.min(all_pcm.len());
                        let chunk_bytes = &all_pcm[bytes_emitted..chunk_end];
                        let chunk_size = chunk_bytes.len();

                        if chunk_size > 0 {
                            let chunk_duration = Duration::from_secs_f64(
                                (chunk_size as f64)
                                    / (sample_rate as f64 * bytes_per_sample as f64),
                            );

                            let wav_data =
                                build_wav(chunk_bytes, sample_rate, channels, bits_per_sample);
                            let audio = AudioBuffer {
                                data: wav_data,
                                sample_rate,
                                channels,
                            };
                            let segment = TimedSegment {
                                text: text[spans[current_sentence_idx].start
                                    ..spans[current_sentence_idx].end]
                                    .to_string(),
                                span: spans[current_sentence_idx].clone(),
                                start_time: cumulative_duration,
                                end_time: cumulative_duration + chunk_duration,
                            };
                            cumulative_duration += chunk_duration;
                            bytes_emitted = chunk_end;

                            if chunk_tx
                                .send(StreamingChunk::SentenceReady { audio, segment })
                                .is_err()
                            {
                                // Receiver dropped — kill piper and exit
                                let _ = child.kill();
                                let _ = stdin_thread.join();
                                let _ = reader_thread.join();
                                let _ = child.wait();
                                return Ok(());
                            }
                        }
                        current_sentence_idx += 1;
                    } else {
                        break;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // No data for ACTIVITY_TIMEOUT_SECS seconds — Piper may be stuck
                let _ = child.kill();
                timed_out = true;
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // Reader thread exited — stdout EOF, Piper is done producing output
                break;
            }
        }
    }

    if timed_out {
        // If we have some buffered audio, emit what we can before reporting the error
        emit_remaining_pcm(
            &all_pcm,
            bytes_emitted,
            current_sentence_idx,
            text,
            spans,
            &sentence_char_counts,
            cumulative_duration,
            sample_rate,
            channels,
            bits_per_sample,
            bytes_per_sample,
            chunk_tx,
        );
        let _ = chunk_tx.send(StreamingChunk::Error(format!(
            "No audio data received for {} seconds — Piper may be stuck loading the model. \
             Try a smaller/faster voice model.",
            ACTIVITY_TIMEOUT_SECS
        )));
        let _ = chunk_tx.send(StreamingChunk::Done);
        let _ = stdin_thread.join();
        let _ = reader_thread.join();
        let _ = child.wait();
        return Ok(());
    }

    // Piper finished — emit remaining PCM as the last sentence(s)
    emit_remaining_pcm(
        &all_pcm,
        bytes_emitted,
        current_sentence_idx,
        text,
        spans,
        &sentence_char_counts,
        cumulative_duration,
        sample_rate,
        channels,
        bits_per_sample,
        bytes_per_sample,
        chunk_tx,
    );

    // Check if Piper exited with an error
    let _ = stdin_thread.join();
    let _ = reader_thread.join();
    let exit_status = child.wait();

    if all_pcm.is_empty() {
        // Piper produced no output — check stderr for error info
        if let Some(mut stderr) = child.stderr.take() {
            let mut stderr_buf = Vec::new();
            let _ = stderr.read_to_end(&mut stderr_buf);
            let stderr_str = String::from_utf8_lossy(&stderr_buf);
            let truncated = if stderr_str.len() > MAX_STDERR_LEN {
                &stderr_str[..MAX_STDERR_LEN]
            } else {
                &stderr_str
            };
            if !truncated.is_empty() {
                let _ = chunk_tx.send(StreamingChunk::Error(format!(
                    "Piper produced no audio. Stderr: {}",
                    truncated
                )));
            } else {
                let _ = chunk_tx.send(StreamingChunk::Error(
                    "Piper produced no audio output".to_string(),
                ));
            }
        } else {
            let _ = chunk_tx.send(StreamingChunk::Error(
                "Piper produced no audio output".to_string(),
            ));
        }
    } else if let Ok(status) = exit_status {
        if !status.success() && bytes_emitted == 0 {
            // Piper failed before producing usable output
            let _ = chunk_tx.send(StreamingChunk::Error(
                "Piper exited with an error before producing audio".to_string(),
            ));
        }
    }

    let _ = chunk_tx.send(StreamingChunk::Done);
    Ok(())
}

/// Emit any remaining buffered PCM as the last sentence chunk(s).
/// Distributes remaining audio proportionally across remaining sentences.
#[allow(clippy::too_many_arguments)]
fn emit_remaining_pcm(
    all_pcm: &[u8],
    bytes_emitted: usize,
    current_sentence_idx: usize,
    text: &str,
    spans: &[TextSpan],
    sentence_char_counts: &[usize],
    mut cumulative_duration: Duration,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
    bytes_per_sample: usize,
    chunk_tx: &Sender<StreamingChunk>,
) {
    if bytes_emitted >= all_pcm.len() || current_sentence_idx >= spans.len() {
        return;
    }

    let remaining_pcm = &all_pcm[bytes_emitted..];
    if remaining_pcm.is_empty() {
        return;
    }

    let remaining_spans = &spans[current_sentence_idx..];
    let remaining_char_counts = &sentence_char_counts[current_sentence_idx..];
    let remaining_total_chars: usize = remaining_char_counts.iter().sum();

    if remaining_total_chars == 0 {
        return;
    }

    let mut offset = 0usize;
    for (i, span) in remaining_spans.iter().enumerate() {
        let char_count = remaining_char_counts[i];
        let chunk_size = if i == remaining_spans.len() - 1 {
            // Last sentence gets all remaining bytes
            remaining_pcm.len() - offset
        } else {
            let proportion = char_count as f64 / remaining_total_chars as f64;
            let raw_size = (proportion * remaining_pcm.len() as f64) as usize;
            // Align to sample boundary
            (raw_size / bytes_per_sample) * bytes_per_sample
        };

        let chunk_size = chunk_size.min(remaining_pcm.len() - offset);

        if chunk_size > 0 {
            let chunk_bytes = &remaining_pcm[offset..offset + chunk_size];
            let chunk_duration = Duration::from_secs_f64(
                (chunk_size as f64) / (sample_rate as f64 * bytes_per_sample as f64),
            );

            let wav_data = build_wav(chunk_bytes, sample_rate, channels, bits_per_sample);
            let audio = AudioBuffer {
                data: wav_data,
                sample_rate,
                channels,
            };
            let segment = TimedSegment {
                text: text[span.start..span.end].to_string(),
                span: span.clone(),
                start_time: cumulative_duration,
                end_time: cumulative_duration + chunk_duration,
            };
            cumulative_duration += chunk_duration;
            offset += chunk_size;

            if chunk_tx
                .send(StreamingChunk::SentenceReady { audio, segment })
                .is_err()
            {
                break;
            }
        }
    }
}

/// Build a WAV file from raw PCM data.
fn build_wav(pcm_data: &[u8], sample_rate: u32, channels: u16, bits_per_sample: u16) -> Vec<u8> {
    let data_size = pcm_data.len() as u32;
    let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
    let block_align = channels * (bits_per_sample / 8);
    let file_size = 36 + data_size;

    let mut wav = Vec::with_capacity(44 + pcm_data.len());

    // RIFF header
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&file_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");

    // fmt subchunk
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // subchunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&bits_per_sample.to_le_bytes());

    // data subchunk
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    wav.extend_from_slice(pcm_data);

    wav
}

/// Wait for a child process with a timeout.
pub fn wait_with_timeout(
    child: &mut std::process::Child,
    timeout_secs: u64,
) -> Result<std::process::Output> {
    use std::thread;
    use std::time::Instant;

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // Process has exited
                let stdout = child
                    .stdout
                    .take()
                    .map(|mut s| {
                        let mut buf = Vec::new();
                        let _ = s.read_to_end(&mut buf);
                        buf
                    })
                    .unwrap_or_default();
                let stderr = child
                    .stderr
                    .take()
                    .map(|mut s| {
                        let mut buf = Vec::new();
                        let _ = s.read_to_end(&mut buf);
                        buf
                    })
                    .unwrap_or_default();

                return Ok(std::process::Output {
                    status,
                    stdout,
                    stderr,
                });
            }
            Ok(None) => {
                // Still running
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    bail!("Process timed out after {} seconds", timeout_secs);
                }
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => bail!("Error waiting for process: {}", e),
        }
    }
}
