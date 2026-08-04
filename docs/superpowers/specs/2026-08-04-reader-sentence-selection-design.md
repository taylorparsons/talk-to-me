# Reader sentence selection design

Date: 2026-08-04

Feature: `20260803-reader-focused-layout`

Requirement: FR-015

Sources: CR-20260804-1014, CR-20260804-1056, CR-20260804-1058, D-20260804-1106

## Goal

Let a user move an active or paused read to the beginning of any sentence visible in the read-along panel without making an accidental click interrupt speech.

## Interaction

Each sentence in the read-along panel is a single-click target. The sentence currently being spoken keeps its yellow highlight. Clicking another sentence gives that destination a separate selection treatment and opens a confirmation dialog containing a short preview of the complete selected sentence.

The dialog offers `Move here` and `Keep reading`. It can also be dismissed with its close control or Escape. The dialog does not pause active audio. `Keep reading`, close, and Escape clear the proposed destination without changing playback. If playback was paused before selection, cancellation leaves it paused.

`Move here` stops the current audio queue and synthesis stream, resets timing state, and starts a new playback run at the beginning of the selected sentence. It follows the existing Play behavior by collapsing the control pocket and enabling read-along follow mode.

## Playback and text model

The proposed destination is a `TextSpan` belonging to the immutable full-document snapshot displayed by the current read-along panel. Sentence splitting remains the single source of selectable boundaries.

Restarting filters synthesis input to the selected sentence and every later sentence, but it does not replace the displayed snapshot with a suffix. Timed segments retain their original full-document byte offsets while their audio times restart at zero. This preserves correct highlighting and lets the user continue scrolling through the full document.

The confirmation stores the selected span and snapshot identity. If the active snapshot changes before confirmation, the stale proposal is discarded instead of applying its offsets to new text.

## State transitions

- Playing plus sentence click: keep playing and open the confirmation.
- Playing plus cancellation: keep the same audio queue, timing tracker, highlight, speed, and follow state.
- Playing plus confirmation: stop the current run and start a new run from the selected sentence.
- Paused plus sentence click: remain paused and open the confirmation.
- Paused plus cancellation: remain paused at the same position.
- Paused plus confirmation: replace the paused run and begin playing from the selected sentence.
- Playback completion while the dialog is open: the proposal remains valid for its unchanged snapshot; confirming starts a new run from the selected sentence.

## Component responsibilities

`gui.rs` renders sentence click targets, the proposed-destination treatment, and the non-blocking confirmation. It sends only confirmed spans to application state.

`app_state.rs` owns the restart transition. It validates that the span belongs to the current snapshot, stops the previous run, and launches playback from the requested sentence.

`tts_engine.rs` synthesizes the selected sentence suffix while preserving spans from the full input text. `text_tracker.rs` continues to map media time to those full-document spans without a second offset system.

## Failure handling

An invalid, stale, or non-sentence-aligned span is rejected without stopping current playback. A synthesis or playback failure after confirmation uses the existing error state and leaves no stale selected destination or timing segments.

## Verification

Automated tests will prove that:

- A click resolves to the complete containing sentence.
- Opening and cancelling the confirmation does not call a playback transition.
- A confirmed destination selects that sentence and every later sentence for synthesis.
- Restarted timed segments begin at media time zero but retain full-document byte offsets.
- Paused cancellation remains paused and paused confirmation starts the new run.
- A stale snapshot selection cannot restart playback.
- UTF-8 text before the selected sentence does not corrupt offsets or highlighting.

Manual verification will use a multi-paragraph passage to select a sentence ahead of and behind the current highlight, cancel once while listening, then confirm and verify that speech and highlighting restart together at the chosen sentence.
