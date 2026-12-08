#!/bin/sh
# Real scripted live-Balatro E2E autoplay harness (macOS arm64).
# Launches real Balatro.app + Lovely + Steamodded + repo BalatroCoach inside a
# temporary isolated HOME so real user save data is NEVER touched or modified.
#
# Usage:
#   sh scripts/e2e_balatro_autoplay.sh                 # single run (env-configurable)
#   sh scripts/e2e_balatro_autoplay.sh --full          # 1 full game to Game Over / Ante 8 Win
#   sh scripts/e2e_balatro_autoplay.sh --full-suite    # 2 full games: fixed COACHE2E + random seed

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

MODE="single"
for arg in "$@"; do
  case "$arg" in
    --full) MODE="full" ;;
    --full-suite) MODE="full-suite" ;;
    *)
      printf '[e2e-autoplay] ERROR: unknown argument: %s\n' "$arg" >&2
      exit 2
      ;;
  esac
done

FULL_GAME="${BALATRO_COACH_E2E_FULL_GAME:-0}"
if [ "$MODE" = "full" ] || [ "$MODE" = "full-suite" ]; then
  FULL_GAME=1
fi

if [ "$FULL_GAME" = "1" ]; then
  DEFAULT_MAX_MOVES=600
  DEFAULT_TIMEOUT=600
else
  DEFAULT_MAX_MOVES=35
  DEFAULT_TIMEOUT=120
fi

MAX_MOVES="${BALATRO_COACH_E2E_MAX_MOVES:-$DEFAULT_MAX_MOVES}"
SEED="${BALATRO_COACH_E2E_SEED:-COACHE2E}"
TIMEOUT_SECS="${BALATRO_COACH_E2E_TIMEOUT:-$DEFAULT_TIMEOUT}"
KEEP_TMP="${KEEP_E2E_TMP:-0}"

