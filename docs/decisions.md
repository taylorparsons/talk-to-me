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
