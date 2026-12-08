#!/bin/sh
# Real scripted live-Balatro E2E autoplay harness (macOS arm64).
# Launches real Balatro.app + Lovely + Steamodded + repo BalatroCoach inside a
# temporary isolated HOME so real user save data is NEVER touched or modified.

set -eu

REPO_ROOT="$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
REAL_HOME="$HOME"
REAL_BALATRO_DIR="$REAL_HOME/Library/Application Support/Balatro"
REAL_MODS_DIR="${BALATRO_MODS_DIR:-$REAL_BALATRO_DIR/Mods}"
BALATRO_LOVE_BIN="${BALATRO_LOVE_BIN:-$REAL_HOME/Library/Application Support/Steam/steamapps/common/Balatro/Balatro.app/Contents/MacOS/love}"
LOVELY_DYLIB="${LOVELY_DYLIB:-$REAL_BALATRO_DIR/CoachRuntime/v0.10.0/liblovely.dylib}"
if [ ! -f "$LOVELY_DYLIB" ]; then
  LOVELY_DYLIB="$REAL_HOME/Library/Application Support/Steam/steamapps/common/Balatro/liblovely.dylib"
fi

MAX_MOVES="${BALATRO_COACH_E2E_MAX_MOVES:-35}"
SEED="${BALATRO_COACH_E2E_SEED:-COACHE2E}"
TIMEOUT_SECS="${BALATRO_COACH_E2E_TIMEOUT:-120}"
KEEP_TMP="${KEEP_E2E_TMP:-0}"