info() { printf '[e2e-autoplay] %s\n' "$*"; }
die() { printf '[e2e-autoplay] ERROR: %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = "Darwin" ] || die "This harness requires macOS."
[ -x "$BALATRO_LOVE_BIN" ] || die "Balatro love binary not found: $BALATRO_LOVE_BIN"
[ -f "$LOVELY_DYLIB" ] || die "liblovely.dylib not found: $LOVELY_DYLIB"
[ -d "$REAL_MODS_DIR/smods" ] || die "Steamodded (smods) not found in $REAL_MODS_DIR/smods"
[ -d "$REAL_MODS_DIR/BalatroCoach/native" ] || die "Native runtime dir not found in $REAL_MODS_DIR/BalatroCoach/native"

CURRENT_TMP_HOME=""
CURRENT_LOVE_PID=""

cleanup_current() {
  if [ -n "$CURRENT_LOVE_PID" ] && kill -0 "$CURRENT_LOVE_PID" 2>/dev/null; then
    kill -TERM "$CURRENT_LOVE_PID" 2>/dev/null || true
    sleep 1
    if kill -0 "$CURRENT_LOVE_PID" 2>/dev/null; then
      kill -KILL "$CURRENT_LOVE_PID" 2>/dev/null || true
    fi
  fi
  CURRENT_LOVE_PID=""
  if [ "$KEEP_TMP" != "1" ] && [ -n "$CURRENT_TMP_HOME" ] && [ -d "$CURRENT_TMP_HOME" ]; then
    rm -rf "$CURRENT_TMP_HOME"
  elif [ -n "$CURRENT_TMP_HOME" ]; then
    info "Preserved temp HOME: $CURRENT_TMP_HOME"
  fi
  CURRENT_TMP_HOME=""
}
trap cleanup_current EXIT INT TERM

generate_random_seed() {
  python3 -c 'import secrets; alpha = "123456789ABCDEFGHJKLMNPQRSTUVWXYZ"; print("".join(secrets.choice(alpha) for _ in range(8)))'
}

run_one_game() {
  run_label="$1"
  run_seed="$2"

  TMP_HOME="$(mktemp -d "${TMPDIR:-/tmp}/balatro-coach-e2e-XXXXXX")"
  CURRENT_TMP_HOME="$TMP_HOME"
  E2E_LOG="$TMP_HOME/e2e_events.jsonl"
  STDOUT_LOG="$TMP_HOME/balatro_stdout.log"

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
  mkdir -p "$ISO_COACH/native" "$TMP_HOME/.local/share" "$TMP_HOME/.config"

  ln -s "$REAL_MODS_DIR/smods" "$ISO_MODS/smods"
  cp "$REPO_ROOT"/mod/BalatroCoach/*.lua "$ISO_COACH/"
  cp "$REPO_ROOT/mod/BalatroCoach/BalatroCoach.json" "$ISO_COACH/"

  # Prefer freshly built repo dylib if present; symlink model/runtime files from installed native dir.
  REPO_DYLIB="$REPO_ROOT/target/release/libbalatro_coach.dylib"
  for f in "$REAL_MODS_DIR/BalatroCoach/native"/*; do
    [ -e "$f" ] || continue
    base="$(basename -- "$f")"
    if [ "$base" = "libbalatro_coach.dylib" ] && [ -f "$REPO_DYLIB" ]; then
      ln -s "$REPO_DYLIB" "$ISO_COACH/native/libbalatro_coach.dylib"
    else
      ln -s "$f" "$ISO_COACH/native/$base"
    fi
  done
  if [ ! -e "$ISO_COACH/native/libbalatro_coach.dylib" ] && [ -f "$REPO_DYLIB" ]; then
    ln -s "$REPO_DYLIB" "$ISO_COACH/native/libbalatro_coach.dylib"
  fi

  info "=== [$run_label] Isolated HOME: $TMP_HOME ==="
  info "[$run_label] Launching real Balatro (seed=$run_seed, full_game=$FULL_GAME, max_moves=$MAX_MOVES, timeout=${TIMEOUT_SECS}s)..."

  /usr/bin/arch -arm64 env \
    HOME="$TMP_HOME" \
    XDG_DATA_HOME="$TMP_HOME/.local/share" \
    XDG_CONFIG_HOME="$TMP_HOME/.config" \
    DYLD_INSERT_LIBRARIES="$LOVELY_DYLIB" \
    BALATRO_COACH_E2E_AUTOPILOT=1 \
    BALATRO_COACH_E2E_MAX_MOVES="$MAX_MOVES" \
    BALATRO_COACH_E2E_SEED="$run_seed" \
    BALATRO_COACH_E2E_LOG="$E2E_LOG" \
    "$BALATRO_LOVE_BIN" >"$STDOUT_LOG" 2>&1 &
  CURRENT_LOVE_PID=$!

  ELAPSED=0
  TIMED_OUT=0
  while kill -0 "$CURRENT_LOVE_PID" 2>/dev/null; do
    if [ "$ELAPSED" -ge "$TIMEOUT_SECS" ]; then
      TIMED_OUT=1
      info "[$run_label] Timeout (${TIMEOUT_SECS}s) reached; terminating owned Balatro PID $CURRENT_LOVE_PID..."
      kill -TERM "$CURRENT_LOVE_PID" 2>/dev/null || true
      sleep 1
      kill -KILL "$CURRENT_LOVE_PID" 2>/dev/null || true
      break
    fi
    sleep 1
    ELAPSED=$((ELAPSED + 1))
  done

  EXIT_CODE=0
  wait "$CURRENT_LOVE_PID" || EXIT_CODE=$?
  CURRENT_LOVE_PID=""

  # Verify real save profile was untouched.
  if [ -n "$BEFORE_PROFILE" ] && [ -f "$REAL_PROFILE" ]; then
    AFTER_PROFILE="$(stat -f '%m:%z' "$REAL_PROFILE")"
    if [ "$BEFORE_PROFILE" != "$AFTER_PROFILE" ]; then
      die "[$run_label] Real Balatro profile changed ($BEFORE_PROFILE -> $AFTER_PROFILE)!"
    fi
    info "[$run_label] Save-data isolation verified: real profile untouched ($AFTER_PROFILE)."
  fi

  # Verify Lovely wrote logs inside isolated HOME.
  LOVELY_LOG_DIR="$ISO_MODS/lovely/log"
  if [ -d "$LOVELY_LOG_DIR" ] && ls "$LOVELY_LOG_DIR"/lovely-*.log >/dev/null 2>&1; then
    info "[$run_label] Isolated Lovely log created under $LOVELY_LOG_DIR"
  else
    info "[$run_label] WARNING: No isolated Lovely log found under $LOVELY_LOG_DIR"
  fi

  if [ "$TIMED_OUT" -eq 1 ]; then
    [ -f "$E2E_LOG" ] && tail -n 20 "$E2E_LOG" >&2 || true
    [ -f "$STDOUT_LOG" ] && tail -n 20 "$STDOUT_LOG" >&2 || true
    die "[$run_label] Live Balatro E2E timed out after ${TIMEOUT_SECS}s."
  fi

  if [ ! -f "$E2E_LOG" ]; then
    [ -f "$STDOUT_LOG" ] && tail -n 30 "$STDOUT_LOG" >&2 || true
    die "[$run_label] E2E event log not created (exit_code=$EXIT_CODE)."
  fi

  python3 - "$E2E_LOG" "$EXIT_CODE" "$MAX_MOVES" "$FULL_GAME" "$run_label" "$run_seed" "$ELAPSED" <<'PY'
import json, sys

log_path = sys.argv[1]
exit_code = int(sys.argv[2])
max_moves = int(sys.argv[3])
full_game = sys.argv[4] == "1"
run_label = sys.argv[5]
run_seed = sys.argv[6]
elapsed = int(sys.argv[7])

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
policy_issues = [e for e in events if e.get("event") == "policy_issue"]
exits = [e for e in events if e.get("event") == "exit"]
cycle_breaks = [e for e in moves if e.get("broke_cycle")]
actions = {}
for m in moves:
    a = m.get("action", "?")
    actions[a] = actions.get(a, 0) + 1

max_ante = max((m.get("ante") or 0 for m in moves), default=0)
max_round = max((m.get("round") or 0 for m in moves), default=0)
last_exit = exits[-1] if exits else {}
final_ante = last_exit.get("ante") or max_ante
final_round = last_exit.get("round") or max_round
outcome = last_exit.get("reason", "unknown")

print(f"[e2e-autoplay] [{run_label}] seed={run_seed} outcome={outcome} elapsed={elapsed}s exit_code={exit_code}")
print(f"[e2e-autoplay] [{run_label}] Moves={len(moves)} (cap={max_moves}, cycle_breaks={len(cycle_breaks)}, policy_issues={len(policy_issues)})")
print(f"[e2e-autoplay] [{run_label}] Final ante={final_ante}, round={final_round} (max ante={max_ante}, max round={max_round})")
print(f"[e2e-autoplay] [{run_label}] Phases: {', '.join(phases) if phases else 'none'}")
print(f"[e2e-autoplay] [{run_label}] Actions: {json.dumps(actions, sort_keys=True)}")
if exits:
    print(f"[e2e-autoplay] [{run_label}] Exit event: {json.dumps(last_exit, sort_keys=True)}")

ok = True
if exit_code != 0:
    print(f"[e2e-autoplay] FAIL [{run_label}]: non-zero exit code {exit_code}", file=sys.stderr)
    ok = False
if errors:
    print(f"[e2e-autoplay] FAIL [{run_label}]: {len(errors)} error/pause events: {errors}", file=sys.stderr)
    ok = False
if policy_issues:
    print(f"[e2e-autoplay] FAIL [{run_label}]: {len(policy_issues)} unexpected policy abstain/error events: {policy_issues}", file=sys.stderr)
    ok = False
if not exits or last_exit.get("code") != 0:
    print(f"[e2e-autoplay] FAIL [{run_label}]: missing clean exit event", file=sys.stderr)
    ok = False
if full_game and outcome not in ("game_over", "run_won"):
    print(f"[e2e-autoplay] FAIL [{run_label}]: full-game run did not reach completion (outcome={outcome})", file=sys.stderr)
    ok = False
if len(moves) < min(10, max_moves):
    print(f"[e2e-autoplay] FAIL [{run_label}]: too few moves played ({len(moves)})", file=sys.stderr)
    ok = False
if "Playing" not in phases or "BlindSelect" not in phases:
    print(f"[e2e-autoplay] FAIL [{run_label}]: expected Playing and BlindSelect phases, got {phases}", file=sys.stderr)
    ok = False

sys.exit(0 if ok else 1)
PY

  cleanup_current
}

if [ "$MODE" = "full-suite" ]; then
  RANDOM_SEED="$(generate_random_seed)"
  info "Running 2 full-game live Balatro E2E runs: fixed=$SEED, random=$RANDOM_SEED"
  run_one_game "fixed" "$SEED"
  run_one_game "random" "$RANDOM_SEED"
  info "ALL 2 FULL-GAME LIVE E2E RUNS PASSED (fixed=$SEED, random=$RANDOM_SEED)."
else
  run_one_game "single" "$SEED"
fi
