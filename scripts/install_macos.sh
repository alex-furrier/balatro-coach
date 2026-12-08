#!/bin/sh
# One-line installer for Balatro Coach on macOS Apple Silicon (arm64).
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/alex-furrier/balatro-coach/main/scripts/install_macos.sh | sh
# Optional env vars:
#   BALATRO_COACH_VERSION=v0.1.0   Pin a specific release tag instead of latest.
#   BALATRO_MODS_DIR=/path/to/Mods Override the Balatro Mods directory.

set -eu

REPO="alex-furrier/balatro-coach"
MODS_DIR="${BALATRO_MODS_DIR:-$HOME/Library/Application Support/Balatro/Mods}"
TARGET_DIR="$MODS_DIR/BalatroCoach"
BALATRO_APP_DIR="$HOME/Library/Application Support/Steam/steamapps/common/Balatro"
STEAM_BIN="/Applications/Steam.app/Contents/MacOS/steam_osx"

info() { printf '[balatro-coach] %s\n' "$*"; }
warn() { printf '[balatro-coach] WARNING: %s\n' "$*" >&2; }
die() { printf '[balatro-coach] ERROR: %s\n' "$*" >&2; exit 1; }

# 1. Verify macOS Apple Silicon (arm64)
OS_NAME="$(uname -s)"
ARCH_NAME="$(uname -m)"
if [ "$OS_NAME" != "Darwin" ]; then
  die "This installer is for macOS only (detected: $OS_NAME). See README.md for Windows/Steam Deck/Linux."
fi
if [ "$ARCH_NAME" != "arm64" ]; then
  die "Balatro Coach for macOS requires Apple Silicon (arm64); detected '$ARCH_NAME'. Intel Macs are not supported by the prebuilt macOS release."
fi

for cmd in curl unzip shasum; do
  command -v "$cmd" >/dev/null 2>&1 || die "Required command '$cmd' not found."
done

# 2. Resolve release tag (pinned or latest)
TAG="${BALATRO_COACH_VERSION:-}"
if [ -z "$TAG" ]; then
  info "Checking latest release for $REPO..."
  API_JSON="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest")" \
    || die "Could not fetch latest release metadata from GitHub. Set BALATRO_COACH_VERSION=vX.Y.Z to pin a tag."
  TAG="$(printf '%s\n' "$API_JSON" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
  [ -n "$TAG" ] || die "Could not parse tag_name from GitHub Releases API response."
fi

ZIP_NAME="BalatroCoach-${TAG}-macos-arm64.zip"
BASE_URL="https://github.com/$REPO/releases/download/$TAG"
ZIP_URL="$BASE_URL/$ZIP_NAME"
SUMS_URL="$BASE_URL/SHA256SUMS.txt"

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/balatro-coach-install.XXXXXX")"
cleanup() { rm -rf "$TMP_DIR"; }
trap cleanup EXIT INT TERM

# 3. Download via curl (no Gatekeeper quarantine flag) and verify SHA-256
info "Downloading $ZIP_NAME..."
curl -fL --progress-bar -o "$TMP_DIR/$ZIP_NAME" "$ZIP_URL" \
  || die "Failed to download $ZIP_URL"

info "Downloading SHA256SUMS.txt..."
curl -fsSL -o "$TMP_DIR/SHA256SUMS.txt" "$SUMS_URL" \
  || die "Failed to download $SUMS_URL"

EXPECTED_SHA="$(awk -v f="$ZIP_NAME" '$2 == f || $2 == ("*" f) { print $1; exit }' "$TMP_DIR/SHA256SUMS.txt")"
[ -n "$EXPECTED_SHA" ] || die "Checksum entry for $ZIP_NAME not found in SHA256SUMS.txt."

ACTUAL_SHA="$(shasum -a 256 "$TMP_DIR/$ZIP_NAME" | awk '{ print $1 }')"
if [ "$ACTUAL_SHA" != "$EXPECTED_SHA" ]; then
  die "SHA-256 mismatch for $ZIP_NAME (expected $EXPECTED_SHA, got $ACTUAL_SHA)."
