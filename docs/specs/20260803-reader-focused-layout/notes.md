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

## S-20260804-1258
Skills: athena, superpowers:systematic-debugging
Goal: Restore extension-to-reader availability

- Commands run: launchctl print -> reader was not running with last exit 0; stat /tmp/piper-reader.err -> historical panic log last modified 2026-08-02; launchctl kickstart -> PID 34896 running; extension-equivalent POST /speak with chrome-extension Origin -> HTTP 200; POST /stop -> HTTP 200; GET /status -> idle with amy voice.
- Root cause: The extension only sends HTTP to 127.0.0.1:7845 and cannot launch the desktop binary. The LaunchAgent has KeepAlive=false, so after the GUI exits the context-menu request has no server to contact.
- Decisions: none; this request restored the existing process only and made no product change.
- Risks / open questions: If right-click should launch or revive the app automatically, that is a separate behavior change requiring a launch-lifecycle design choice.

## S-20260805-1039
Skills: athena, superpowers:systematic-debugging
Goal: Diagnose silent early playback termination for CR-20260805-1033

- Request: CR-20260805-1033 reports that the supplied Part 6 passage stops reading on its own.
- Exact-text reproduction: 6,072 bytes split into 84 playback spans; direct Piper Amy-medium synthesis produced 84/84 WAV files (19 MiB) without an error.
- Live runtime: LaunchAgent PID 34896 remained running; deployed and release binary SHA-256 both c89b8a0d7b4bb54bd2cc673cd060f7a432a0838940932cb97df4be2c2752e594; `/status` continued to report `playing` during inspection.
- Logs: `/tmp/piper-reader.err` remains the historical 2026-08-02 UTF-8 panic, not a current crash. macOS unified logs showed one CoreAudio overload-cycle error at 10:24:58 but no process fault.
- Code finding: `AppState::poll_chunks_and_maybe_transition` surfaces `StreamingChunk::Error` only while status is Synthesizing; once status is Playing it discards the error. The following Done marks synthesis complete, so playback drains already queued chunks and returns to Idle with no visible or persistent explanation. This proves why a post-start synthesis failure appears as an unexplained early stop, but the specific transient failure for the reported occurrence was not recoverable because it was discarded and never logged.
- Current-screen observation at 10:37 showed a different 4,766-character document loaded in the reader, so the exact reported passage was not available for non-disruptive in-app replay at inspection time.
- No product code, PRD, spec, or task changes made. A fix would require reflecting CR-20260805-1033 in the PRD and adding regression coverage before implementation.

## S-20260805-1047
Skills: athena, superpowers:systematic-debugging
Goal: Compare recent code changes against silent early playback termination

- Request: CR-20260805-1045 asks whether the last code change caused CR-20260805-1033.
- Immediate comparison baseline: dcb91b9 (pre-sentence-selection code) to 1a6f8b0 (deployed sentence-selection code).
- Verdict on 1a6f8b0: ordinary Play is behaviorally unchanged. `on_play_clicked` now creates the same immutable full-text snapshot and calls `start_playback(snapshot, None)`; `synthesize_streaming` delegates to `synthesize_streaming_from(..., None, ...)`; `playback_spans(None)` returns the same `split_sentences(text)` used before. The Piper subprocess core, channel ordering, audio append path, Done handling, and post-start Error handling are unchanged for normal Play.
- UI change in 1a6f8b0 re-splits/renders sentences as clickable labels each frame. This increases GUI work, but it does not stop or replace the Rodio sink without a confirmed `Move here` action; no code path from ordinary rendering calls `on_stop_clicked`.
- Historical finding: the post-start Error suppression in `AppState::poll_chunks_and_maybe_transition` is blamed to initial commit b0546e1, not 1a6f8b0 or tracking patch 63a20c6.
- Earlier tracking patch 63a20c6 did substantially change synthesis from heuristic raw PCM splitting to completed per-sentence WAV files and added strict errors for read/decode failures, 60-second no-completion timeout, nonzero Piper exit, and partial segment count. These new failures would be hidden by the pre-existing AppState suppression and could therefore expose the silent-stop symptom even though suppression itself is old.
- Exact supplied passage exercised the current per-sentence design successfully: 84 input spans and 84 output WAV files. Therefore neither 1a6f8b0 nor a deterministic 63a20c6 incompatibility with this text is supported by reproduction evidence.
- No product code, PRD, spec, or task changes made.

