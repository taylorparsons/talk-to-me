use crate::models::{TextSpan, TimedSegment};
use std::time::Duration;

/// Split text into sentences at punctuation boundaries (. ! ?).
/// The delimiter is included in the preceding sentence.
/// Empty segments from consecutive delimiters or leading/trailing whitespace are excluded.
/// Returns byte-offset spans for each sentence in the original text.
pub fn split_sentences(text: &str) -> Vec<TextSpan> {
    if text.is_empty() {
        return Vec::new();
    }

    let mut spans = Vec::new();
    let mut segment_start: Option<usize> = None;

    let bytes = text.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let ch = bytes[i];
        let is_delimiter = ch == b'.' || ch == b'!' || ch == b'?';

        if segment_start.is_none() {
            // Look for start of a non-empty segment
            if !ch.is_ascii_whitespace() || is_delimiter {
                if is_delimiter {
                    // A delimiter at start when no content: skip it
                    // But only if it's truly whitespace-like (newline) or
                    // we haven't started a segment yet. For consistency,
                    // treat a lone delimiter at start as nothing.
                    i += 1;
                    continue;
                }
                segment_start = Some(i);
            } else {
                // Leading whitespace before first real content - include it
                // Actually, let's find the first non-whitespace or delimiter
                segment_start = Some(i);
            }
        }

        if is_delimiter && segment_start.is_some() {
            // End the current segment including this delimiter
            let start = segment_start.unwrap();
            let end = i + 1;
            // Check if segment is not just whitespace
            let segment_text = &text[start..end];
            if !segment_text.trim().is_empty() {
                spans.push(TextSpan { start, end });
            }
            segment_start = None;
        }

        i += 1;
    }

    // Handle trailing segment (no terminal delimiter)
    if let Some(start) = segment_start {
        let segment_text = &text[start..text.len()];
        if segment_text.chars().any(char::is_alphanumeric) {
            spans.push(TextSpan {
                start,
                end: text.len(),
            });
        }
    }

    spans
}

/// Return the selected sentence and every sentence after it using byte offsets
/// from the unchanged full document. The selected span must exactly match a
/// sentence boundary from [`split_sentences`].
pub fn sentence_suffix(text: &str, selected: &TextSpan) -> Option<Vec<TextSpan>> {
    let spans = split_sentences(text);
    let selected_index = spans.iter().position(|span| span == selected)?;
    Some(spans.into_iter().skip(selected_index).collect())
}

/// Estimate timing for segments based on proportional character count.
/// Assigns each sentence a duration proportional to its character count relative to total.
/// First segment starts at zero, segments are contiguous, last segment ends at total_duration.
pub fn estimate_timing(
    spans: &[TextSpan],
    text: &str,
    total_duration: Duration,
) -> Vec<TimedSegment> {
    if spans.is_empty() {
        return Vec::new();
    }

    let total_chars: usize = spans.iter().map(|s| text[s.start..s.end].len()).sum();
    if total_chars == 0 {
        return Vec::new();
    }

    let total_nanos = total_duration.as_nanos() as f64;
    let mut segments = Vec::with_capacity(spans.len());
    let mut current_time = Duration::ZERO;

    for (i, span) in spans.iter().enumerate() {
        let segment_text = &text[span.start..span.end];
        let char_count = segment_text.len();

        let duration = if i == spans.len() - 1 {
            // Last segment gets remainder to avoid rounding errors
            total_duration - current_time
        } else {
            let proportion = char_count as f64 / total_chars as f64;
            Duration::from_nanos((proportion * total_nanos) as u64)
        };

        let end_time = current_time + duration;

        segments.push(TimedSegment {
            text: segment_text.to_string(),
            span: span.clone(),
            start_time: current_time,
            end_time,
        });

        current_time = end_time;
    }

    segments
}

/// Text position tracker that uses binary search to map playback position to text segments.
pub struct TextPositionTracker {
    segments: Vec<TimedSegment>,
    current_index: Option<usize>,
}

impl TextPositionTracker {
    pub fn new() -> Self {
        Self {
            segments: Vec::new(),
            current_index: None,
        }
    }

    /// Load timing data for a new synthesis result (bulk load).
    pub fn load_timing_data(&mut self, segments: Vec<TimedSegment>) {
        self.segments = segments;
        self.current_index = None;
    }

    /// Append a single segment incrementally (used in streaming mode).
    /// Segments must be appended in chronological order.
    pub fn append_segment(&mut self, segment: TimedSegment) {
        self.segments.push(segment);
    }

    /// Update with the current playback position and return the active TextSpan.
    /// Uses binary search over the sorted TimedSegment list.
    /// Returns None if position is before first segment or at/after last segment's end.
    pub fn update(&mut self, position: Duration) -> Option<TextSpan> {
        if self.segments.is_empty() {
            return None;
        }

        // Check bounds
        if position < self.segments[0].start_time {
            self.current_index = None;
            return None;
        }
        if position >= self.segments.last().unwrap().end_time {
            self.current_index = None;
            return None;
        }

        // Binary search: find the segment where start_time <= position < end_time
        let idx = self
            .segments
            .binary_search_by(|seg| {
                if position < seg.start_time {
                    std::cmp::Ordering::Greater
                } else if position >= seg.end_time {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .ok()?;

        self.current_index = Some(idx);
        Some(self.segments[idx].span.clone())
    }

    /// Reset the tracker state.
    pub fn reset(&mut self) {
        self.segments.clear();
        self.current_index = None;
    }

    /// Get the current segment index.
    pub fn get_current_segment_index(&self) -> Option<usize> {
        self.current_index
    }
}

impl Default for TextPositionTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_sentences_excludes_trailing_closing_punctuation_without_shifting_sentence_span() {
        let text = "Read this.)";

        assert_eq!(split_sentences(text), vec![TextSpan { start: 0, end: 10 }]);
    }

    #[test]
    fn sentence_suffix_starts_at_the_selected_full_document_span() {
        let text = "Intro. Café starts. Last.";
        let selected = TextSpan { start: 6, end: 20 };

        assert_eq!(
            sentence_suffix(text, &selected),
            Some(vec![
                TextSpan { start: 6, end: 20 },
                TextSpan { start: 20, end: 26 },
            ])
        );
    }

    #[test]
    fn sentence_suffix_rejects_a_partial_or_stale_span() {
        let text = "Intro. Café starts. Last.";

        assert_eq!(sentence_suffix(text, &TextSpan { start: 7, end: 20 }), None);
    }

    #[test]
    fn paragraph_breaks_do_not_create_synthesis_spans() {
        let text = "First line\n\ncontinues here. Next sentence.";

        assert_eq!(
            split_sentences(text),
            vec![
                TextSpan { start: 0, end: 27 },
                TextSpan { start: 27, end: 42 },
            ]
        );
    }

    #[test]
    fn reset_discards_segments_from_previous_playback() {
        let mut tracker = TextPositionTracker::new();
        tracker.append_segment(TimedSegment {
            text: "first read.".to_string(),
            span: TextSpan { start: 0, end: 11 },
            start_time: Duration::ZERO,
            end_time: Duration::from_secs(1),
        });

        tracker.reset();

        assert_eq!(tracker.update(Duration::from_millis(500)), None);
    }
}
