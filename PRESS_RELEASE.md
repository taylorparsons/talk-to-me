# Talk To Me v1.2: Zero-Copy Rendering & Property Tests

**Smoother playback with large documents — zero per-frame allocations and proptest-verified invariants.**

---

The latest update to Talk To Me eliminates per-frame text cloning and adds property-based test coverage for playback correctness.

## What's New in v1.2

### Zero-Copy Text Rendering

The GUI no longer clones the entire text buffer every frame. The editor widget borrows directly, and playback uses an immutable `Arc<str>` snapshot taken at play-time. This eliminates two O(n) allocations per frame — smoother performance with large documents.

### Property-Based Tests

Added proptest-driven tests that verify snapshot correctness across thousands of random inputs: snapshot captures editor content exactly, remains immutable during playback, buffer length stays within limits, and stop resets state cleanly.

---

## Previous: v1.1 — Chrome Extension & Auto-Start

*Read any webpage aloud with a right-click — Talk To Me integrates directly into your browser.*

## What's New

### Chrome Extension — "Read with Piper"

Select text on any webpage, right-click, and choose "Read with Piper." The selected text is sent to the desktop app and playback starts immediately. No copying, no pasting, no switching windows.

- Works on any website
- New selections automatically replace what's currently playing
- Error notifications if the app isn't running or voices aren't installed

### Auto-Start on Login (macOS Launch Agent)

Run `./install-agent.sh` once and the app starts automatically every time you log in. It runs quietly in the background, waiting for text from the Chrome extension or the GUI. The binary installs to `/usr/local/bin` so it works even when external drives aren't mounted.

### Streaming Synthesis

Audio now starts playing within seconds of pressing Play, even for long documents. The previous version waited for the entire text to be synthesized before making a sound — that bottleneck is gone.

### Fixed Text Input Area

The text input no longer grows to fill the entire window. It's capped at 50% of the screen with its own scrollbar, so controls stay visible regardless of how much text you paste.

## Install the Update

```bash
git pull
./setup.sh
./install-agent.sh
```

Then load (or reload) the `chrome-extension/` folder in `chrome://extensions/`.

**GitHub:** https://github.com/taylorparsons/talk-to-me

---

*MIT License. Uses Piper TTS by Michael Hansen / Rhasspy.*
