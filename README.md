# Piper TTS Reader

A lightweight macOS desktop app built in Rust that reads text aloud using Piper TTS. Paste text, pick a voice, adjust speed, and listen with real-time sentence highlighting.

## Features

- Paste or type text and have it read aloud
- Voice selection from locally installed Piper models
- Adjustable speech speed (0.5x to 2.0x)
- Read-along display with sentence highlighting
- Streaming synthesis — audio starts playing after model loads, no waiting for full text
- Low memory footprint (shells out to Piper CLI, doesn't embed ONNX runtime)

## Quick Setup

Run the setup script to install all dependencies and build the release binary in one step:

```bash
./setup.sh
```

This will:
- Check for and install Homebrew (if missing, provides instructions)
- Install the Rust toolchain via rustup (if missing)
- Install Piper TTS via Homebrew (if missing)
- Download a default voice model (en_US-amy-medium) if none are installed
- Build the optimized release binary

After setup completes, run the app:

```bash
./target/release/piper-tts-reader
```

## Prerequisites

- macOS
- Rust toolchain (for building from source)
- Piper TTS CLI binary installed (https://github.com/rhasspy/piper/releases)
- At least one Piper voice model

## Install Piper

```bash
# If available via Homebrew:
brew install piper

# Or download from GitHub releases:
# https://github.com/rhasspy/piper/releases
```

## Install a voice model

```bash
mkdir -p ~/.local/share/piper-reader/models
cd ~/.local/share/piper-reader/models

# Example: English US, Amy, Medium quality
curl -LO https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/amy/medium/en_US-amy-medium.onnx
curl -LO https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/amy/medium/en_US-amy-medium.onnx.json
```

## Build & Run

```bash
# Debug mode
cargo run

# Release mode (optimized, faster startup)
cargo build --release
./target/release/piper-tts-reader
```

## Usage

1. Launch the app
2. Paste or type text in the text area
3. Select a voice from the dropdown
4. Adjust speed with the slider (higher = faster)
5. Click Play — audio starts streaming after the model loads (~10-20s first time)
6. Watch the read-along display highlight sentences as they're spoken
7. Click Stop to halt playback at any time

## Configuration

- Voice models directory: `~/.local/share/piper-reader/models/`
- Settings file (speed): `~/.config/piper-reader/settings.json`
- Piper binary: auto-detected from PATH or common locations (`/opt/homebrew/bin/piper`, `/usr/local/bin/piper`)

## Chrome Extension

A Chrome extension is included that adds "Read with Piper" to your right-click context menu. Select text on any webpage, right-click, and the app will read it aloud.

### Install the Extension

1. Make sure the Piper TTS Reader app is running (`./target/release/piper-tts-reader`)
2. Open Chrome and navigate to `chrome://extensions/`
3. Enable "Developer mode" (toggle in top-right)
4. Click "Load unpacked"
5. Select the `chrome-extension/` directory from this project
6. The "Read with Piper" option will now appear in right-click menus when text is selected

### How It Works

- The extension sends selected text to the desktop app via a local HTTP server (127.0.0.1:7845)
- The app must be running for the extension to work
- New selections preempt any currently-playing audio
- The extension shows error notifications if the app isn't running or if something goes wrong

### Permissions

The extension requests minimal permissions:
- **contextMenus** — adds the right-click menu entry
- **notifications** — shows error/status notifications
- **host_permissions (127.0.0.1:7845)** — communicates with the local app only

## Notes

- First playback takes longer as Piper loads the ONNX model (~10-20s depending on model size)
- Subsequent sentences stream quickly after the model is loaded
- Smaller voice models (low/medium quality) load faster
- Speed changes require re-synthesis (slider disabled during playback)

## License

MIT
