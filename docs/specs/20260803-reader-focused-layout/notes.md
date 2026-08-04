# Notes — Reader-focused playback layout

- 2026-08-03: The user approved a collapsible left pocket, a red-square Stop button visible during playback, a read-along panel that uses reclaimed vertical space, and manual scroll-ahead that pauses auto-follow until Return to current. (Sources: CR-20260803-1141; D-20260803-1203)
- 2026-08-03: `cargo test` passed all 8 tests and `cargo build --release` completed. The user-local launch agent now runs the new release build, is listening on `127.0.0.1:7845`, and has not exited. Automated full-screen capture was denied by macOS, so visual acceptance remains pending an on-screen check. (Sources: CR-20260803-1141; D-20260803-1203)
- 2026-08-03: The user corrected the pocket and playback contract: `+` when closed, `−` when open, Play collapses it, and Pause opens it for live speed changes before Resume. Rodio 0.20 supports the required runtime pause/resume and speed APIs. (Sources: CR-20260803-1246; D-20260803-1247)
- 2026-08-03: T-004 evidence: the added pause, control-pocket, and playback-rate regression tests passed within `cargo test` (10 total); `cargo build --release` passed; the deployed user-local binary matched the release SHA-256; the restarted launch agent returned `GET /status` = `200 OK`. Commit pending note append. (Sources: CR-20260803-1246; D-20260803-1247)
- 2026-08-03: New-text entry now also opens the pocket so setup and Play are immediately available after a paste. (Sources: CR-20260803-1301)
- 2026-08-03: The user clarified that Stop remains available while paused but uses the red square only during active playback. (Sources: CR-20260803-1302)
- 2026-08-03: T-005 evidence: `cargo test` passed all 12 tests, `cargo build --release` passed, the user-local executable matched the release SHA-256, and the restarted launch agent returned `GET /status` = `200 OK`. (Sources: CR-20260803-1301; CR-20260803-1302)
- 2026-08-03: The user refined the pocket hierarchy: compact Stop/Pause controls belong to the closed rail only and are hidden while the settings pocket is expanded. (Sources: CR-20260803-1314)
- 2026-08-03: T-006 evidence: red/green regression coverage confirmed compact playback controls close with the pocket; `cargo test` passed all 13 tests, `cargo build --release` completed, the deployed user-local executable matched the release SHA-256, and the restarted launch agent returned `GET /status` = `200 OK`. (Sources: CR-20260803-1314)

## S-20260803-1220
Skills: athena,superpowers:brainstorming,superpowers:writing-plans,superpowers:executing-plans,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Move playback controls into a compact left pocket and give read-along the remaining height

- Commands run: initial `cargo test` baseline -> 5 passed; red `cargo test gui::tests` -> failed for missing ReaderViewState and read-ahead helper; focused tests -> 3 passed; full `cargo test` -> 8 passed; `cargo build --release` -> completed.
- Deployment: installed the release binary at `/Users/taylorparsons/.local/bin/piper-tts-reader` and restarted `com.piper-reader.agent`.
- Commit: f6012fe (`feat: focus playback layout on reader`).
- Decisions: D-20260803-1203.
- Risks / open questions: macOS denied automated screenshot creation, so visual acceptance is pending a user-visible check of the restarted app.

## S-20260803-1252
Skills: athena,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Move playback controls into a compact left pocket and allow paused speed changes

- Commands run: red pause test -> missing pause/resume contract; red playback-rate test -> missing rate-baseline helper; `cargo test` -> 10 passed; `cargo build --release` -> completed; matching release/user-local SHA-256 and authenticated `GET /status` -> 200 OK.
- Commits: 5c73d07 (`feat: pause playback from reader pocket`); 16e7664 (`docs: refine reader pocket controls`).
- Decisions: D-20260803-1247.
- Risks / open questions: macOS screen capture remains denied, so visual acceptance for the rendered controls remains pending an on-screen check.

## S-20260803-1304
Skills: athena,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Open the reader controls on text changes and reserve red Stop styling for active playback

- Commands run: red reader-pocket tests -> missing text-change and Stop-color helpers; `cargo test` -> 12 passed; `cargo build --release` -> completed; matching release/user-local SHA-256 and authenticated `GET /status` -> 200 OK.
- Commits: ecddd54 (`feat: open reader pocket on text changes`); d018f87 (`docs: record reader pocket entry behavior`).
- Decisions: none; the user specified the interaction directly.
- Risks / open questions: macOS screen capture remains denied, so visual acceptance is pending an on-screen check.

## S-20260803-1318
Skills: athena,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Keep compact playback controls only in the closed reader rail

- Commands run: `cargo test` -> 13 passed; `cargo build --release` -> completed (with 8 pre-existing warnings); release/user-local SHA-256 comparison -> matched; restarted `com.piper-reader.agent` -> running; authenticated `GET /status` -> 200 OK.
- Commit: 5e2d6d2 (`T-006: hide compact controls in open pocket`).
- Decisions: none; the user specified the interaction directly in CR-20260803-1314.
- Risks / open questions: macOS screen capture remains denied, so a user-visible visual check remains pending under T-003.

## S-20260803-1407
Skills: athena
Goal: Commit all remaining changes and publish the branch

- Commands run: reviewed every remaining project change; committed the Kiro checklist and ATHENA index/request/spec/task/note records as ed836d4.
- Decisions: none.
- Risks / open questions: T-003 remains in progress because macOS screen capture is still denied; all other requested changes are committed.

## S-20260804-0935
Skills: athena, superpowers:systematic-debugging, superpowers:test-driven-development, superpowers:verification-before-completion
Goal: Keep long-text highlighting aligned with spoken audio through normal playback, pause/resume, and speed changes

