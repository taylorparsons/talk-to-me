# Reader-focused playback layout

Status: In progress

## Goal

Make reading the dominant playback experience while keeping interruption and setup controls immediately accessible.

## Requirements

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
- FR-021: The repository must have an unpublished GitHub draft release for the deployed paragraph-safe synthesis and failure-forensics update, named as a patch version and targeting the complete released commit set. (Sources: CR-20260814-0736; D-20260814-0736)

## Acceptance scenarios

- While idle, the compact left pocket exposes `+`; opening it changes the control to `−` and reveals voice, speed, and Play. (Verifies: FR-009)
- Starting or resuming playback collapses the pocket. (Verifies: FR-009)
- While the pocket is closed and audio is actively playing, the compact red square Stop button is visible and stops playback; opening the pocket hides compact Stop/Pause controls. (Verifies: FR-009)
- The read-along panel fills the vertical space remaining after the editor and has a visible vertical scrollbar. (Verifies: FR-010)
- While follow mode is active, the current highlighted sentence is brought near the top of the viewport. (Verifies: FR-010)
- A manual scroll ahead disables automatic repositioning until the user activates Return to current. (Verifies: FR-010)
- During playback, Pause preserves the current read; it opens the pocket and enables speed adjustment. Resume continues the same read at the selected rate. (Verifies: FR-011)
- Pasting or typing a changed reader text value opens the control pocket. (Verifies: FR-012)
- The Stop control is a red square while playing and a neutral available control while paused. (Verifies: FR-013)
- Opening the pocket hides the compact Stop/Pause controls. (Verifies: FR-009)
- During long-text playback, the highlighted span remains on the text currently being spoken after many paragraph boundaries, after pausing and resuming, and when playback speed differs from the synthesized speed. (Verifies: FR-014)
- Clicking a sentence in the read-along panel marks it as a proposed destination and opens a confirmation that previews the sentence without pausing active audio. (Verifies: FR-015)
- Confirming the destination stops the current queue, restarts from the beginning of that sentence, continues through the remaining text, and keeps highlights aligned to the unchanged full-document snapshot. (Verifies: FR-015)
- Declining, closing, or escaping the confirmation leaves playing audio uninterrupted; if playback was paused, it remains paused. (Verifies: FR-015)
- A normal completed read writes start, Piper/segment, queue, synthesis-complete, and playback-complete events carrying one run identifier to `/tmp/piper-reader.err`. (Verifies: FR-016)
- A Piper timeout, process failure, partial-segment result, WAV read/decode failure, or audio-queue failure writes a categorized failure and a final outcome for the same run even when audio had already begun. (Verifies: FR-016)
- Diagnostic events contain document byte/character counts, a non-plaintext fingerprint, offsets, counts, timings, and status metadata but never contain the document text or an excerpt from it. (Verifies: FR-016)
- Relaunching the installed LaunchAgent app preserves prior diagnostics and appends new events to the configured stderr log. (Verifies: FR-016)
- When Piper exits nonzero after at least one audio segment has been queued, the app continues that queued audio and then shows an error stating the Piper exit code and produced/expected segment counts without exposing document content or raw Piper stderr. (Verifies: FR-017)
- A paragraph-separated document produces the same punctuation-delimited synthesis spans as its whitespace-normalized form, while the reader continues to highlight the original paragraph-preserving spans. (Verifies: FR-018)
- The README patch release note accurately describes paragraph-safe synthesis and the post-start Piper error feedback without claiming a general Piper reliability guarantee. (Verifies: FR-019)
- A failed Piper run writes one owner-only JSONL bundle with its run/failure metadata, bounded Piper stderr, and no more than the adjacent three-segment text window; a successful run does not write a bundle or add document text to the standard diagnostics. (Verifies: FR-020)
- Sentence-ending punctuation followed by trailing closing punctuation produces Piper input only for the speech-bearing sentence; the original text and the sentence's byte span remain unchanged. (Verifies: FR-022)
- A GitHub release draft named `v0.1.1` targets the remote commit containing the failure-forensics implementation and remains unpublished. (Verifies: FR-021)

## Boundaries

- This feature changes the desktop GUI, read-along interaction, playback start offset used for sentence synthesis and tracking, and persistent playback diagnostics.
- It does not change voice-model discovery or the HTTP API.