## S-20260805-1053
Skills: athena, superpowers:brainstorming
Goal: Define persistent playback diagnostics for FR-016

- Request: CR-20260805-1050.
- Decision: D-20260805-1051 selects metadata-only persistent diagnostics in `/tmp/piper-reader.err`; no document text or excerpts.
- Design: `docs/superpowers/specs/2026-08-05-playback-diagnostics-design.md` defines run ownership, event taxonomy, failure categories, final-outcome behavior, privacy boundary, tests, deployment, relaunch, and smoke verification.
- PRD/spec: FR-016 and four acceptance scenarios added; T-010 completed; T-011 queued for implementation; T-003 returned to NEXT while diagnostics work takes priority.
- Self-review: no placeholders, contradictory outcomes, missing failure categories, or untraced requirements found; `git diff --check` passed.
- Risks / open questions: none; user approved the metadata-only design.

## S-20260805-1055
Skills: athena, superpowers:brainstorming
Goal: Record T-010 playback diagnostics design commit

- Commit: aeabfa7 records FR-016, D-20260805-1051, T-010, and `docs/superpowers/specs/2026-08-05-playback-diagnostics-design.md`.
- Commit helper fallback: the ATHENA helper's internal non-forced `git add` rejected the intentionally ignored `docs/` paths after force-staging; the verified narrow staged set was committed manually with the required traceability message.
- Next: user review of the written design, then a TDD implementation plan for T-011.

## S-20260805-1209
Agent: Codex
Model: GPT-5
Skills: athena,superpowers:writing-plans,superpowers:executing-plans,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Implement persistent playback diagnostics and relaunch

Implemented typed metadata-only playback diagnostics across AppState and Piper. Added run IDs, document size/fingerprint, process and segment timing/count events, queue/pause/resume/speed transitions, categorized start/timeout/WAV/nonzero/wait/partial failures, and one final run outcome. TDD evidence: focused diagnostics, Piper, and AppState suites passed; full cargo test passed 35/35; release build passed; changed Rust files pass rustfmt check; git diff --check passed. Release hash fda2de9f4ed62f72feae29d9786b2f3192db050408a1d6d8488ee911ea1d6d8488ee911ea1e9bdd. Deployment/relaunch remains pending because the managed approval service rejected the exact install copy due to usage limits; installed hash remains c89b8a0d7b4bb54bd2cc673cd060f7a432a0838940932cb97df4be2c2752e594 and LaunchAgent PID remains 34896.

## S-20260805-1209
Agent: Codex
Model: GPT-5
Skills: athena
Goal: Correct release hash evidence

Correction to S-20260805-1209: the verified release SHA-256 is fda2de9f4ed62f72feae29d9786b2f3192db050408a1d6d8488ee911ea1e9bdd.

## S-20260806-0915
Skills: athena, superpowers:verification-before-completion
Goal: Deploy and verify T-011 playback diagnostics

- Commands run: cargo test --release -> 35 passed, 0 failed; git diff --check -> passed (rustfmt diffs found only in unrelated pre-existing files http_server.rs/voice_manager.rs, not touched by T-011).
- Deployment: cp target/release/piper-tts-reader -> /Users/taylorparsons/.local/bin/piper-tts-reader (SHA-256 788317a712ea042ae566ff872c6c376a14633d518c4793af1e1ce4edc78d93e8, matches deployed copy exactly); launchctl kickstart -k gui/501/com.piper-reader.agent -> new PID 92382 running.
- Smoke test: POST /speak with chrome-extension Origin -> 200 speaking; GET /status -> synthesizing; POST /stop -> 200 stopped. /tmp/piper-reader.err appended run_started/piper_started/segment_ready/synthesis_finished/run_finished lines with only byte counts, fingerprint hash, timing, and voice metadata -- no document text or excerpts, confirming the privacy boundary.
- Decisions: none new; user (CR-20260806-0915) explicitly authorized the binary replacement and LaunchAgent restart that had been pending approval since Codex's S-20260805-1209 session.
- Risks / open questions: rebuilt release hash (788317a7...) differs from Codex's earlier build (fda2de9f...) despite identical source -- expected non-reproducible-build variance (embedded timestamps/paths), not a code change; T-003 visual acceptance remains open and unrelated to this task. Nine pre-existing compiler warnings remain, unrelated to diagnostics.

