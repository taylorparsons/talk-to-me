# Feature Spec: 20260730-public-release-hygiene

Status: Done
Created: 2026-07-30 14:32
Inputs: CR-20260730-1432, CR-20260730-1446, CR-20260730-1447
Decisions: D-20260730-1432

## Summary

Audit and remove confirmed credentials or identifying local paths before the repository is made public, while preserving portable documentation and configuration examples.

## User Stories & Acceptance

### US1: Publish safely (Priority: P1)

Narrative:
- As a repository owner, I want the code and reachable history free of credentials and identifying local paths, so that making the repository public does not expose them.

Acceptance scenarios:
1. Given the current repository and all reachable commits, When public-release scans run, Then confirmed credentials and identifying local paths are absent. (Verifies: FR-001, FR-002)
2. Given common local secret files and build output, When Git status is reviewed, Then they are covered by ignore rules and remain untracked. (Verifies: FR-003)
3. Given a new untracked file under `docs/`, When Git evaluates ignore rules, Then the file is ignored. (Verifies: FR-004)
4. Given a new untracked file under `.kiro/`, When Git evaluates ignore rules, Then the file is ignored. (Verifies: FR-005)

## Requirements

Functional requirements:
- FR-001: Audit tracked content and reachable Git history for credentials and machine-specific local paths before release. (Sources: CR-20260730-1432; D-20260730-1432)
- FR-002: Remove or redact confirmed credentials and identifying local paths from the current tree and reachable history, while retaining portable examples. (Sources: CR-20260730-1432; D-20260730-1432)
- FR-003: Add ignore protections for common local secrets and build artifacts, and record final scan evidence. (Sources: CR-20260730-1432)
- FR-004: Ignore new untracked documentation artifacts under `docs/`. (Sources: CR-20260730-1446)
- FR-005: Ignore new untracked Kiro workspace artifacts under `.kiro/`. (Sources: CR-20260730-1447)

## Edge cases

- Portable paths such as `~/.local` and loopback URLs remain when they do not identify a developer machine. (Verifies: FR-002)
