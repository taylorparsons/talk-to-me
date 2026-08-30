# Tasks — Reader-focused playback layout

## NEXT
- T-003: Build, run regression tests, and visually verify the reader-focused playback layout. (Implements: FR-009, FR-010, FR-011, FR-012, FR-013, FR-014, FR-015) (Skills: athena, superpowers:verification-before-completion)

## DONE

- 2026-08-30: T-018: Excluded trailing punctuation-only spans from Piper synthesis while preserving the preceding speech-bearing span and its original byte offsets. (Implements: FR-022) (Skills: athena, superpowers:test-driven-development, superpowers:verification-before-completion)

- 2026-08-14: T-017: Pushed the verified failure-forensics change set and created an unpublished GitHub `v0.1.1` draft targeting `b8cb05c58c8893434beda6f5ae4a3fca7c9a8f4d`. (Implements: FR-021) (Skills: athena, git-workflow-automation, github:github, superpowers:verification-before-completion)

- 2026-08-13: T-016: Added owner-only failure-only JSONL bundles with bounded Piper stderr and adjacent original/normalized segment context; standard diagnostics remain metadata-only. (Implements: FR-020) (Skills: athena, superpowers:test-driven-development, superpowers:verification-before-completion)

- 2026-08-13: T-015: Added the README patch release note and published the user-authorized remote branch update. (Implements: FR-019) (Skills: athena, git-workflow-automation, superpowers:verification-before-completion)

- 2026-08-13: T-014: Stopped treating paragraph/line breaks as synthesis boundaries, normalized whitespace only in Piper input, preserved original reader spans, then deployed the verified and explicitly ad-hoc-signed release. (Implements: FR-018) (Skills: athena, superpowers:test-driven-development, superpowers:verification-before-completion)

- 2026-08-13: T-013: Installed the verified T-012 release, explicitly ad-hoc signed the user-local binary after launchd rejected the linker-only signature, restarted the LaunchAgent, and verified a running PID plus appended `app_started` log event. (Implements: FR-017) (Skills: athena, superpowers:verification-before-completion)

- 2026-08-13: T-012: Retained post-start synthesis failures until queued audio drains, then surface the terminal error with only Piper exit code and produced/expected segment counts; raw Piper stderr is no longer collected for UI output. (Implements: FR-017) (Skills: athena, superpowers:test-driven-development, superpowers:verification-before-completion)

- 2026-08-06: T-011: Implemented metadata-only playback lifecycle diagnostics (Codex), then deployed the release binary, restarted the LaunchAgent, and verified an appended smoke-test trace (run_started -> piper_started -> segment_ready -> synthesis_finished -> run_finished) with no document text logged. (Implements: FR-016) (Skills: athena, superpowers:writing-plans, superpowers:executing-plans, superpowers:test-driven-development, superpowers:verification-before-completion)

- 2026-08-05: T-010: Defined metadata-only persistent playback diagnostics, privacy boundaries, lifecycle event taxonomy, failure categories, and deployed-log acceptance. (Implements: FR-016) (Skills: athena, superpowers:brainstorming)
- 2026-08-04: T-009: Added selectable sentence spans, a non-blocking confirmation, stale-snapshot rejection, and sentence-suffix Piper playback with full-document highlighting offsets; deployed the verified release for user acceptance. (Implements: FR-015) (Skills: athena, superpowers:writing-plans, superpowers:executing-plans, superpowers:test-driven-development, superpowers:verification-before-completion)
- 2026-08-04: T-008: Defined the approved click-to-select sentence interaction, non-blocking confirmation behavior, restart data flow, and verification contract. (Implements: FR-015) (Skills: athena, superpowers:brainstorming)
- 2026-08-04: T-007: Replaced character-rate timing guesses with Piper's real per-line WAV durations and replaced wall-clock highlighting with Rodio media-position tracking across chunks, pause/resume, and speed changes. (Implements: FR-014) (Skills: athena, superpowers:systematic-debugging, superpowers:test-driven-development, superpowers:verification-before-completion)
- 2026-08-03: T-001: Replaced the full-width voice, speed, and playback rows with a collapsible left control pocket; active playback exposes a red square Stop control without opening the pocket. (Implements: FR-009) (Skills: athena, superpowers:test-driven-development)
- 2026-08-03: T-002: Replaced the fixed-height nested reader scroller with one remaining-height read-along panel with an always-visible scrollbar, top-aligned highlight following, manual scroll-ahead pause, and Return to current. (Implements: FR-010) (Skills: athena, superpowers:test-driven-development)
- 2026-08-03: T-004: Added pause/resume state, frozen playback-position tracking while paused, runtime sink-speed adjustment relative to the original Piper synthesis rate, and the revised `+`/`−` pocket contract. (Implements: FR-009, FR-011) (Skills: athena, superpowers:test-driven-development)
- 2026-08-03: T-005: Opening or pasting changed text opens the control pocket; Stop now uses the red square only during active playback and stays neutral but available while paused. (Implements: FR-012, FR-013) (Skills: athena, superpowers:test-driven-development)
- 2026-08-03: T-006: Hid the compact Stop/Pause controls while the pocket is expanded; they now render only in the closed rail. (Implements: FR-009) (Skills: athena, superpowers:test-driven-development)
