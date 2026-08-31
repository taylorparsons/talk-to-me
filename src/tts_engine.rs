use crate::failure_forensics::{self, FailureBundle};
use crate::models::{AudioBuffer, StreamingChunk, TextSpan, TimedSegment, VoiceInfo};
use crate::playback_diagnostics::{
    Diagnostics, FailureKind, PlaybackEvent, RunId, SynthesisOutcome,
};
use crate::text_tracker::{sentence_suffix, split_sentences};
use anyhow::{bail, Context, Result};
use rodio::{Decoder, Source};
use std::fs;
use std::io::{BufRead, BufReader, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

/// Activity timeout in seconds — if no data arrives from Piper for this long, assume it's stuck.
/// This is generous to cover the initial model load time.
const ACTIVITY_TIMEOUT_SECS: u64 = 60;
const MAX_FORENSIC_STDERR_LEN: usize = 8_192;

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

/// Synthesize a complete document in a streaming fashion using one Piper process.
pub fn synthesize_streaming(
    text: &str,
    voice: &VoiceInfo,
    length_scale: f32,
    run_id: RunId,
    diagnostics: Diagnostics,
    chunk_tx: Sender<StreamingChunk>,
) -> Result<()> {
    synthesize_streaming_from(
        text,
        voice,
        length_scale,
        None,
        run_id,
        diagnostics,
        chunk_tx,
    )
}

/// Synthesize either the complete document or an exact sentence suffix.
///
/// Piper receives one sentence per input line and writes one completed WAV per
/// line while keeping the model loaded. Timed segments use media time starting
/// at zero but always retain byte offsets into the unchanged full document.
pub fn synthesize_streaming_from(
    text: &str,
    voice: &VoiceInfo,
    length_scale: f32,
    start_span: Option<TextSpan>,
    run_id: RunId,
    diagnostics: Diagnostics,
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

    let spans = match playback_spans(text, start_span.as_ref()) {
        Some(spans) => spans,
        None => {
            let _ = chunk_tx.send(StreamingChunk::Error(
                "The selected sentence is no longer available.".to_string(),
            ));
            let _ = chunk_tx.send(StreamingChunk::Done);
            return Ok(());
        }
    };
    if spans.is_empty() {
        let _ = chunk_tx.send(StreamingChunk::Error(
            "No valid sentences found in text".to_string(),
        ));
        let _ = chunk_tx.send(StreamingChunk::Done);
        return Ok(());
    }

    synthesize_single_process(
        &piper_path,
        text,
        voice,
        length_scale,
        &spans,
        run_id,
        &diagnostics,
        &chunk_tx,
    )
}

fn playback_spans(text: &str, start_span: Option<&TextSpan>) -> Option<Vec<TextSpan>> {
    match start_span {
        Some(span) => sentence_suffix(text, span),
        None => Some(split_sentences(text)),
    }
}

/// Core implementation: spawn one Piper process and stream its completed per-line WAV files.
fn synthesize_single_process(
    piper_path: &Path,
    text: &str,
    voice: &VoiceInfo,
    length_scale: f32,
    spans: &[TextSpan],
    run_id: RunId,
    diagnostics: &Diagnostics,
    chunk_tx: &Sender<StreamingChunk>,
) -> Result<()> {
    let output_dir = match tempfile::Builder::new()
        .prefix("piper-tts-reader-")
        .tempdir()
        .context("Failed to create Piper output directory")
    {
        Ok(output_dir) => output_dir,
        Err(error) => {
            record_failure_bundle(
                run_id,
                FailureKind::StartFailed,
                0,
                spans.len(),
                None,
                "",
                text,
                spans,
            );
            diagnostics.record(&PlaybackEvent::PiperFailed {
                run_id,
                kind: FailureKind::StartFailed,
                produced_segments: 0,
                expected_segments: spans.len(),
                status_code: None,
            });
            diagnostics.record(&PlaybackEvent::SynthesisFinished {
                run_id,
                produced_segments: 0,
                expected_segments: spans.len(),
                outcome: SynthesisOutcome::Failed,
            });
            let _ = chunk_tx.send(StreamingChunk::Error(error.to_string()));
            let _ = chunk_tx.send(StreamingChunk::Done);
            return Ok(());
        }
    };

    // Piper writes and closes one WAV per input line while keeping the model loaded.
    let mut child = match Command::new(piper_path)
        .arg("--model")
        .arg(voice.model_path.to_str().unwrap_or(""))
        .arg("--config")
        .arg(voice.config_path.to_str().unwrap_or(""))
        .arg("--length-scale")
        .arg(format!("{}", length_scale))
        .arg("--output-dir")
        .arg(output_dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("Failed to spawn Piper CLI process")
    {
        Ok(child) => child,
        Err(error) => {
            record_failure_bundle(
                run_id,
                FailureKind::StartFailed,
                0,
                spans.len(),
                None,
                "",
                text,
                spans,
            );
            diagnostics.record(&PlaybackEvent::PiperFailed {
                run_id,
                kind: FailureKind::StartFailed,
                produced_segments: 0,
                expected_segments: spans.len(),
                status_code: None,
            });
            diagnostics.record(&PlaybackEvent::SynthesisFinished {
                run_id,
                produced_segments: 0,
                expected_segments: spans.len(),
                outcome: SynthesisOutcome::Failed,
            });
            let _ = chunk_tx.send(StreamingChunk::Error(error.to_string()));
            let _ = chunk_tx.send(StreamingChunk::Done);
            return Ok(());
        }
    };

    diagnostics.record(&PlaybackEvent::PiperStarted {
        run_id,
        process_id: child.id(),
        expected_segments: spans.len(),
    });

    // Write all sentence text to stdin in a separate thread (to avoid deadlock with stdout reading)
    let stdin = child.stdin.take().unwrap();
    let sentences_for_stdin: Vec<String> = spans
        .iter()
        .map(|span| piper_input_text(&text[span.start..span.end]))
        .filter(|s| !s.is_empty())
        .collect();

    let stdin_thread = std::thread::spawn(move || {
        let mut stdin = stdin;
        for sentence in &sentences_for_stdin {
            // Piper processes one line at a time and writes one WAV for it.
            let line = format!("{}\n", sentence);
            if stdin.write_all(line.as_bytes()).is_err() {
                break;
            }
        }
        // stdin drops here, closing the pipe and signaling EOF to Piper
    });

    // Piper logs `Wrote <path>` only after each WAV is closed, which gives us
    // an exact and safe streaming boundary for the corresponding input span.
    let stderr = child.stderr.take().unwrap();
    let (log_tx, log_rx) = mpsc::channel::<String>();
    let stderr_thread = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines() {
            match line {
                Ok(line) => {
                    if log_tx.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    let activity_timeout = Duration::from_secs(ACTIVITY_TIMEOUT_SECS);
    let mut current_sentence_idx: usize = 0;
    let mut cumulative_duration = Duration::ZERO;
    let mut timed_out = false;
    let mut stderr_tail = String::new();
    // Each completion log maps in order to the input line Piper just synthesized.
    loop {
        match log_rx.recv_timeout(activity_timeout) {
            Ok(line) => {
                push_stderr_tail(&mut stderr_tail, &line);
                let Some(wav_path) = written_wav_path(&line) else {
                    continue;
                };
                let Some(span) = spans.get(current_sentence_idx) else {
                    continue;
                };

                let (audio, chunk_duration) = match read_wav_chunk(&wav_path) {
                    Ok(chunk) => chunk,
                    Err(error) => {
                        let _ = child.kill();
                        record_failure_bundle(
                            run_id,
                            error.kind,
                            current_sentence_idx,
                            spans.len(),
                            None,
                            &stderr_tail,
                            text,
                            spans,
                        );
                        diagnostics.record(&PlaybackEvent::PiperFailed {
                            run_id,
                            kind: error.kind,
                            produced_segments: current_sentence_idx,
                            expected_segments: spans.len(),
                            status_code: None,
                        });
                        diagnostics.record(&PlaybackEvent::SynthesisFinished {
                            run_id,
                            produced_segments: current_sentence_idx,
                            expected_segments: spans.len(),
                            outcome: SynthesisOutcome::Failed,
                        });
                        let _ = chunk_tx.send(StreamingChunk::Error(error.message));
                        let _ = chunk_tx.send(StreamingChunk::Done);
                        let _ = stdin_thread.join();
                        let _ = stderr_thread.join();
                        let _ = child.wait();
                        return Ok(());
                    }
                };
                let wav_bytes = audio.data.len();
                let segment = TimedSegment {
                    text: text[span.start..span.end].to_string(),
                    span: span.clone(),
                    start_time: cumulative_duration,
                    end_time: cumulative_duration + chunk_duration,
                };
                cumulative_duration += chunk_duration;
                current_sentence_idx += 1;

                diagnostics.record(&PlaybackEvent::SegmentReady {
                    run_id,
                    segment_index: current_sentence_idx,
                    expected_segments: spans.len(),
                    span_start: span.start,
                    span_end: span.end,
                    wav_bytes,
                    duration_ms: chunk_duration.as_millis(),
                    cumulative_ms: cumulative_duration.as_millis(),
                });

                if chunk_tx
                    .send(StreamingChunk::SentenceReady { audio, segment })
                    .is_err()
                {
                    let _ = child.kill();
                    let _ = stdin_thread.join();
                    let _ = stderr_thread.join();
                    let _ = child.wait();
                    return Ok(());
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let _ = child.kill();
                timed_out = true;
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break;
            }
        }
    }

    let _ = stdin_thread.join();
    let _ = stderr_thread.join();
    let exit_status = child.wait();

    if timed_out {
        record_failure_bundle(
            run_id,
            FailureKind::Timeout,
            current_sentence_idx,
            spans.len(),
            None,
            &stderr_tail,
            text,
            spans,
        );
        diagnostics.record(&PlaybackEvent::PiperFailed {
            run_id,
            kind: FailureKind::Timeout,
            produced_segments: current_sentence_idx,
            expected_segments: spans.len(),
            status_code: None,
        });
        diagnostics.record(&PlaybackEvent::SynthesisFinished {
            run_id,
            produced_segments: current_sentence_idx,
            expected_segments: spans.len(),
            outcome: SynthesisOutcome::Failed,
        });
        let _ = chunk_tx.send(StreamingChunk::Error(format!(
            "No completed audio received for {} seconds — Piper may be stuck loading the model. \
             Try a smaller/faster voice model.",
            ACTIVITY_TIMEOUT_SECS
        )));
        let _ = chunk_tx.send(StreamingChunk::Done);
        return Ok(());
    }

    let outcome = match exit_status {
        Ok(status) if !status.success() => {
            record_failure_bundle(
                run_id,
                FailureKind::NonzeroExit,
                current_sentence_idx,
                spans.len(),
                status.code(),
                &stderr_tail,
                text,
                spans,
            );
            diagnostics.record(&PlaybackEvent::PiperFailed {
                run_id,
                kind: FailureKind::NonzeroExit,
                produced_segments: current_sentence_idx,
                expected_segments: spans.len(),
                status_code: status.code(),
            });
            let message = format!(
                "Piper exited with code {} after {} of {} segments.",
                status
                    .code()
                    .map_or_else(|| "an unknown status".to_string(), |code| code.to_string()),
                current_sentence_idx,
                spans.len()
            );
            let _ = chunk_tx.send(StreamingChunk::Error(message));
            SynthesisOutcome::Failed
        }
        Err(error) => {
            record_failure_bundle(
                run_id,
                FailureKind::WaitFailed,
                current_sentence_idx,
                spans.len(),
                None,
                &stderr_tail,
                text,
                spans,
            );
            diagnostics.record(&PlaybackEvent::PiperFailed {
                run_id,
                kind: FailureKind::WaitFailed,
                produced_segments: current_sentence_idx,
                expected_segments: spans.len(),
                status_code: None,
            });
            let _ = chunk_tx.send(StreamingChunk::Error(format!(
                "Failed to collect Piper process: {}",
                error
            )));
            SynthesisOutcome::Failed
        }
        Ok(_) if current_sentence_idx != spans.len() => {
            record_failure_bundle(
                run_id,
                FailureKind::PartialOutput,
                current_sentence_idx,
                spans.len(),
                None,
                &stderr_tail,
                text,
                spans,
            );
            diagnostics.record(&PlaybackEvent::PiperFailed {
                run_id,
                kind: FailureKind::PartialOutput,
                produced_segments: current_sentence_idx,
                expected_segments: spans.len(),
                status_code: None,
            });
            let _ = chunk_tx.send(StreamingChunk::Error(format!(
                "Piper produced audio for {} of {} text segments",
                current_sentence_idx,
                spans.len()
            )));
            SynthesisOutcome::Failed
        }
        Ok(_) => SynthesisOutcome::Success,
    };

    diagnostics.record(&PlaybackEvent::SynthesisFinished {
        run_id,
        produced_segments: current_sentence_idx,
        expected_segments: spans.len(),
        outcome,
    });

    let _ = chunk_tx.send(StreamingChunk::Done);
    Ok(())
}

pub(crate) fn piper_input_text(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn record_failure_bundle(
    run_id: RunId,
    kind: FailureKind,
    produced_segments: usize,
    expected_segments: usize,
    status_code: Option<i32>,
    piper_stderr_tail: &str,
    text: &str,
    spans: &[TextSpan],
) {
    let bundle = FailureBundle {
        run_id: run_id.0,
        failure_kind: kind.as_str().to_string(),
        produced_segments,
        expected_segments,
        status_code,
        piper_stderr_tail: piper_stderr_tail.to_string(),
        segments: failure_forensics::segment_window(text, spans, produced_segments),
    };
    let _ = failure_forensics::append_failure_bundle(
        &failure_forensics::default_failure_log_path(),
        &bundle,
    );
}

fn push_stderr_tail(tail: &mut String, line: &str) {
    if !tail.is_empty() {
        tail.push('\n');
    }
    tail.push_str(line);
    while tail.len() > MAX_FORENSIC_STDERR_LEN {
        let mut split_at = tail.len() - MAX_FORENSIC_STDERR_LEN;
        while split_at < tail.len() && !tail.is_char_boundary(split_at) {
            split_at += 1;
        }
        tail.drain(..split_at);
    }
}

fn written_wav_path(line: &str) -> Option<PathBuf> {
    line.split_once("Wrote ")
        .map(|(_, path)| PathBuf::from(path.trim()))
}

struct WavChunkError {
    kind: FailureKind,
    message: String,
}

fn read_wav_chunk(path: &Path) -> std::result::Result<(AudioBuffer, Duration), WavChunkError> {
    let data = fs::read(path).map_err(|error| WavChunkError {
        kind: FailureKind::WavRead,
        message: format!(
            "Failed to read Piper WAV output {}: {}",
            path.display(),
            error
        ),
    })?;
    let decoder = Decoder::new(Cursor::new(data.clone())).map_err(|error| WavChunkError {
        kind: FailureKind::WavDecode,
        message: format!(
            "Failed to decode Piper WAV output {}: {}",
            path.display(),
            error
        ),
    })?;
    let duration = decoder.total_duration().ok_or_else(|| WavChunkError {
        kind: FailureKind::WavDuration,
        message: format!("Piper WAV output has no duration: {}", path.display()),
    })?;
    let sample_rate = decoder.sample_rate();
    let channels = decoder.channels();

    Ok((
        AudioBuffer {
            data,
            sample_rate,
            channels,
        },
        duration,
    ))
}

/// Build a WAV file from raw PCM data.
#[cfg(test)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Quality;
    use crate::playback_diagnostics::{
        DiagnosticSink, Diagnostics, FailureKind, PlaybackEvent, RunId, SynthesisOutcome,
    };
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct RecordingSink {
        events: Mutex<Vec<PlaybackEvent>>,
    }

    impl DiagnosticSink for RecordingSink {
        fn record(&self, event: &PlaybackEvent) {
            self.events.lock().unwrap().push(event.clone());
        }
    }

    fn recording_diagnostics() -> (Diagnostics, Arc<RecordingSink>) {
        let sink = Arc::new(RecordingSink::default());
        (Diagnostics::new(sink.clone()), sink)
    }

    #[test]
    fn piper_input_text_collapses_paragraph_whitespace() {
        assert_eq!(
            piper_input_text("First line\n\ncontinues here."),
            "First line continues here."
        );
    }

    #[test]
    fn failure_context_keeps_only_adjacent_segments() {
        let text = "One. Two. Three. Four. Five.";
        let spans = split_sentences(text);

        let context = crate::failure_forensics::segment_window(text, &spans, 2);

        assert_eq!(context.len(), 3);
        assert_eq!(context[0].segment_index, 2);
        assert_eq!(context[1].segment_index, 3);
        assert_eq!(context[2].segment_index, 4);
        assert_eq!(context[1].original_text, " Three.");
        assert_eq!(context[1].piper_input, "Three.");
    }

    #[test]
    fn selected_playback_spans_begin_at_the_requested_sentence() {
        let text = "Intro.\nCafé starts.\nLast.";
        let all_spans = split_sentences(text);

        assert_eq!(
            playback_spans(text, Some(&all_spans[1])),
            Some(vec![all_spans[1].clone(), all_spans[2].clone()])
        );
    }

    #[test]
    fn selected_sentence_suffix_keeps_full_document_offsets() {
        let temp = tempfile::tempdir().unwrap();
        let pcm = vec![0_u8; 44_100];
        let wav_path = temp.path().join("sentence.wav");
        fs::write(&wav_path, build_wav(&pcm, 22_050, 1, 16)).unwrap();

        let fake_piper = temp.path().join("fake-piper");
        let script = format!(
            "#!/bin/sh\n\
             output_dir=''\n\
             while [ \"$#\" -gt 0 ]; do\n\
               case \"$1\" in\n\
                 --output-dir) output_dir=\"$2\"; shift 2 ;;\n\
                 *) shift ;;\n\
               esac\n\
             done\n\
             while IFS= read -r line; do :; done\n\
             /bin/cp '{}' \"$output_dir/100.wav\"\n\
             echo \"INFO:__main__:Wrote $output_dir/100.wav\" >&2\n\
             /bin/cp '{}' \"$output_dir/200.wav\"\n\
             echo \"INFO:__main__:Wrote $output_dir/200.wav\" >&2\n",
            wav_path.display(),
            wav_path.display(),
        );
        fs::write(&fake_piper, script).unwrap();
        let mut permissions = fs::metadata(&fake_piper).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&fake_piper, permissions).unwrap();

        let text = "Intro.\nCafé starts.\nLast.";
        let all_spans = split_sentences(text);
        let selected_spans = sentence_suffix(text, &all_spans[1]).unwrap();
        let selected = all_spans[1].clone();
        let voice = VoiceInfo {
            name: "test".to_string(),
            language: "en".to_string(),
            quality: Quality::Medium,
            model_path: temp.path().join("fake.onnx"),
            config_path: temp.path().join("fake.onnx.json"),
        };
        let (tx, rx) = mpsc::channel();

        let (diagnostics, _sink) = recording_diagnostics();
        synthesize_single_process(
            &fake_piper,
            text,
            &voice,
            1.0,
            &selected_spans,
            RunId(40),
            &diagnostics,
            &tx,
        )
        .unwrap();

        let segments: Vec<TimedSegment> = rx
            .try_iter()
            .filter_map(|chunk| match chunk {
                StreamingChunk::SentenceReady { segment, .. } => Some(segment),
                _ => None,
            })
            .collect();
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].start_time, Duration::ZERO);
        assert_eq!(segments[0].span, selected);
        assert_eq!(segments[0].text, text[selected.start..selected.end]);
        assert_eq!(segments[1].span, all_spans[2]);
    }

    #[test]
    fn streaming_timing_uses_each_piper_utterances_real_wav_duration() {
        let temp = tempfile::tempdir().unwrap();
        let pcm_one_second = vec![0_u8; 44_100];
        let pcm_three_seconds = vec![0_u8; 132_300];
        let pcm_one_path = temp.path().join("one.pcm");
        let pcm_three_path = temp.path().join("three.pcm");
        let wav_one_path = temp.path().join("one.wav");
        let wav_three_path = temp.path().join("three.wav");
        fs::write(&pcm_one_path, &pcm_one_second).unwrap();
        fs::write(&pcm_three_path, &pcm_three_seconds).unwrap();
        fs::write(&wav_one_path, build_wav(&pcm_one_second, 22_050, 1, 16)).unwrap();
        fs::write(
            &wav_three_path,
            build_wav(&pcm_three_seconds, 22_050, 1, 16),
        )
        .unwrap();

        let fake_piper = temp.path().join("fake-piper");
        let script = format!(
            "#!/bin/sh\n\
             output_dir=''\n\
             raw=0\n\
             while [ \"$#\" -gt 0 ]; do\n\
               case \"$1\" in\n\
                 --output-dir) output_dir=\"$2\"; shift 2 ;;\n\
                 --output-raw) raw=1; shift ;;\n\
                 *) shift ;;\n\
               esac\n\
             done\n\
             while IFS= read -r line; do :; done\n\
             if [ \"$raw\" -eq 1 ]; then\n\
               /bin/cat '{}' '{}'\n\
             else\n\
               /bin/cp '{}' \"$output_dir/100.wav\"\n\
               echo \"INFO:__main__:Wrote $output_dir/100.wav\" >&2\n\
               /bin/cp '{}' \"$output_dir/200.wav\"\n\
               echo \"INFO:__main__:Wrote $output_dir/200.wav\" >&2\n\
             fi\n",
            pcm_one_path.display(),
            pcm_three_path.display(),
            wav_one_path.display(),
            wav_three_path.display(),
        );
        fs::write(&fake_piper, script).unwrap();
        let mut permissions = fs::metadata(&fake_piper).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&fake_piper, permissions).unwrap();

        let text = "aaaa.\nbbbb.";
        let spans = split_sentences(text);
        let voice = VoiceInfo {
            name: "test".to_string(),
            language: "en".to_string(),
            quality: Quality::Medium,
            model_path: temp.path().join("fake.onnx"),
            config_path: temp.path().join("fake.onnx.json"),
        };
        let (tx, rx) = mpsc::channel();

        let (diagnostics, sink) = recording_diagnostics();
        synthesize_single_process(
            &fake_piper,
            text,
            &voice,
            1.0,
            &spans,
            RunId(41),
            &diagnostics,
            &tx,
        )
        .unwrap();

        let durations: Vec<Duration> = rx
            .try_iter()
            .filter_map(|chunk| match chunk {
                StreamingChunk::SentenceReady { segment, .. } => {
                    Some(segment.end_time - segment.start_time)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            durations,
            vec![Duration::from_secs(1), Duration::from_secs(3)]
        );
        let events = sink.events.lock().unwrap();
        assert!(matches!(
            events.first(),
            Some(PlaybackEvent::PiperStarted {
                run_id: RunId(41),
                expected_segments: 2,
                ..
            })
        ));
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, PlaybackEvent::SegmentReady { .. }))
                .count(),
            2
        );
        assert!(matches!(
            events.last(),
            Some(PlaybackEvent::SynthesisFinished {
                run_id: RunId(41),
                produced_segments: 2,
                expected_segments: 2,
                outcome: SynthesisOutcome::Success,
            })
        ));
        assert!(!format!("{events:?}").contains(text));
    }

    #[test]
    fn partial_piper_output_is_categorized_without_logging_input_text() {
        let temp = tempfile::tempdir().unwrap();
        let wav_path = temp.path().join("sentence.wav");
        fs::write(&wav_path, build_wav(&vec![0_u8; 44_100], 22_050, 1, 16)).unwrap();
        let fake_piper = temp.path().join("fake-piper");
        let script = format!(
            "#!/bin/sh\n\
             output_dir=''\n\
             while [ \"$#\" -gt 0 ]; do\n\
               case \"$1\" in\n\
                 --output-dir) output_dir=\"$2\"; shift 2 ;;\n\
                 *) shift ;;\n\
               esac\n\
             done\n\
             while IFS= read -r line; do :; done\n\
             /bin/cp '{}' \"$output_dir/100.wav\"\n\
             echo \"INFO:__main__:Wrote $output_dir/100.wav\" >&2\n",
            wav_path.display(),
        );
        fs::write(&fake_piper, script).unwrap();
        let mut permissions = fs::metadata(&fake_piper).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&fake_piper, permissions).unwrap();

        let text = "private first sentence. private second sentence.";
        let spans = split_sentences(text);
        let voice = VoiceInfo {
            name: "test".to_string(),
            language: "en".to_string(),
            quality: Quality::Medium,
            model_path: temp.path().join("fake.onnx"),
            config_path: temp.path().join("fake.onnx.json"),
        };
        let (tx, _rx) = mpsc::channel();
        let (diagnostics, sink) = recording_diagnostics();

        synthesize_single_process(
            &fake_piper,
            text,
            &voice,
            1.0,
            &spans,
            RunId(42),
            &diagnostics,
            &tx,
        )
        .unwrap();

        let events = sink.events.lock().unwrap();
        assert!(events.iter().any(|event| matches!(
            event,
            PlaybackEvent::PiperFailed {
                kind: FailureKind::PartialOutput,
                produced_segments: 1,
                expected_segments: 2,
                ..
            }
        )));
        assert!(matches!(
            events.last(),
            Some(PlaybackEvent::SynthesisFinished {
                outcome: SynthesisOutcome::Failed,
                ..
            })
        ));
        assert!(!format!("{events:?}").contains("private"));
    }

    #[test]
    fn nonzero_piper_exit_returns_a_metadata_only_error() {
        let temp = tempfile::tempdir().unwrap();
        let fake_piper = temp.path().join("fake-piper");
        fs::write(
            &fake_piper,
            "#!/bin/sh\necho 'raw Piper stderr must not reach the UI' >&2\nexit 1\n",
        )
        .unwrap();
        let mut permissions = fs::metadata(&fake_piper).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&fake_piper, permissions).unwrap();

        let text = "private sentence one. private sentence two.";
        let spans = split_sentences(text);
        let voice = VoiceInfo {
            name: "test".to_string(),
            language: "en".to_string(),
            quality: Quality::Medium,
            model_path: temp.path().join("fake.onnx"),
            config_path: temp.path().join("fake.onnx.json"),
        };
        let (tx, rx) = mpsc::channel();
        let (diagnostics, _sink) = recording_diagnostics();

        synthesize_single_process(
            &fake_piper,
            text,
            &voice,
            1.0,
            &spans,
            RunId(43),
            &diagnostics,
            &tx,
        )
        .unwrap();

        let chunks = rx.try_iter().collect::<Vec<_>>();
        assert!(matches!(
            chunks.first(),
            Some(StreamingChunk::Error(message))
                if message == "Piper exited with code 1 after 0 of 2 segments."
        ));
        assert!(matches!(chunks.last(), Some(StreamingChunk::Done)));
    }

    #[test]
    fn piper_start_failure_is_categorized_and_closes_the_stream() {
        let temp = tempfile::tempdir().unwrap();
        let text = "private sentence.";
        let spans = split_sentences(text);
        let voice = VoiceInfo {
            name: "test".to_string(),
            language: "en".to_string(),
            quality: Quality::Medium,
            model_path: temp.path().join("fake.onnx"),
            config_path: temp.path().join("fake.onnx.json"),
        };
        let (tx, rx) = mpsc::channel();
        let (diagnostics, sink) = recording_diagnostics();

        synthesize_single_process(
            &temp.path().join("missing-piper"),
            text,
            &voice,
            1.0,
            &spans,
            RunId(43),
            &diagnostics,
            &tx,
        )
        .unwrap();

        let events = sink.events.lock().unwrap();
        assert!(matches!(
            events.first(),
            Some(PlaybackEvent::PiperFailed {
                kind: FailureKind::StartFailed,
                produced_segments: 0,
                expected_segments: 1,
                ..
            })
        ));
        assert!(matches!(
            events.last(),
            Some(PlaybackEvent::SynthesisFinished {
                outcome: SynthesisOutcome::Failed,
                ..
            })
        ));
        let chunks = rx.try_iter().collect::<Vec<_>>();
        assert!(matches!(chunks.first(), Some(StreamingChunk::Error(_))));
        assert!(matches!(chunks.last(), Some(StreamingChunk::Done)));
        assert!(!format!("{events:?}").contains("private"));
    }
}
