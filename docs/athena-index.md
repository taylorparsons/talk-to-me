# Athena Feature Index

**Purpose**: Lightweight index to reduce token overhead by loading only active features.
**Last updated**: 2026-08-01

## How to Use This Index

**For Athena agents**: Load this athena-index.md first. Only load specs marked as "Active" below. Skip "Archived" features unless explicitly requested by user.

**For humans**: This index shows all features. Archived features are complete and should not be modified.

---

## Active Features (Load these during sessions)

*No active features currently. All features are archived.*

---

## Archived Features (Skip unless explicitly requested)

### 20260730-public-release-hygiene
- **Status**: Done
- **Spec**: docs/specs/20260730-public-release-hygiene/spec.md
- **Summary**:

### 20260801-large-playback-release-note
- **Status**: Done
- **Spec**: docs/specs/20260801-large-playback-release-note/spec.md
- **Summary**:

### 20260801-playback-span-reset
- **Status**: Done
- **Spec**: docs/specs/20260801-playback-span-reset/spec.md
- **Summary**:

---

## Token Optimization

**Without athena-index.md**:
- Load all 3 specs = ~1,500 tokens

**With athena-index.md**:
- Load athena-index.md only = ~1100 tokens
- Load 0 active specs = ~0 tokens
- **Total**: ~1100 tokens
- **Savings**: ~26% reduction

**Usage Pattern**:
1. Athena loads athena-index.md first
2. Identifies active features (currently: 0)
3. Skips 3 archived features
4. If user asks about archived feature, load on-demand
