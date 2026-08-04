# Reader Sentence Selection Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a user click any sentence in the active read-along panel, keep listening during confirmation, and restart synchronized playback from that sentence only after confirmation.

**Architecture:** Sentence boundaries remain owned by `text_tracker.rs`, which will expose a validated full-document suffix. `app_state.rs` will validate snapshot identity and own the stop-and-restart transition, while `gui.rs` will own the proposed selection and non-blocking confirmation. Piper will receive only the selected suffix but will continue emitting timed spans with byte offsets into the unchanged full snapshot.

**Tech Stack:** Rust 2021, eframe/egui 0.31, Rodio 0.20, Piper CLI, standard `Arc<str>` snapshot identity, built-in Rust tests.

## Global Constraints

- Selection snaps to the complete sentence returned by the existing `split_sentences` function.
- Opening the confirmation must not pause or otherwise mutate active playback.
- Cancellation through `Keep reading`, the window close control, or Escape must preserve the current playback state.
- Confirmed playback must retain full-document UTF-8 byte offsets while media time restarts at zero.
- A proposed span from a stale snapshot must never be applied to a newer snapshot.
- No changes to voice discovery or the HTTP API.

---

### Task 1: Validate a full-document sentence suffix

**Files:**
- Modify: `src/text_tracker.rs`
- Modify: `src/tts_engine.rs`

**Interfaces:**
- Produces: `pub fn sentence_suffix(text: &str, selected: &TextSpan) -> Option<Vec<TextSpan>>`
- Consumes: existing `split_sentences(text: &str) -> Vec<TextSpan>` and `synthesize_single_process(..., spans: &[TextSpan], ...)`

- [x] **Step 1: Write the failing sentence-suffix tests**

Add tests to `src/text_tracker.rs` proving exact boundary validation and UTF-8-safe full-document offsets:

```rust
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
    assert_eq!(
        sentence_suffix(text, &TextSpan { start: 7, end: 20 }),
        None
    );
}
```

- [x] **Step 2: Run the focused tests and verify RED**

Run: `cargo test text_tracker::tests::sentence_suffix -- --nocapture`

Expected: compilation fails because `sentence_suffix` does not exist.

- [x] **Step 3: Implement exact sentence-boundary filtering**

Add this behavior to `src/text_tracker.rs`:

```rust
pub fn sentence_suffix(text: &str, selected: &TextSpan) -> Option<Vec<TextSpan>> {
    let spans = split_sentences(text);
    let selected_index = spans.iter().position(|span| span == selected)?;
    Some(spans.into_iter().skip(selected_index).collect())
}
```

- [x] **Step 4: Verify GREEN and add a Piper offset regression**

Run: `cargo test text_tracker::tests::sentence_suffix -- --nocapture`

Then add a focused `src/tts_engine.rs` test using the existing fake-Piper fixture. Pass `sentence_suffix(text, &spans[1]).unwrap()` into `synthesize_single_process` and assert that the first emitted `TimedSegment` has `start_time == Duration::ZERO`, `span == spans[1]`, and text equal to the second full-document sentence.

Run: `cargo test tts_engine::tests::selected_sentence_suffix_keeps_full_document_offsets -- --nocapture`

Expected: PASS.

- [x] **Step 5: Review Task 1 changes**

Run: `git diff --check`, then `cargo test text_tracker::tests -- --nocapture`, then `cargo test tts_engine::tests -- --nocapture`.

Expected: no whitespace errors and all focused tests pass.

---

### Task 2: Restart application playback from a validated snapshot span

**Files:**
- Modify: `src/tts_engine.rs`
- Modify: `src/app_state.rs`

**Interfaces:**
- Produces: `pub fn synthesize_streaming_from(text: &str, voice: &VoiceInfo, length_scale: f32, start: Option<TextSpan>, chunk_tx: Sender<StreamingChunk>) -> Result<()>`
- Produces: `pub fn on_play_from_sentence(&mut self, snapshot: &Arc<str>, span: TextSpan) -> bool`
- Consumes: `sentence_suffix(text, &span)` from Task 1

- [x] **Step 1: Write failing snapshot validation tests**

Add private `validated_restart_span` tests in `src/app_state.rs`:

