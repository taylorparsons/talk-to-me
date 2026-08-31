# Decisions (append-only)

## D-20260730-1432
Date: 2026-07-30 14:32
Inputs: CR-20260730-1432
PRD: Public-release hygiene

Decision: Treat “before I make this public” as requiring remediation of confirmed credential and machine-specific path exposure in both the current tracked tree and reachable Git history, while preserving documented portable example paths and excluding generated build output.
Rationale: A public release exposes every reachable commit, not only the working tree; documented paths such as ~/.local are user-portable rather than identifying local machine paths.
Alternatives considered: Scanning only the working tree was rejected because it can miss historical exposures. Removing all absolute paths was rejected because portable configuration and documentation paths are not local identity leaks.

## D-20260801-1127
Date: 2026-08-01 11:27
Inputs: CR-20260801-1127
PRD: Playback highlighting

Decision: Clear all previously tracked timed segments whenever playback is stopped or completes, and start each new playback with an empty tracker. Rationale: TextSpan offsets are valid only for the snapshot from which they were derived; retaining them mixes unrelated snapshots and violates the tracker ordering assumption. Alternatives considered: Clamp GUI offsets to character boundaries (prevents panic but highlights wrong text) and preserve segments across reads (incorrect because new playback timestamps restart at zero).

## D-20260801-1159
Date: 2026-08-01 11:59
Inputs: CR-20260801-1159
PRD: Release documentation

Decision: Update README.md because this repository has no press-release.md. Rationale: README is the tracked public entry point and can accurately communicate the repaired large-text playback behavior. Alternatives considered: create a new press-release.md (unnecessary for a targeted bug-fix note) or omit public documentation (does not satisfy the request).

## D-20260802-1058
Date: 2026-08-02 10:58
Inputs: CR-20260802-1056
PRD: Playback highlighting

Decision: Deploy the current checked-out release binary rather than alter source code.
Rationale: Launch-agent stderr identifies the known mutable-text rendering panic, while the installed executable predates the checkout's immutable text-snapshot repair and has a different SHA-256. The current source already contains that repair and its tests pass.
Alternatives considered: Add a new defensive slicing change now; rejected because the observed failing binary does not contain the existing root-cause repair, so that would broaden scope before testing the deployed repair.

## D-20260803-1203
Date: 2026-08-03 12:03
Inputs: CR-20260803-1141
PRD: Reader-focused playback layout

Decision: Use a collapsible left control pocket: a plus sign opens voice, speed, and Play controls; during playback a red square Stop control remains visible. The read-along panel fills remaining height, auto-follows the active span near its top edge, and pauses auto-follow after a user scrolls ahead until they explicitly return to the current sentence.
Rationale: This keeps the primary reading surface dominant while retaining immediate interruption control and allowing the user to preview upcoming text.
Alternatives considered: Keep full-width controls above the reader; rejected because they consume vertical space. Force auto-follow after manual scrolling; rejected because it prevents reading ahead.

## D-20260803-1247
Date: 2026-08-03 12:47
Inputs: CR-20260803-1246
PRD: Reader-focused playback layout

Decision: The collapsed pocket shows `+`; the expanded pocket shows `−`. Starting or resuming playback collapses the pocket. A visible Pause control pauses the active audio, opens the pocket, enables speed adjustment, and exposes Resume. Speed changes while paused immediately update the active audio sink as well as the saved next-playback setting.
Rationale: Rodio 0.20 provides pause, resume, and runtime sink-speed controls, so the user can adjust the current read without discarding its position.
Alternatives considered: Only save speed for a later read; rejected because it would require stopping/restarting to hear the new speed. Stop and resynthesize at a new Piper length scale; rejected because it loses the current reading position.

## D-20260804-0922
Date: 2026-08-04 09:22
Inputs: CR-20260804-0917
PRD: FR-014

Decision: Replace character-rate sentence timing estimates with Piper's actual per-input-line WAV boundaries from one persistent output-directory process, and derive the active playback position from Rodio Sink::get_pos().
Rationale: The reported normal-play drift comes from the fixed bytes-per-character estimate assigning incorrect durations to early spans; wall-clock tracking also diverges after pause/resume speed changes. Piper closes and reports one WAV per input line without reloading the model, and Rodio's media position accounts for pause and speed.
Alternatives considered: Keep proportional timing with a tuned average was rejected because speech duration varies by content and drift remains; start a new Piper process per sentence was rejected because it repeats model load latency; scale the existing wall clock was rejected because it does not represent actual sink playback or repair wrong sentence boundaries.

## D-20260804-1106
Date: 2026-08-04 11:06
Inputs: CR-20260804-1014
PRD: Reader-focused playback layout

Decision: Make each sentence in the read-along panel a selectable start target. A click opens a non-blocking confirmation that leaves current audio playing. Confirming restarts playback at the selected sentence while retaining full-document text offsets; declining, closing, or escaping leaves playback unchanged.
Rationale: Sentence boundaries match Piper's synthesis units, make selection predictable, and preserve synchronization and immutable-snapshot safety. Keeping audio running makes cancellation truly non-disruptive.
Alternatives considered: Arbitrary word selection was rejected because it creates unclear phrase boundaries and offset complexity. Immediate double-click restart was rejected because it makes accidental playback jumps too easy.

## D-20260805-1051
Date: 2026-08-05 10:51
Inputs: CR-20260805-1050
PRD: FR-016

