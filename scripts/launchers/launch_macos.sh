#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
COACH_DIR="${BALATRO_COACH_DIR:-$HOME/Library/Application Support/Balatro/BalatroCoach}"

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

export DYLD_LIBRARY_PATH="$SCRIPT_DIR${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}"

exec "$BIN" --weights "$WEIGHTS" --dir "$COACH_DIR" "$@"