fi
info "SHA-256 verified ($ACTUAL_SHA)."

# 4. Install cleanly into ~/Library/Application Support/Balatro/Mods/BalatroCoach
# Remove the old directory before moving the new one so native/libbalatro_coach.dylib
# gets a fresh inode (avoiding Apple Silicon CODESIGNING Code 2 Invalid Page from
# stale kernel code-signature page cache entries).
mkdir -p "$MODS_DIR"
unzip -q "$TMP_DIR/$ZIP_NAME" -d "$TMP_DIR/extract"
[ -d "$TMP_DIR/extract/BalatroCoach" ] || die "Archive did not contain expected BalatroCoach/ directory."

rm -rf "$TARGET_DIR"
mv "$TMP_DIR/extract/BalatroCoach" "$TARGET_DIR"

DYLIB_PATH="$TARGET_DIR/native/libbalatro_coach.dylib"
if [ -f "$DYLIB_PATH" ] && command -v codesign >/dev/null 2>&1; then
  if ! codesign --verify --strict "$DYLIB_PATH" >/dev/null 2>&1; then
    info "Ad-hoc signing $DYLIB_PATH for Apple Silicon..."
    codesign --force --sign - "$DYLIB_PATH" >/dev/null 2>&1 \
      || die "Failed to ad-hoc sign $DYLIB_PATH."
    codesign --verify --strict "$DYLIB_PATH" >/dev/null 2>&1 \
      || die "Code signature verification failed for $DYLIB_PATH after ad-hoc signing."
  fi
fi

info "Installed BalatroCoach ($TAG) to: $TARGET_DIR"

# 5. Check Lovely (arm64) and Steamodded prerequisites
LOVELY_PATH=""
for cand in \
  "$BALATRO_APP_DIR/liblovely.dylib" \
  "/usr/local/lib/liblovely.dylib" \
  "$HOME/.local/lib/liblovely.dylib"
do
  if [ -f "$cand" ]; then
    LOVELY_PATH="$cand"
    break
  fi
done

if [ -n "$LOVELY_PATH" ]; then
  if command -v file >/dev/null 2>&1 && ! file "$LOVELY_PATH" | grep -q "arm64"; then
    warn "Found $LOVELY_PATH, but it does not appear to contain an arm64 slice."
    warn "Install the Apple Silicon (aarch64-apple-darwin) build of Lovely from: https://github.com/ethangreen-dev/lovely-injector/releases"
  else
    info "Lovely found (arm64): $LOVELY_PATH"
  fi
else
  warn "liblovely.dylib was not found."
  warn "Install Lovely (Apple Silicon) from: https://github.com/ethangreen-dev/lovely-injector/releases"
fi

SMODS_FOUND=0
if [ -d "$MODS_DIR" ]; then
  for d in "$MODS_DIR"/*; do
    [ -d "$d" ] || continue
    case "$(basename "$d" | tr '[:upper:]' '[:lower:]')" in
      smods*|steamodded*)
        SMODS_FOUND=1
        info "Steamodded found: $d"
        break
        ;;
    esac
  done
fi
if [ "$SMODS_FOUND" -eq 0 ]; then
  warn "Steamodded was not detected in $MODS_DIR."
  warn "Install Steamodded into $MODS_DIR from: https://github.com/Steamodded/smods/releases"
fi

# 6. Check whether Steam is native ARM64 or Rosetta (x86_64)
if [ -x "$STEAM_BIN" ] && command -v file >/dev/null 2>&1; then
  if file "$STEAM_BIN" | grep -q "arm64"; then
    info "Native Apple Silicon Steam detected — launch Balatro normally from Steam."
  else
    warn "Installed Steam ($STEAM_BIN) appears to run under Rosetta (x86_64)."
    info "Update Steam to the native Apple Silicon build (Steam -> Check for Steam Client Updates) so Balatro launches natively as arm64."
    info "Fallback: launch via Lovely's run_lovely_macos.sh, or see the collapsed Rosetta fallback in README.md."
  fi
fi

info "Done! Launch Balatro and click the Coach pill (or press C / ? for help)."