Decision: Persist metadata-only structured playback diagnostics to the existing LaunchAgent stderr log. Record a run ID, text length and non-reversible fingerprint, sentence and completed-segment counts, Piper lifecycle and stderr errors, audio queue transitions, and the final playback outcome without recording document text or excerpts.
Rationale: The next early termination must be diagnosable while protecting private content commonly read by the application and reusing the already-deployed log path.
Alternatives considered: Short text excerpts would improve immediate readability but persist private content; full input logging would be most revealing but creates an unacceptable privacy exposure; in-memory-only diagnostics would disappear on crash or relaunch.

## D-20260813-1101
Date: 2026-08-13 11:01
Inputs: CR-20260813-1101
PRD: Playback error feedback

Decision: Add a privacy-safe post-start synthesis failure state that is retained while already queued audio drains, then displayed in the GUI as the terminal status. The message contains only failure category, Piper exit code when available, and produced/expected segment counts.
Rationale: Current behavior silently discards a synthesis error after playback begins, leaving the user without feedback. Preserving queued audio avoids an abrupt cut-off while still showing the failure at the correct terminal point.
Alternatives considered: Show raw Piper stderr in the UI or diagnostics, rejected because it can contain arbitrary process output and violates the metadata-only privacy boundary. Stop audio immediately, rejected because successfully queued speech should finish.

## D-20260813-1112
Date: 2026-08-13 11:12
Inputs: CR-20260813-1109
PRD: Deployment verification

Decision: Explicitly ad-hoc sign the verified user-local release binary before retrying the authorized LaunchAgent restart.
Rationale: launchd rejects the linker-signed release with OS_REASON_CODESIGNING even though codesign verification passes; an explicit local ad-hoc signature is the smallest deployment-only correction to test this launchd compatibility hypothesis.
Alternatives considered: Modify application code, rejected because the release build already passes local tests and the failure occurs before the HTTP server starts. Restore the old binary, rejected because it would discard the authorized fix and is unavailable after replacement.

## D-20260813-1125
Date: 2026-08-13 11:25
Inputs: CR-20260813-1125
PRD: Paragraph-aware Piper input

Decision: Preserve original text spans and byte offsets for the editor/read-along UI, but split synthesis spans only at terminal punctuation and collapse all whitespace in each span to one space before sending it as a Piper input line.
Rationale: A live reproduction showed that removing newlines eliminates Piper failures. Treating every newline as a sentence boundary creates many paragraph-derived Piper inputs; leaving embedded newlines in a Piper sentence would still create extra CLI lines.
Alternatives considered: Strip newlines from the editor snapshot, rejected because it would invalidate visible-text offsets and paragraph layout. Keep newline boundaries and only skip blank lines, rejected because that is the current failing behavior.

## D-20260813-1323
Date: 2026-08-13 13:23
Inputs: CR-20260813-1323
PRD: Failure forensics logging

Decision: Add a separate user-local, append-only failure bundle for Piper synthesis failures at ~/.local/share/piper-reader/diagnostics/piper-failures.jsonl. Each bundle is written only on failure, permissions are owner-read/write, and contains bounded Piper stderr plus a three-segment window (previous, failed, next) of original and normalized Piper input text, with run/segment/span metadata.
Rationale: The standard stderr log remains metadata-only and cannot reveal a Piper parser/model error. A local, permission-restricted failure-only bundle captures enough input and process context to reproduce and fix a later failure without logging every reading session.
Alternatives considered: Expand the standard stderr diagnostics, rejected because that violates its existing metadata-only privacy contract. Log only hashes/codepoint summaries, rejected because it cannot reproduce a text-dependent Piper failure. Persist the entire document, rejected as unnecessarily broad exposure.

## D-20260814-0736
Date: 2026-08-14 07:36
Inputs: CR-20260814-0736
PRD: Release documentation

Decision: Create an unpublished GitHub draft release named v0.1.1, targeting the forensic-logging commit on feat/arc-str-text-snapshot.
Rationale: This is the first repository tag and the user asked to draft, not publish, a patch release for the deployed paragraph-safe synthesis and failure-forensics update.
Alternatives considered: Publishing immediately was rejected because a draft preserves the user review gate; targeting the prior remote commit was rejected because it omits the deployed forensic logging change.

## D-20260830-1142
Date: 2026-08-30 11:42
Inputs: CR-20260830-1142
PRD: FR-022

Decision: Preserve every original-text span used by the reader, but exclude a span whose Piper-normalized payload contains no alphanumeric content from synthesis input.
Rationale: The confirmed failing tail is punctuation-only; it has no speech content, produces no Piper WAV, and must not be sent to Piper. Preserving source spans keeps selection and offsets stable for all normal sentences.
Alternatives considered: Treat Piper exit code 1 after audio as success was rejected because it would conceal real post-start synthesis failures. Removing punctuation from the document was rejected because it would change reader text and offsets.

## D-20260830-1148
Date: 2026-08-30 11:48
Inputs: CR-20260830-1148
PRD: FR-022

Decision: Merge the verified trailing-punctuation fix and deploy only the release binary built from the merged source.
Rationale: The regression test and full suite verify the minimal splitter repair; deployment requires the merged artifact rather than the prior worktree build.
Alternatives considered: Leaving the branch unmerged or deploying an unmerged worktree artifact was rejected because the user explicitly authorized merge and deployment.