- Root cause: `synthesize_single_process` assigned sentence boundaries using a fixed 3528-bytes-per-character estimate, so content-dependent duration errors compounded through long text; `AudioPlayer` separately used elapsed wall time instead of Rodio's media position.
- Red/green evidence: `cargo test tts_engine::tests::streaming_timing_uses_each_piper_utterances_real_wav_duration -- --exact --nocapture` failed with `[400ms, 3.6s]` instead of `[1s, 3s]`, then passed after using Piper's per-line WAV outputs; the two audio-position tests failed before sink media tracking and passed after it.
- Commands run: installed Piper `--output-dir` smoke -> two `Wrote` events and WAV durations 1.428027s/5.259320s; `rustfmt --edition 2021 --check src/audio_player.rs src/tts_engine.rs` -> pass; `cargo test` -> 16 passed, 0 failed; `cargo build --release` -> pass; `git diff --check` -> pass.
- Deployment: release and `/Users/taylorparsons/.local/bin/piper-tts-reader` SHA-256 both `ee298564545f61696164d9cde2bff2eb820f4ecd50393bf78e1c0cd14990838a`; LaunchAgent restarted at PID 36198; localhost `/status` returned HTTP 200 idle.
- Decisions: D-20260804-0922.
- Risks / open questions: user acceptance on the reported long passage remains part of T-003 visual verification; the build still reports eight pre-existing warnings unrelated to this fix.

## S-20260804-0936
Skills: athena
Goal: Record the T-007 implementation commit

- Commit: 63a20c6 — T-007 read-along/audio synchronization repair.
- Remote publication: not requested; commit remains local on `feat/arc-str-text-snapshot`.

## S-20260804-0952
Skills: athena, github:yeet, superpowers:verification-before-completion
Goal: Publish the tracking-alignment patch to the remote branch

- Input: CR-20260804-0951 requested check-in and remote publication as a patch fix.
- Commands run: `cargo test` -> 16 passed, 0 failed; `cargo build --release` -> pass; `git diff --check` -> pass.
- Publication target: `origin/feat/arc-str-text-snapshot`; push pending.
- Decisions: none; no PR requested.
- Risks / open questions: eight pre-existing compiler warnings remain unrelated to the tracking patch.

## S-20260804-0952
Skills: athena, github:yeet
Goal: Record successful remote publication of the tracking patch

- Push result: `507df9c..be0f35e  feat/arc-str-text-snapshot -> feat/arc-str-text-snapshot` succeeded.
- Tracking patch implementation commit: 63a20c6.
- Publication record commit: be0f35e.
- Remote: `origin` (`https://github.com/taylorparsons/talk-to-me.git`).
- Pull request: not created because CR-20260804-0951 requested check-in and push only.

## S-20260804-1107
Skills: athena, superpowers:brainstorming
Goal: Define confirmed sentence selection and restart behavior

- Commands run: ./scripts/owl context -> active reader-focused layout loaded; ./scripts/owl show FR-015 -> requirement and acceptance traceability resolved; git diff --check -> passed; placeholder scan -> passed.
- Decisions: D-20260804-1106.
- Risks / open questions: Implementation and runtime acceptance remain pending under T-009 and T-003. The restart must retain full-document UTF-8 byte offsets and reject stale snapshot selections.

## S-20260804-1108
Skills: athena, superpowers:brainstorming
Goal: Link the approved sentence-selection design to Git history

- Commit: a2a17ca records T-008, FR-015, the approved design, and its request/decision traceability.
- Implementation remains pending under T-009; no production code changed in this commit.

## S-20260804-1214
Skills: athena, superpowers:writing-plans
Goal: Plan implementation of confirmed sentence restart

- Commands run: implementation plan self-review -> FR-015 coverage, placeholder scan, and type/signature consistency passed; git diff --check -> passed.
- Decisions: D-20260804-1106; inline execution selected because the active session prohibits subagent delegation.
- Risks / open questions: Manual GUI acceptance remains required after automated regression and deployment.

## S-20260804-1225
Skills: athena, superpowers:writing-plans, superpowers:executing-plans, superpowers:test-driven-development, superpowers:verification-before-completion
Goal: Implement and deploy confirmed sentence restart

- Commands run: focused TDD cycles -> expected compile failures before each production API; rustfmt --edition 2021 --check src/gui.rs src/app_state.rs src/text_tracker.rs src/tts_engine.rs -> passed; cargo test -> 25 passed, 0 failed; cargo build --release -> passed; git diff --check -> passed.
- Deployment: release and /Users/taylorparsons/.local/bin/piper-tts-reader SHA-256 both c89b8a0d7b4bb54bd2cc673cd060f7a432a0838940932cb97df4be2c2752e594; LaunchAgent gui/501/com.piper-reader.agent running as PID 13803; listener on 127.0.0.1:7845 returned HTTP 403 without an allowed extension Origin, proving the installed process is serving.
- Decisions: D-20260804-1106.
- Risks / open questions: Native click/cancel/jump audio acceptance remains under T-003 for the user to exercise. Automated visual control was unavailable because macOS denied assistive access; a temporary duplicate reader process was terminated and the LaunchAgent instance remains running.

## S-20260804-1226
Skills: athena, superpowers:verification-before-completion
Goal: Link sentence-selection implementation to Git history

- Commit: 1a6f8b0 records T-009 source, regression tests, implementation plan, and ATHENA evidence.
- Remote publication: not requested; commit remains local.
- Remaining acceptance: T-003 keeps the native click/cancel/jump spoken-audio check in progress.
