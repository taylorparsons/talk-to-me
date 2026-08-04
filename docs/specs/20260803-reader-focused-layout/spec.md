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

## Boundaries

- This feature changes the desktop GUI, read-along interaction, and the playback start offset used for sentence synthesis and tracking.
- It does not change voice-model discovery or the HTTP API.