```rust
#[test]
fn restart_accepts_an_exact_sentence_from_the_current_snapshot() {
    let snapshot: Arc<str> = Arc::from("First. Second.");
    assert_eq!(
        validated_restart_span(&snapshot, &snapshot, TextSpan { start: 6, end: 14 }),
        Some(TextSpan { start: 6, end: 14 })
    );
}

#[test]
fn restart_rejects_the_same_offsets_from_a_different_snapshot() {
    let current: Arc<str> = Arc::from("First. Second.");
    let stale: Arc<str> = Arc::from("First. Second.");
    assert_eq!(
        validated_restart_span(&current, &stale, TextSpan { start: 6, end: 14 }),
        None
    );
}
```

- [x] **Step 2: Run the focused tests and verify RED**

Run: `cargo test app_state::tests::restart_ -- --nocapture`

Expected: compilation fails because `validated_restart_span` does not exist.

- [x] **Step 3: Add snapshot and sentence validation**

Implement `validated_restart_span` so it first requires `Arc::ptr_eq(current, proposed)`, then requires `sentence_suffix(current, &span).is_some()`, and only then returns the span.

- [x] **Step 4: Refactor playback launch around an optional start span**

Extract the shared launch body from `on_play_clicked` into a private method accepting `Arc<str>` and `Option<TextSpan>`. Keep ordinary Play publishing `self.text` as a new snapshot with no start span. Add `on_play_from_sentence` with this order:

```rust
pub fn on_play_from_sentence(&mut self, snapshot: &Arc<str>, span: TextSpan) -> bool {
    let Some(span) = validated_restart_span(&self.text_snapshot, snapshot, span) else {
        return false;
    };
    let snapshot = Arc::clone(snapshot);
    self.on_stop_clicked();
    self.start_playback(snapshot, Some(span));
    matches!(self.status, AppStatus::Synthesizing { .. })
}
```

Update `synthesize_streaming` to delegate to `synthesize_streaming_from(..., None, ...)`. In `synthesize_streaming_from`, select all spans for `None` and call `sentence_suffix` for `Some(span)`. Emit the existing error and `Done` messages if a supplied span is invalid.

- [x] **Step 5: Verify application-state and engine behavior**

Run: `cargo test app_state::tests::restart_ -- --nocapture`, then `cargo test tts_engine::tests::selected_sentence_suffix_keeps_full_document_offsets -- --nocapture`.

Expected: all focused tests pass, including pointer-identity rejection and zero-based media time with full-document text offsets.

---

### Task 3: Add clickable sentences and non-blocking confirmation

**Files:**
- Modify: `src/gui.rs`

**Interfaces:**
- Consumes: `split_sentences(&state.text_snapshot)` and `AppState::on_play_from_sentence`
- Produces: `SentenceProposal { snapshot: Arc<str>, span: TextSpan }` stored by `ReaderViewState`
- Produces: selectable read-along rendering that returns both the current-highlight rectangle and an optional clicked `TextSpan`

- [x] **Step 1: Write failing proposal lifecycle tests**

Add tests in `src/gui.rs`:

```rust
#[test]
fn proposing_a_sentence_preserves_follow_state_until_confirmation() {
    let mut view = ReaderViewState::default();
    view.pause_follow();
    let snapshot: Arc<str> = Arc::from("First. Second.");
    let span = TextSpan { start: 6, end: 14 };

    view.propose_sentence(Arc::clone(&snapshot), span.clone());

    assert!(!view.follow_active);
    assert_eq!(view.proposed_sentence.as_ref().map(|p| &p.span), Some(&span));
}

#[test]
fn cancelling_a_sentence_proposal_clears_only_the_proposal() {
    let mut view = ReaderViewState::default();
    let snapshot: Arc<str> = Arc::from("First. Second.");
    view.propose_sentence(snapshot, TextSpan { start: 6, end: 14 });

    view.cancel_sentence_proposal();

    assert!(view.proposed_sentence.is_none());
    assert!(view.follow_active);
}
```

- [x] **Step 2: Run the focused tests and verify RED**

Run: `cargo test gui::tests::proposing_a_sentence -- --nocapture`, then `cargo test gui::tests::cancelling_a_sentence -- --nocapture`.

Expected: compilation fails because proposal state and methods do not exist.

- [x] **Step 3: Implement proposal state and selectable rendering**

