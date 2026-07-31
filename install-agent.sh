#!/bin/bash
set -e

GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

PLIST_NAME="com.piper-reader.agent.plist"
PLIST_SRC="$(cd "$(dirname "$0")" && pwd)/${PLIST_NAME}"
PLIST_DEST="$HOME/Library/LaunchAgents/${PLIST_NAME}"
BINARY="$(cd "$(dirname "$0")" && pwd)/target/release/piper-tts-reader"

echo ""
echo "╔══════════════════════════════════════════╗"
echo "║  Piper TTS Reader — Launch Agent Setup  ║"
echo "╚══════════════════════════════════════════╝"
echo ""

# Check binary exists
if [ ! -f "$BINARY" ]; then
    echo -e "${YELLOW}[→]${NC} Release binary not found. Building..."
    cargo build --release
fi

# Unload existing agent if present
if launchctl list | grep -q "com.piper-reader.agent"; then
    echo -e "${YELLOW}[→]${NC} Unloading existing agent..."
    launchctl unload "$PLIST_DEST" 2>/dev/null || true
fi

# Create LaunchAgents directory if needed
mkdir -p "$HOME/Library/LaunchAgents"

# Update plist with correct binary path
sed "s|/Volumes/T9/code/TALK_TO_ME/target/release/piper-tts-reader|${BINARY}|g" "$PLIST_SRC" > "$PLIST_DEST"

# Load the agent
launchctl load "$PLIST_DEST"

echo ""
echo -e "${GREEN}[✓]${NC} Launch agent installed and started!"
echo ""
echo "  The app will now start automatically on login."
echo "  Logs: /tmp/piper-reader.log"
echo ""
echo "  To uninstall:"
echo "    launchctl unload ~/Library/LaunchAgents/${PLIST_NAME}"
echo "    rm ~/Library/LaunchAgents/${PLIST_NAME}"
echo ""
