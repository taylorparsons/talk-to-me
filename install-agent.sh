#!/bin/bash
set -e

GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

PLIST_NAME="com.piper-reader.agent.plist"
PLIST_SRC="$(cd "$(dirname "$0")" && pwd)/${PLIST_NAME}"
PLIST_DEST="$HOME/Library/LaunchAgents/${PLIST_NAME}"
INSTALL_DIR="/usr/local/bin"
BINARY_NAME="piper-tts-reader"
BUILD_BINARY="$(cd "$(dirname "$0")" && pwd)/target/release/${BINARY_NAME}"
INSTALL_BINARY="${INSTALL_DIR}/${BINARY_NAME}"

echo ""
echo "╔══════════════════════════════════════════╗"
echo "║  Piper TTS Reader — Launch Agent Setup  ║"
echo "╚══════════════════════════════════════════╝"
echo ""

# Build if needed
if [ ! -f "$BUILD_BINARY" ]; then
    echo -e "${YELLOW}[→]${NC} Release binary not found. Building..."
    cargo build --release
fi

# Copy binary to /usr/local/bin
echo -e "${YELLOW}[→]${NC} Installing binary to ${INSTALL_DIR}..."
cp "$BUILD_BINARY" "$INSTALL_BINARY"
chmod +x "$INSTALL_BINARY"
echo -e "${GREEN}[✓]${NC} Binary installed at ${INSTALL_BINARY}"

# Unload existing agent if present
if launchctl list 2>/dev/null | grep -q "com.piper-reader.agent"; then
    echo -e "${YELLOW}[→]${NC} Unloading existing agent..."
    launchctl bootout gui/$(id -u) "$PLIST_DEST" 2>/dev/null || true
fi

# Create LaunchAgents directory if needed
mkdir -p "$HOME/Library/LaunchAgents"

# Copy plist to LaunchAgents
cp "$PLIST_SRC" "$PLIST_DEST"

# Load the agent
launchctl bootstrap gui/$(id -u) "$PLIST_DEST"

echo ""
echo -e "${GREEN}[✓]${NC} Launch agent installed and started!"
echo ""
echo "  Binary: ${INSTALL_BINARY}"
echo "  The app will now start automatically on login."
echo "  Logs: /tmp/piper-reader.log"
echo ""
echo "  To uninstall:"
echo "    launchctl bootout gui/\$(id -u) ~/Library/LaunchAgents/${PLIST_NAME}"
echo "    rm ~/Library/LaunchAgents/${PLIST_NAME}"
echo "    rm ${INSTALL_BINARY}"
echo ""
