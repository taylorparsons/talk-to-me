# Reader-focused playback layout — design

Status: Approved design; awaiting written-spec review

## Purpose

The existing full-width voice, speed, and playback rows interrupt the reading flow. The redesign turns those controls into a compact left-side pocket and gives the read-along surface the reclaimed height.

## Layout

- A narrow control rail remains at the left edge of the application content.
- When collapsed, it shows a `+` control. When expanded, the same control changes to `−`. Compact Stop/Pause controls are shown only in the closed rail; the expanded pocket uses its Play or Resume action instead. The Stop square is red only during active playback.
- Activating `+` opens a compact pocket containing voice selection, speed adjustment, and Play. Starting playback collapses the pocket. These controls are not repeated in the central reading column.
- A user text edit, including a paste, opens the pocket so Play and setup controls are immediately available.
- The editor remains above the reader. The read-along panel follows it immediately and receives the available remaining height rather than a fixed 200px height.

## Read-along behavior

- The read-along panel always exposes a vertical scrollbar.
- In follow mode, each new highlight is scrolled into view near the top of the viewport so upcoming sentences remain visible below it.
- User wheel, trackpad, or scrollbar interaction pauses follow mode, preserving their ability to look ahead.
- A small Return to current action restores follow mode and positions the active sentence near the top.
- Stop/reset clears the highlight and resets the follow state for the next reading session.
- Pause preserves the current playback position, opens the control pocket, and enables a speed adjustment that takes effect on the paused playback when resumed.

## State and boundaries

- GUI state adds only pocket-expanded and read-along-following state; synthesis, audio, timing, snapshots, and HTTP behavior remain unchanged.
- Tests cover control visibility by playback state and the pure follow-state transition rules. Visual validation covers scrollbar visibility, active-sentence placement, and scroll-ahead preservation.
