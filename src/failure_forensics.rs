use crate::models::TextSpan;
use crate::tts_engine::piper_input_text;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const FAILURE_LOG_NAME: &str = "piper-failures.jsonl";

#[derive(Debug, PartialEq, Serialize)]
pub struct SegmentContext {
    pub segment_index: usize,
    pub span_start: usize,
    pub span_end: usize,
    pub original_text: String,
    pub piper_input: String,
}

#[derive(Serialize)]
pub struct FailureBundle {
    pub run_id: u64,
    pub failure_kind: String,
    pub produced_segments: usize,
    pub expected_segments: usize,
    pub status_code: Option<i32>,
    pub piper_stderr_tail: String,
    pub segments: Vec<SegmentContext>,
}

pub fn segment_window(text: &str, spans: &[TextSpan], failed_index: usize) -> Vec<SegmentContext> {
    let start = failed_index.saturating_sub(1);
    let end = failed_index.saturating_add(2).min(spans.len());
    spans[start..end]
        .iter()
        .enumerate()
        .map(|(offset, span)| {
            let original_text = text[span.start..span.end].to_string();
            SegmentContext {
                segment_index: start + offset + 1,
                span_start: span.start,
                span_end: span.end,
                piper_input: piper_input_text(&original_text),
                original_text,
            }
        })
        .collect()
}

pub fn default_failure_log_path() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp"))
        .join(".local/share/piper-reader/diagnostics")
        .join(FAILURE_LOG_NAME)
}

pub fn append_failure_bundle(path: &Path, bundle: &FailureBundle) -> io::Result<()> {
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(directory)?;
    #[cfg(unix)]
    fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;

    #[cfg(unix)]
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    #[cfg(not(unix))]
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;

    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    serde_json::to_writer(&mut file, bundle).map_err(io::Error::other)?;
    file.write_all(b"\n")
}

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_bundle_is_owner_only_jsonl() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(FAILURE_LOG_NAME);
        let bundle = FailureBundle {
            run_id: 9,
            failure_kind: "nonzero_exit".to_string(),
            produced_segments: 2,
            expected_segments: 4,
            status_code: Some(1),
            piper_stderr_tail: "Piper detail".to_string(),
            segments: vec![],
        };

        append_failure_bundle(&path, &bundle).unwrap();

        let written = fs::read_to_string(&path).unwrap();
        assert!(written.contains("\"run_id\":9"));
        assert!(written.ends_with('\n'));
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
