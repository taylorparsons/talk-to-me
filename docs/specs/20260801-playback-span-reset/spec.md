# Feature Spec: 20260801-playback-span-reset

Status: Done
Created: 2026-08-01 11:27
Inputs: CR-20260801-1127
Decisions: D-20260801-1127

## Summary

- Prevent stale timed text spans from a previous read from being used with a new playback snapshot, which can select invalid UTF-8 byte boundaries and panic the GUI.

## User Stories & Acceptance

### US1: Read multiple texts safely (Priority: P1)

Narrative:
- As a reader, I want each new read to highlight only its own text so that playback remains stable after stopping, completing, or replacing prior content.

Acceptance scenarios:
1. Given a tracker with segments from a completed or stopped read, when a new playback starts, then no prior segment can be returned for the new playback. (Verifies: FR-006)
2. Given text containing multi-byte UTF-8 punctuation, when its playback highlight is rendered after a previous read, then the renderer receives a span generated for that same snapshot. (Verifies: FR-006)

## Requirements

Functional requirements:
- FR-006: Each playback run must track and render highlights only from timed segments generated for its own immutable text snapshot. (Sources: CR-20260801-1127; D-20260801-1127)

## Edge cases

- Stopping playback before all synthesis chunks arrive must not leave tracked segments available to the next read. (Verifies: FR-006)