Add a cloneable `SentenceProposal` containing the immutable snapshot and exact span. Extend `ReaderViewState` with `proposed_sentence: Option<SentenceProposal>` plus propose/cancel methods. Clear proposals when text changes, Stop is pressed, or a new Play begins.

Replace `render_highlighted_text` with sentence-aware rendering based on `split_sentences`. Render gaps as ordinary labels and each complete span as an `egui::Label` with `Sense::click()`. Keep the active sentence yellow; give the proposed destination a distinct blue underline/background treatment. Return the active response rectangle for follow scrolling and the clicked span for proposal creation.

Change read-along drag detection from `pointer.any_down()` to `pointer.is_decidedly_dragging()` so an ordinary sentence click does not disable follow mode while a real scrollbar/content drag still does.

- [x] **Step 4: Implement the non-blocking confirmation window**

After the central panel renders, show an egui confirmation window whenever a proposal exists. Preview `proposal.snapshot[proposal.span.start..proposal.span.end].trim()`. Keep the normal per-frame `state.update()` and repaint path running while the window is open.

Wire actions exactly as follows:

```rust
match action {
    Some(ProposalAction::MoveHere) => {
        if state.on_play_from_sentence(&proposal.snapshot, proposal.span) {
            self.reader_view.reset_for_next_read();
            self.reader_view.close_controls();
        }
        self.reader_view.cancel_sentence_proposal();
    }
    Some(ProposalAction::KeepReading) => self.reader_view.cancel_sentence_proposal(),
    None => {}
}
```

Treat close and Escape as `KeepReading`. Do not call pause, stop, resume, speed, or follow methods on proposal creation or cancellation.

- [x] **Step 5: Verify the GUI state tests**

Run: `cargo test gui::tests -- --nocapture`

Expected: proposal lifecycle tests and all existing pocket/follow tests pass.

---

### Task 4: Regression, release build, and installed-app acceptance

**Files:**
- Modify: `docs/specs/20260803-reader-focused-layout/tasks.md`
- Modify: `docs/specs/20260803-reader-focused-layout/notes.md` through `./scripts/owl add-note`

**Interfaces:**
- Consumes: completed Tasks 1-3 and FR-015 acceptance scenarios
- Produces: verified release binary and ATHENA evidence

- [x] **Step 1: Run formatting and the complete automated suite**

Run: `rustfmt --edition 2021 --check src/gui.rs src/app_state.rs src/text_tracker.rs src/tts_engine.rs`, then `cargo test`, `cargo build --release`, and `git diff --check`.

Expected: formatting passes, every test passes, the release binary builds, and no whitespace errors are reported.

- [x] **Step 2: Install and restart the desktop app**

Copy `target/release/piper-tts-reader` to the existing installed path `/Users/taylorparsons/.local/bin/piper-tts-reader`, restart `gui/501/com.piper-reader.agent`, and verify both binaries have identical SHA-256 hashes.

- [ ] **Step 3: Perform manual acceptance**

Use a multi-paragraph UTF-8 passage. While it is playing, scroll ahead, click a later sentence, leave the confirmation open long enough to hear speech continue, choose `Keep reading`, and verify there was no interruption. Repeat and choose `Move here`; verify speech and yellow highlighting restart together at the selected sentence. Pause, select another sentence, cancel, and verify the read remains paused. Confirm a paused selection and verify the new read begins from that sentence.

- [x] **Step 4: Close ATHENA task T-009 and record evidence**

Move T-009 to DONE with the completion date, return T-003 to IN PROGRESS for final visual acceptance, and add an Owl note listing test, build, installation, and manual evidence plus any remaining acceptance risk.

- [ ] **Step 5: Create the traceable implementation commit**

Stage only the source, tests, plan, and active ATHENA documents for this feature. Commit with:

```text
T-009: restart reading from a confirmed sentence (Feature: 20260803-reader-focused-layout)

Input: CR-20260804-1211
Decisions: D-20260804-1106
Spec: docs/specs/20260803-reader-focused-layout/spec.md
Tasks: docs/specs/20260803-reader-focused-layout/tasks.md
Notes: docs/specs/20260803-reader-focused-layout/notes.md
```

Do not push; remote publication requires a separate explicit user request.