info() { printf '[e2e-autoplay] %s\n' "$*"; }
die() { printf '[e2e-autoplay] ERROR: %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = "Darwin" ] || die "This harness requires macOS."
[ -x "$BALATRO_LOVE_BIN" ] || die "Balatro love binary not found: $BALATRO_LOVE_BIN"
[ -f "$LOVELY_DYLIB" ] || die "liblovely.dylib not found: $LOVELY_DYLIB"
[ -d "$REAL_MODS_DIR/smods" ] || die "Steamodded (smods) not found in $REAL_MODS_DIR/smods"
[ -d "$REAL_MODS_DIR/BalatroCoach/native" ] || die "Native runtime dir not found in $REAL_MODS_DIR/BalatroCoach/native"

TMP_HOME="$(mktemp -d "${TMPDIR:-/tmp}/balatro-coach-e2e-XXXXXX")"
E2E_LOG="$TMP_HOME/e2e_events.jsonl"
STDOUT_LOG="$TMP_HOME/balatro_stdout.log"
LOVE_PID=""

cleanup() {
  if [ -n "$LOVE_PID" ] && kill -0 "$LOVE_PID" 2>/dev/null; then
    kill -TERM "$LOVE_PID" 2>/dev/null || true
    sleep 1
    if kill -0 "$LOVE_PID" 2>/dev/null; then
      kill -KILL "$LOVE_PID" 2>/dev/null || true
    fi
  fi
  if [ "$KEEP_TMP" != "1" ] && [ -n "$TMP_HOME" ] && [ -d "$TMP_HOME" ]; then
    rm -rf "$TMP_HOME"
  elif [ -n "$TMP_HOME" ]; then
    info "Preserved temp HOME: $TMP_HOME"
  fi
}
trap cleanup EXIT INT TERM

# Snapshot real profile mtime/size before launch (read-only check for save-data safety).
REAL_PROFILE="$REAL_BALATRO_DIR/1/profile.jkr"
BEFORE_PROFILE=""
if [ -f "$REAL_PROFILE" ]; then
  BEFORE_PROFILE="$(stat -f '%m:%z' "$REAL_PROFILE")"
fi

# Build isolated HOME/Library/Application Support/Balatro/Mods
ISO_BALATRO="$TMP_HOME/Library/Application Support/Balatro"
ISO_MODS="$ISO_BALATRO/Mods"
ISO_COACH="$ISO_MODS/BalatroCoach"
mkdir -p "$ISO_COACH" "$TMP_HOME/.local/share" "$TMP_HOME/.config"

ln -s "$REAL_MODS_DIR/smods" "$ISO_MODS/smods"
cp "$REPO_ROOT"/mod/BalatroCoach/*.lua "$ISO_COACH/"
cp "$REPO_ROOT/mod/BalatroCoach/BalatroCoach.json" "$ISO_COACH/"
ln -s "$REAL_MODS_DIR/BalatroCoach/native" "$ISO_COACH/native"

info "Isolated HOME: $TMP_HOME"
info "Launching real Balatro (seed=$SEED, max_moves=$MAX_MOVES, timeout=${TIMEOUT_SECS}s)..."

/usr/bin/arch -arm64 env \
  HOME="$TMP_HOME" \
  XDG_DATA_HOME="$TMP_HOME/.local/share" \
  XDG_CONFIG_HOME="$TMP_HOME/.config" \
  DYLD_INSERT_LIBRARIES="$LOVELY_DYLIB" \
  BALATRO_COACH_E2E_AUTOPILOT=1 \
  BALATRO_COACH_E2E_MAX_MOVES="$MAX_MOVES" \
  BALATRO_COACH_E2E_SEED="$SEED" \
  BALATRO_COACH_E2E_LOG="$E2E_LOG" \
  "$BALATRO_LOVE_BIN" >"$STDOUT_LOG" 2>&1 &
LOVE_PID=$!

ELAPSED=0
TIMED_OUT=0
while kill -0 "$LOVE_PID" 2>/dev/null; do
  if [ "$ELAPSED" -ge "$TIMEOUT_SECS" ]; then
    TIMED_OUT=1
    info "Timeout (${TIMEOUT_SECS}s) reached; terminating owned Balatro PID $LOVE_PID..."
    kill -TERM "$LOVE_PID" 2>/dev/null || true
    sleep 1
    kill -KILL "$LOVE_PID" 2>/dev/null || true
    break
  fi
  sleep 1
  ELAPSED=$((ELAPSED + 1))
done

EXIT_CODE=0
wait "$LOVE_PID" || EXIT_CODE=$?
LOVE_PID=""

# Verify real save profile was untouched.
if [ -n "$BEFORE_PROFILE" ] && [ -f "$REAL_PROFILE" ]; then
  AFTER_PROFILE="$(stat -f '%m:%z' "$REAL_PROFILE")"
  if [ "$BEFORE_PROFILE" != "$AFTER_PROFILE" ]; then
    die "Real Balatro profile changed ($BEFORE_PROFILE -> $AFTER_PROFILE)!"
  fi
  info "Save-data isolation verified: real profile untouched ($AFTER_PROFILE)."
fi

# Verify Lovely wrote logs inside isolated HOME.
LOVELY_LOG_DIR="$ISO_MODS/lovely/log"
if [ -d "$LOVELY_LOG_DIR" ] && ls "$LOVELY_LOG_DIR"/lovely-*.log >/dev/null 2>&1; then
  info "Isolated Lovely log created under $LOVELY_LOG_DIR"
else
  info "WARNING: No isolated Lovely log found under $LOVELY_LOG_DIR"
fi

if [ "$TIMED_OUT" -eq 1 ]; then
  [ -f "$E2E_LOG" ] && tail -n 20 "$E2E_LOG" >&2 || true
  [ -f "$STDOUT_LOG" ] && tail -n 20 "$STDOUT_LOG" >&2 || true
  die "Live Balatro E2E timed out after ${TIMEOUT_SECS}s."
fi

if [ ! -f "$E2E_LOG" ]; then
  [ -f "$STDOUT_LOG" ] && tail -n 30 "$STDOUT_LOG" >&2 || true
  die "E2E event log not created (exit_code=$EXIT_CODE)."
fi

python3 - "$E2E_LOG" "$EXIT_CODE" "$MAX_MOVES" <<'PY'
import json, sys

log_path, exit_code, max_moves = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
events = []
with open(log_path, "r", encoding="utf-8") as f:
    for line in f:
        line = line.strip()
        if line:
            events.append(json.loads(line))

moves = [e for e in events if e.get("event") == "move"]
phases = []
for e in events:
    ph = e.get("phase")
    if ph and ph not in phases:
        phases.append(ph)
errors = [e for e in events if e.get("event") in ("lua_error", "start_run_error", "watchdog_pause")]
exits = [e for e in events if e.get("event") == "exit"]
cycle_breaks = [e for e in moves if e.get("broke_cycle")]
actions = {}
for m in moves:
    a = m.get("action", "?")
    actions[a] = actions.get(a, 0) + 1

max_ante = max((m.get("ante") or 0 for m in moves), default=0)
max_round = max((m.get("round") or 0 for m in moves), default=0)

print(f"[e2e-autoplay] Process exit_code={exit_code}")
print(f"[e2e-autoplay] Moves played: {len(moves)} (target={max_moves}, cycle_breaks={len(cycle_breaks)})")
print(f"[e2e-autoplay] Phases traversed: {', '.join(phases) if phases else 'none'}")
print(f"[e2e-autoplay] Max ante={max_ante}, max round={max_round}")
print(f"[e2e-autoplay] Action breakdown: {json.dumps(actions, sort_keys=True)}")
if exits:
    print(f"[e2e-autoplay] Exit event: {json.dumps(exits[-1], sort_keys=True)}")

ok = True
if exit_code != 0:
    print(f"[e2e-autoplay] FAIL: non-zero exit code {exit_code}", file=sys.stderr)
    ok = False
if errors:
    print(f"[e2e-autoplay] FAIL: {len(errors)} error/pause events: {errors}", file=sys.stderr)
    ok = False
if not exits or exits[-1].get("code") != 0:
    print(f"[e2e-autoplay] FAIL: missing clean exit event", file=sys.stderr)
    ok = False
if len(moves) < min(10, max_moves):
    print(f"[e2e-autoplay] FAIL: too few moves played ({len(moves)})", file=sys.stderr)
    ok = False
if "Playing" not in phases or "BlindSelect" not in phases:
    print(f"[e2e-autoplay] FAIL: expected Playing and BlindSelect phases, got {phases}", file=sys.stderr)
    ok = False

sys.exit(0 if ok else 1)
PY
