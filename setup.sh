#!/bin/bash
# setup.sh — Install dependencies and build TALK_TO_ME in release mode.
# Safe to run multiple times (idempotent).

set -e

# ─── Colors ───────────────────────────────────────────────────────────────────
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m' # No Color

info()    { echo -e "${GREEN}[✓]${NC} $1"; }
warn()    { echo -e "${YELLOW}[→]${NC} $1"; }
error()   { echo -e "${RED}[✗]${NC} $1"; }

# ─── Check Homebrew ───────────────────────────────────────────────────────────
check_homebrew() {
    if command -v brew &>/dev/null; then
        info "Homebrew is installed ($(brew --version | head -1))"
    else
        error "Homebrew is not installed."
        echo ""
        echo "  Install it with:"
        echo "    /bin/bash -c \"\$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)\""
        echo ""
        exit 1
    fi
}

# ─── Check Rust Toolchain ─────────────────────────────────────────────────────
check_rust() {
    if command -v cargo &>/dev/null; then
        info "Rust toolchain is installed ($(rustc --version))"
    else
        warn "Rust toolchain not found. Installing via rustup..."
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
        # Source the environment so cargo is available in this session
        source "$HOME/.cargo/env"
        if command -v cargo &>/dev/null; then
            info "Rust toolchain installed successfully ($(rustc --version))"
        else
            error "Failed to install Rust toolchain. Please install manually: https://rustup.rs"
            exit 1
        fi
    fi
}

# ─── Check Piper ──────────────────────────────────────────────────────────────
check_piper() {
    local piper_found=false

    if command -v piper &>/dev/null; then
        piper_found=true
    elif [ -x "/opt/homebrew/bin/piper" ]; then
        piper_found=true
    elif [ -x "/usr/local/bin/piper" ]; then
        piper_found=true
    fi

    if [ "$piper_found" = true ]; then
        info "Piper TTS is installed"
    else
        warn "Piper TTS not found. Installing via Homebrew..."
        brew install piper
        if command -v piper &>/dev/null || [ -x "/opt/homebrew/bin/piper" ] || [ -x "/usr/local/bin/piper" ]; then
            info "Piper TTS installed successfully"
        else
            error "Failed to install Piper TTS. Please install manually: brew install piper"
            exit 1
        fi
    fi
}

# ─── Check Voice Models ───────────────────────────────────────────────────────
check_voice_models() {
    local models_dir="$HOME/.local/share/piper-reader/models"

    if [ -d "$models_dir" ] && [ "$(ls -A "$models_dir" 2>/dev/null)" ]; then
        info "Voice models found in $models_dir"
    else
        warn "No voice models found. Downloading en_US-amy-medium..."
        mkdir -p "$models_dir"
        curl -L -o "$models_dir/en_US-amy-medium.onnx" \
            "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/amy/medium/en_US-amy-medium.onnx"
        curl -L -o "$models_dir/en_US-amy-medium.onnx.json" \
            "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/amy/medium/en_US-amy-medium.onnx.json"
        if [ -f "$models_dir/en_US-amy-medium.onnx" ] && [ -f "$models_dir/en_US-amy-medium.onnx.json" ]; then
            info "Voice model downloaded successfully"
        else
            error "Failed to download voice model. Check your internet connection and try again."
            exit 1
        fi
    fi
}

# ─── Build Release ────────────────────────────────────────────────────────────
build_release() {
    warn "Building release binary..."
    cargo build --release
    info "Release build complete"
}

# ─── Main ─────────────────────────────────────────────────────────────────────
echo ""
echo "╔══════════════════════════════════════════╗"
echo "║     TALK_TO_ME — Setup & Build          ║"
echo "╚══════════════════════════════════════════╝"
echo ""

check_homebrew
check_rust
check_piper
check_voice_models

echo ""
build_release

echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
info "Setup complete!"
echo ""
echo "  Binary location:"
echo "    ./target/release/talk_to_me"
echo ""
echo "  Run it with:"
echo "    ./target/release/talk_to_me"
echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
