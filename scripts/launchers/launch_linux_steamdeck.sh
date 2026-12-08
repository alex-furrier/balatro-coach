#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ -x "$SCRIPT_DIR/balatro-coach-helper" ]]; then
  BIN="$SCRIPT_DIR/balatro-coach-helper"
elif command -v balatro-coach-helper >/dev/null 2>&1; then
  BIN="$(command -v balatro-coach-helper)"
else
  echo "error: balatro-coach-helper not found next to this script or in PATH" >&2
  exit 1
fi

WEIGHTS="${BALATRO_COACH_WEIGHTS:-$SCRIPT_DIR/balatro-coach-SP320M.onnx}"
if [[ ! -f "$WEIGHTS" ]]; then
  echo "error: ONNX weights not found at: $WEIGHTS" >&2
  echo "Download balatro-coach-SP320M.onnx into $SCRIPT_DIR or set BALATRO_COACH_WEIGHTS." >&2
  exit 1
fi

detect_coach_dir() {
  if [[ -n "${BALATRO_COACH_DIR:-}" ]]; then
    echo "$BALATRO_COACH_DIR"
    return
  fi

  local proton_rel="steamapps/compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro/BalatroCoach"
  local candidates=(
    "$HOME/.local/share/Steam/$proton_rel"
    "$HOME/.steam/steam/$proton_rel"
    "$HOME/.var/app/com.valvesoftware.Steam/.local/share/Steam/$proton_rel"
  )
  local native="$HOME/.local/share/love/Balatro/BalatroCoach"

  for cand in "${candidates[@]}"; do
    if [[ -d "$(dirname "$cand")" ]]; then
      echo "$cand"
      return
    fi
  done

  echo "$native"
}

COACH_DIR="$(detect_coach_dir)"
export LD_LIBRARY_PATH="$SCRIPT_DIR${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

exec "$BIN" --weights "$WEIGHTS" --dir "$COACH_DIR" "$@"
