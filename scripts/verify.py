"""Smoke verification for balatro-coach-helper CLI and Steamodded Lua tests."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EXE_SUFFIX = ".exe" if os.name == "nt" else ""
LUA_TESTS = (
    ROOT / "tests" / "lua" / "test_public.lua",
    ROOT / "tests" / "lua" / "test_view.lua",
    ROOT / "tests" / "lua" / "test_exec.lua",
)


def find_helper() -> Path:
    for profile in ("release", "debug"):
        cand = ROOT / "target" / profile / f"balatro-coach-helper{EXE_SUFFIX}"
        if cand.is_file():
            return cand
    raise FileNotFoundError(
        "balatro-coach-helper binary not found in target/release or target/debug; "
        "run `cargo build --release --locked` first."
    )


def verify_cli(binary: Path) -> None:
    help_res = subprocess.run([str(binary), "--help"], capture_output=True, text=True, check=False)
    assert help_res.returncode == 0, f"--help failed ({help_res.returncode}): {help_res.stderr}"
    assert "balatro-coach-helper" in help_res.stdout, f"unexpected --help output: {help_res.stdout}"

    bad_res = subprocess.run([str(binary), "--unknown"], capture_output=True, text=True, check=False)
    assert bad_res.returncode != 0, "expected nonzero exit for --unknown"

    fixture = {
        "schema": "public-hand/v1",
        "snapshot_id": "verify-round-eval",
        "phase": "ROUND_EVAL",
    }
    with tempfile.TemporaryDirectory() as tmpdir:
        fixture_path = Path(tmpdir) / "round_eval.json"
        fixture_path.write_text(json.dumps(fixture), encoding="utf-8")
        once_res = subprocess.run(
            [str(binary), "--once", str(fixture_path)],
            capture_output=True,
            text=True,
            check=False,
        )
    assert once_res.returncode == 0, f"--once failed ({once_res.returncode}): {once_res.stderr}"
    hint = json.loads(once_res.stdout)
    assert hint.get("status") == "ok", f"expected status == 'ok', got: {hint}"
    assert hint.get("top_move", {}).get("kind") == "cash_out", (
        f"expected top_move.kind == 'cash_out', got: {hint}"
    )


def verify_lua() -> str:
    luajit = shutil.which("luajit")
    if not luajit:
        return "LuaJIT not installed (skipped 3 Lua test suites)"
    for test_file in LUA_TESTS:
        subprocess.run([luajit, str(test_file)], cwd=ROOT, check=True)
    return f"3 LuaJIT suites passed ({len(LUA_TESTS)} files)"


def main() -> None:
    binary = find_helper()
    verify_cli(binary)
    lua_status = verify_lua()
    print(f"PASS: {binary.name} --help, --unknown, --once ROUND_EVAL (cash_out); {lua_status}")


if __name__ == "__main__":
    main()