## S-20260806-1101
Skills: athena
Goal: Record T-011 remote publication

- Push result: dcb91b9..4cfd8cc  feat/arc-str-text-snapshot -> feat/arc-str-text-snapshot succeeded.
- T-011 implementation/deployment commit: 4cfd8cc.
- Remote: origin (https://github.com/taylorparsons/talk-to-me.git).
- Pull request: not created; not requested.

## S-20260813-1104
Skills: athena,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Surface post-start Piper synthesis failures after queued audio drains without exposing raw stderr

- Commands run: cargo test post_start_synthesis_error_is_shown_after_queued_audio_drains -> RED (Idle instead of Error); cargo test nonzero_piper_exit_returns_a_metadata_only_error -> passed; cargo test -> 36 passed; cargo build --release -> succeeded; git diff --check -> passed.
- Decisions: D-20260813-1101.
- Behavior: queued audio completes before the GUI reports `Piper exited with code <code> after <produced> of <expected> segments.` Raw Piper stderr is not retained for UI output.
- Risks / open questions: the release binary is built but not installed or relaunched; live verification requires separate user authorization.

## S-20260813-1106
Skills: athena,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Surface post-start Piper synthesis failures after queued audio drains without exposing raw stderr

- Commit: 95cc1f0 T-012: surface post-start Piper synthesis failures (Feature: 20260803-reader-focused-layout).
- Commit scope: src/app_state.rs, src/tts_engine.rs, docs/PRD.md, and the active feature spec/tasks.
- Deployment remains pending explicit authorization; the installed user-local binary was not replaced and the LaunchAgent was not restarted.

## S-20260813-1112
Skills: athena,superpowers:systematic-debugging,superpowers:verification-before-completion
Goal: Deploy the T-012 post-start Piper failure feedback fix

- Request: CR-20260813-1109 authorized installation and restart.
- Deployment: copied target/release/piper-tts-reader to /Users/taylorparsons/.local/bin/piper-tts-reader; initial launchd restarts failed with OS_REASON_CODESIGNING.
- Diagnosis: a full unload/bootstrap did not resolve the linker-signed binary rejection. `codesign --force --sign -` on the installed binary followed by bootstrap resolved it.
- Verification: codesign --verify --verbose=4 -> valid; LaunchAgent state=running, PID 67191; new metadata-only `app_started` event appended to /tmp/piper-reader.err; localhost:7845 answered HTTP 403 without an extension origin, proving the HTTP server is listening.
- Follow-up: user should run the original failing document to confirm the GUI displays the terminal Piper segment-count error after the queued audio drains.

## S-20260813-1128
Skills: athena,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Deploy paragraph-aware Piper synthesis without changing reader spans

- Commit: 9e3c87b T-014: normalize paragraph-aware Piper input.
- Commands run: cargo test paragraph_breaks_do_not_create_synthesis_spans -> RED then green; cargo test -> 38 passed; cargo build --release -> succeeded; codesign --verify --verbose=4 installed binary -> valid.
- Deployment: booted out the existing LaunchAgent, copied the release binary, explicitly ad-hoc signed it, and bootstrapped gui/501/com.piper-reader.agent.
- Live verification: LaunchAgent state=running PID 78023; app_started appended to /tmp/piper-reader.err. Socket/HTTP verification follows the app's normal listener startup timing.
- Decision: D-20260813-1125.

## S-20260813-1128
Skills: athena,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Deploy paragraph-aware Piper synthesis without changing reader spans

- Deployment correction: the first post-install process (PID 78023) exited normally. A single authorized restart produced PID 78080, which remained running through the observation window.
- Final live evidence: `launchctl print gui/501/com.piper-reader.agent` state=running PID 78080; `lsof -nP -a -p 78080 -iTCP` showed Piper Reader listening on 127.0.0.1:7845; `/tmp/piper-reader.err` contains the corresponding app_started event.
- Note: curl from this execution sandbox reported connection refused while lsof showed the process-owned listener; do not treat that sandbox client discrepancy as a runtime failure.

## S-20260813-1219
Skills: athena,git-workflow-automation,superpowers:verification-before-completion
Goal: Publish the paragraph-safe synthesis patch and release note

- Live acceptance: user confirmed the paragraph-safe synthesis fix works.
- Release note: README.md Patch Release: Paragraph-Safe Synthesis describes preserved paragraph layout, Piper-only whitespace normalization, and visible post-start error feedback.
- Publication: user authorized check-in and push to origin/feat/arc-str-text-snapshot; remote SHA verification remains pending after push.

## S-20260813-1220
Skills: athena,git-workflow-automation,superpowers:verification-before-completion
Goal: Publish the paragraph-safe synthesis patch and release note

- Publication verified: `git push origin feat/arc-str-text-snapshot` updated origin from 4cfd8cc to 884b754166015eb192ecd2f4e63323f631dd44e3.
- Remote ref check: `git ls-remote --heads origin refs/heads/feat/arc-str-text-snapshot` returned 884b754166015eb192ecd2f4e63323f631dd44e3.

## S-20260813-1327
Skills: athena,superpowers:systematic-debugging,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Persist bounded local Piper failure context for later diagnosis

- Commands run: cargo test failure_context_keeps_only_adjacent_segments -> RED for missing module then green; cargo test failure_bundle_is_owner_only_jsonl -> passed; cargo test -> 40 passed; cargo build --release -> succeeded; git diff --check -> passed.
- Decision: D-20260813-1323.
- Behavior: on a Piper synthesis failure, ~/.local/share/piper-reader/diagnostics/piper-failures.jsonl receives one owner-only JSONL bundle with a three-segment text window and bounded trailing Piper stderr. Normal stderr diagnostics remain metadata-only and successful reads write no bundle.
- Deployment: pending; no installed binary or LaunchAgent change yet.

## S-20260813-1328
Skills: athena,superpowers:systematic-debugging,superpowers:test-driven-development,superpowers:verification-before-completion
Goal: Persist bounded local Piper failure context for later diagnosis

- Commit: 68eccf4 T-016: add local Piper failure forensics.
- Deployment: copied target/release/piper-tts-reader to /Users/taylorparsons/.local/bin/piper-tts-reader, explicitly ad-hoc signed it, and bootstrapped gui/501/com.piper-reader.agent.
- Live verification: codesign verification succeeded; LaunchAgent PID 68477 was running after startup. The failure bundle path is intentionally absent until a Piper failure occurs.

## S-20260814-0738
Skills: athena,git-workflow-automation,github:github,superpowers:verification-before-completion
Goal: Draft an unpublished v0.1.1 release for the deployed failure-forensics update

- Commands run: cargo test -> 40 passed; git push origin feat/arc-str-text-snapshot -> remote b8cb05c58c8893434beda6f5ae4a3fca7c9a8f4d; gh release create v0.1.1 --draft -> draft created; gh release view v0.1.1 -> isDraft true and target matches.
- Decisions: D-20260814-0736.
- Risks / open questions: The release remains unpublished; GitHub currently presents the draft URL under an untagged-draft path even though its tagName is v0.1.1.
- Merge commit: pending commit.

## S-20260814-0740
Skills: athena,git-workflow-automation,github:github,superpowers:verification-before-completion
Goal: Draft an unpublished v0.1.1 release for the deployed failure-forensics update

- Audit commit: 7872fec T-017: draft v0.1.1 failure-forensics release.

## S-20260830-1104
Skills: athena,superpowers:systematic-debugging
Goal: Record the current Piper failure-forensics review

- Request: CR-20260830-1104 asked to update notes with what has been tried.
- Read-only evidence: inspected the owner-only failure journal at `~/.local/share/piper-reader/diagnostics/piper-failures.jsonl`, the configured `/tmp/piper-reader.err` and `/tmp/piper-reader.log` files, LaunchAgent state, installed-binary metadata, and the relevant Piper streaming/failure-forensics source.
- Journal result: 21 valid JSONL failure bundles, latest modification 2026-08-29 11:55:52 PDT. Every bundle is `nonzero_exit`, status code 1, and records one fewer produced segment than expected (ranges observed: 8/9 through 25/26).
- Piper stderr result (corrected after independent review): all 21 bundles contain a Python traceback ending `wave.Error: # channels not specified`; none match model/ONNX or memory/allocator failures. Each failed run sends a one-character punctuation-only final input span to Piper; that span produces no `Wrote` event or valid WAV, then Piper's WAV close raises this error. The preceding `Wrote` events map exactly to the recorded produced segments, so no successfully written final WAV is being discarded.
- Runtime/install state: `gui/501/com.piper-reader.agent` is currently not running and reports last exit code 0. Its installed program is `/Users/taylorparsons/.local/bin/piper-tts-reader` (modified 2026-08-13), which differs from this checkout's `target/release/piper-tts-reader` (modified 2026-08-19). `/tmp/piper-reader.err` was last modified 2026-08-28, so it does not contain the latest journal evidence.
- Privacy: no captured document segments or raw stderr were copied into this note; the source remains the owner-only failure journal.
- No source, binary, service, or deployment change was made. Before any fix, reproduce the exact recorded failed Piper input privately with Piper 1.4.2, the same voice, and an isolated output directory; then add a red splitter regression test for sentence-ending punctuation followed by trailing closing punctuation. (Correction source: CR-20260830-1112.)

## S-20260830-1113
Skills: athena,superpowers:systematic-debugging
Goal: Correct the Piper failure-forensics record from independent review

- Request: CR-20260830-1112 authorized correcting the prior failure-forensics note using Sol's independent read-only review.
- Correction: all 21 failures are caused by a one-character punctuation-only trailing Piper input span. Piper 1.4.2 yields zero audio and no `Wrote` event for that span, then exits code 1 while closing an unconfigured WAV with `wave.Error: # channels not specified`.
- Correction to prior inference: the failure is not a generic stdin-EOF problem, and no successfully written final WAV is discarded. Preceding `Wrote` events equal the recorded produced-segment count and are decoded/queued immediately.
- Next verification before any implementation: reproduce the exact recorded failed Piper input privately using Piper 1.4.2, the same voice, and an isolated output directory; then create a red splitter regression for a sentence-ending delimiter followed by trailing closing punctuation.
- No source, binary, service, or deployment change was made.

## S-20260830-1155
Skills: athena,superpowers:finishing-a-development-branch,superpowers:verification-before-completion
Goal: Merge and deploy the trailing punctuation synthesis fix

- Request: CR-20260830-1148 authorized local merge and deployment; D-20260830-1148 selected the merged release artifact.
- Merge: `27fda2c` merged `codex/fix-trailing-punctuation` into `feat/arc-str-text-snapshot`; prior diagnostic records were checkpointed in `a813224` before resolving only append-log conflicts.
- Build verification: merged `cargo test` -> 41 passed, 0 failed; `cargo build --release` -> completed; `git diff --check HEAD` -> passed.
- Deployment: the root-owned `/usr/local/bin` target could not be updated because sudo requires an interactive administrator password. The active user LaunchAgent instead runs `/Users/taylorparsons/.local/bin/piper-tts-reader`; the merged release was copied there, ad-hoc signed, and `gui/501/com.piper-reader.agent` was restarted.
- Runtime verification: first restart raced an old port owner and disabled the HTTP server; after a clean second restart, launchd reported PID 37965 running and `GET /status` with an extension Origin returned 200 idle with Amy. A synthetic `Read this.)` POST returned 200 speaking, then 200 idle; POST `/stop` returned 200. Failure bundles remained 22 before and after.
- Artifact note: the installed binary is ad-hoc signed and passed `codesign --verify`; its raw SHA-256 differs from the unsigned release artifact because signing changes the Mach-O signature bytes.
