# Product Requirements Document

## Public-release hygiene

- FR-001: The repository must be audited for credentials and machine-specific local paths in tracked content and reachable Git history before public release. (Sources: CR-20260730-1432; D-20260730-1432)
- FR-002: Confirmed credentials and identifying local paths must be removed or redacted from the current tree and reachable history without removing portable configuration examples. (Sources: CR-20260730-1432; D-20260730-1432)
- FR-003: The repository must prevent common local secrets and build artifacts from being newly tracked, and final scans must report the evidence. (Sources: CR-20260730-1432)
- FR-004: New untracked documentation artifacts under `docs/` must be ignored by Git. (Sources: CR-20260730-1446)
- FR-005: New untracked Kiro workspace artifacts under `.kiro/` must be ignored by Git. (Sources: CR-20260730-1447)

## Playback highlighting

- FR-006: Each playback run must track and render highlights only from timed segments generated for its own immutable text snapshot. (Sources: CR-20260801-1127; D-20260801-1127)
- FR-008: The installed app must use the current immutable text-snapshot read-along implementation so a highlight is rendered against the same UTF-8 text that generated its offsets, without panicking or terminating the launch-agent process. (Sources: CR-20260802-1056; D-20260802-1058)

## Reader-focused playback layout

- FR-009: The playback controls must collapse into a left-side pocket: `+` appears while the pocket is closed and `−` while it is open; voice, speed, and Play live in the pocket, Play collapses it, and compact Stop/Pause controls appear only while the pocket is closed. (Sources: CR-20260803-1141; CR-20260803-1246; CR-20260803-1314; D-20260803-1203; D-20260803-1247)
- FR-010: During playback, the read-along panel must use the reclaimed vertical space, provide a visible scrollbar, keep the active highlight near the top while following, and let a user scroll ahead without being pulled back until they choose to return to the active sentence. (Sources: CR-20260803-1141; D-20260803-1203)
- FR-011: Playback must offer Pause without losing its reading position; pausing opens the pocket and enables a live speed adjustment, and resuming continues the same read at the selected rate. (Sources: CR-20260803-1246; D-20260803-1247)
- FR-012: Editing or pasting new reader text must automatically open the control pocket. (Sources: CR-20260803-1301)
- FR-013: The visible Stop control must use its red square treatment only while audio is actively playing; it must remain available but neutral while paused. (Sources: CR-20260803-1302)
- FR-014: During long-text playback, the highlighted read-along span must remain aligned with the words currently heard during normal playback, including after paragraph boundaries, pause/resume, and non-default playback speeds. (Sources: CR-20260804-0917; CR-20260804-0918; CR-20260804-0919; CR-20260804-0951; D-20260804-0922)
- FR-015: During an active or paused read, the user must be able to select a sentence in the read-along panel and confirm restarting from its beginning. The confirmation must not pause active audio; confirming restarts from that sentence with synchronized full-document highlighting, while declining, closing, or escaping preserves the current playback state. (Sources: CR-20260804-1014; CR-20260804-1056; CR-20260804-1058; D-20260804-1106)
- FR-016: Every playback run must write persistent metadata-only diagnostics to the installed app's existing stderr log, including a run identifier, document size and non-plaintext fingerprint, expected and completed segment counts, Piper lifecycle and categorized failures, audio-queue transitions, and the final playback outcome. Diagnostics must never record document text or excerpts. (Sources: CR-20260805-1050; CR-20260805-1153; D-20260805-1051)
- FR-017: If synthesis fails after audio has begun, the app must finish already queued audio and then visibly report a terminal, metadata-only failure containing the failure category, any Piper exit code, and produced/expected segment counts. It must not display document text, excerpts, or raw Piper stderr. (Sources: CR-20260813-1101; D-20260813-1101)
- FR-018: Paragraph and line breaks must remain visible in the reader but must not create Piper input boundaries. Synthesis must split only on terminal punctuation and normalize whitespace within each Piper input line, while retaining original UTF-8 spans for highlighting and sentence restart. (Sources: CR-20260813-1125; D-20260813-1125)
- FR-019: The README must include a concise patch release note describing paragraph-safe synthesis and the visible post-start Piper failure feedback. (Sources: CR-20260813-1218)
- FR-020: On a Piper synthesis failure, the app must append a user-owner-only local failure bundle containing bounded Piper stderr and only the previous, failed, and next original/Piper-normalized segments with their run and span metadata. Normal reads and the metadata-only stderr diagnostics must not contain document text. (Sources: CR-20260813-1323; D-20260813-1323)
- FR-022: A trailing span whose Piper-normalized payload contains no alphanumeric content must remain unchanged in reader text but must not be sent to Piper. All speech-bearing spans must retain their original byte offsets and synthesis order. (Sources: CR-20260830-1148; D-20260830-1148)

## Release documentation

- FR-007: The public README must document the repaired large-text playback behavior and distinguish the verified runtime observation from a general memory-use guarantee. (Sources: CR-20260801-1159; D-20260801-1159)
- FR-021: The repository must have an unpublished GitHub draft release for the deployed paragraph-safe synthesis and failure-forensics update, named as a patch version and targeting the complete released commit set. (Sources: CR-20260814-0736; D-20260814-0736)

## Operational evidence

- 2026-08-30 diagnostic review: Current owner-only failure bundles show a recurring trailing punctuation-only Piper input that yields no audio, then exits with `wave.Error: # channels not specified`. The reviewed evidence and its non-deployment boundary are recorded in the active feature notes. (Sources: CR-20260830-1104; CR-20260830-1112)

## Shipped

- Public-release hygiene completed: tracked content and reachable history were scanned with no confirmed secret or identifying local-path exposure; `.gitignore` now covers common local secrets and artifacts. Evidence: `f29c150`, `docs/specs/20260730-public-release-hygiene/notes.md`. (Sources: CR-20260730-1432; D-20260730-1432)
- Local generated documentation and Kiro workspace files are ignored for future untracked paths. Evidence: `.gitignore`, `docs/specs/20260730-public-release-hygiene/notes.md`. (Sources: CR-20260730-1446; CR-20260730-1447)
- Playback highlighting now clears prior timed spans at reset, so a later read cannot apply offsets from an older snapshot. Evidence: `cargo test`, `cargo build --release`, `docs/specs/20260801-playback-span-reset/notes.md`. (Sources: CR-20260801-1127; D-20260801-1127)
- README now documents the large-text playback repair and its observed post-playback memory release without making a general memory-use guarantee. Evidence: `README.md`, `cargo test`, `cargo build --release`. (Sources: CR-20260801-1159; D-20260801-1159)
- The launch agent now runs the current immutable text-snapshot release binary from the user-local install path rather than the stale July 31 executable. Evidence: `cargo test`, `cargo build --release`, launch-agent status, and `GET /status` = `200 OK`. (Sources: CR-20260802-1056; D-20260802-1058)
- An unpublished GitHub `v0.1.1` draft now targets the deployed paragraph-safe synthesis and failure-forensics update. Evidence: GitHub release draft target `b8cb05c58c8893434beda6f5ae4a3fca7c9a8f4d`, `cargo test` (40 passed). (Sources: CR-20260814-0736; D-20260814-0736)
- Trailing punctuation-only synthesis spans are now excluded without changing reader offsets; the merged, ad-hoc-signed user-local runtime passed a live punctuation regression with no added failure bundle. Evidence: `27fda2c`, `S-20260830-1155`. (Sources: CR-20260830-1148; D-20260830-1148)
