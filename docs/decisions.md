# Decisions (append-only)

## D-20260730-1432
Date: 2026-07-30 14:32
Inputs: CR-20260730-1432
PRD: Public-release hygiene

Decision: Treat “before I make this public” as requiring remediation of confirmed credential and machine-specific path exposure in both the current tracked tree and reachable Git history, while preserving documented portable example paths and excluding generated build output.
Rationale: A public release exposes every reachable commit, not only the working tree; documented paths such as ~/.local are user-portable rather than identifying local machine paths.
Alternatives considered: Scanning only the working tree was rejected because it can miss historical exposures. Removing all absolute paths was rejected because portable configuration and documentation paths are not local identity leaks.
