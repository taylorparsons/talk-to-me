# Feature Spec: 20260801-large-playback-release-note

Status: Active
Created: 2026-08-01 11:59
Inputs: CR-20260801-1159
Decisions: D-20260801-1159

## Summary

- Publish a concise README release note for the repaired large-text read-along failure, including the bounded memory observation from the verified run.

## User Stories & Acceptance

### US1: Understand the large-text repair (Priority: P1)

Narrative:
- As a prospective user, I want the README to describe the large-text playback repair so that I can understand the current reliability behavior.

Acceptance scenarios:
1. Given a reader views the README, when they review the recent update, then they can see that stale read-along spans no longer cross playback snapshots. (Verifies: FR-007)
2. Given the README reports the runtime check, when a reader interprets it, then it is clear that the observation is from a verified large-file run rather than a universal memory guarantee. (Verifies: FR-007)

## Requirements

Functional requirements:
- FR-007: The public README must document the repaired large-text playback behavior and distinguish the verified runtime observation from a general memory-use guarantee. (Sources: CR-20260801-1159; D-20260801-1159)
