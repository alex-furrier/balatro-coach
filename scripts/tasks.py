"""Small native-command router; run from any working directory."""

import argparse
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def run(*command):
    env = {**os.environ, "CARGO_BUILD_JOBS": os.environ.get("CARGO_BUILD_JOBS", "2")}
    subprocess.run(command, cwd=ROOT, env=env, check=True)


def bench_args(extra: list[str], env_model: str | None) -> list[str]:
    parser = argparse.ArgumentParser(prog="tasks.py bench-gate", allow_abbrev=False)
    parser.add_argument("--model", default=env_model)
    parser.add_argument("--min-gold-wr")
    opts = parser.parse_args(extra)
    if not opts.model:
        parser.error("provide --model or set BALATRO_COACH_MODEL")
    model = Path(opts.model).expanduser().resolve()
    if not model.is_file():
        parser.error(f"model not found: {model}")
    args = [
        "--model", str(model), "--white", "32", "--gold", "64",
        "--unlocks", "random", "--with-solvers", "--min-white-wr", "0.85",
        "--max-exec-errors", "0", "--max-abstains", "0", "--max-step-caps", "0",
    ]
    if opts.min_gold_wr is not None:
        args.extend(["--min-gold-wr", opts.min_gold_wr])
    return args


def main():
    parser = argparse.ArgumentParser(allow_abbrev=False)
    parser.add_argument(
        "task",
        choices=("setup", "run", "check", "build", "verify", "bench-gate", "gold-parity-gate"),
    )
    parser.add_argument("extra", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    task, extra = args.task, args.extra
    if extra and task not in ("bench-gate", "gold-parity-gate"):
        parser.error(f"unrecognized arguments: {' '.join(extra)}")
    if task == "setup":
        run("cargo", "fetch", "--locked")
    elif task == "run":
        run("cargo", "run", "--locked")
    elif task == "check":
        run(sys.executable, "scripts/context-check.py")
        run("cargo", "clippy", "--workspace", "--all-targets", "--locked")
        run("cargo", "test", "--workspace", "--locked")
        run("cargo", "test", "--locked", "--example", "bench_strength")
        run(sys.executable, "-m", "unittest", "discover", "-s", "tests", "-p", "test_*.py")
    elif task == "build":
        run("cargo", "build", "--release", "--locked")
    elif task == "bench-gate":
        preset = bench_args(extra, os.environ.get("BALATRO_COACH_MODEL"))
        run("cargo", "run", "--release", "--locked", "--example", "bench_strength", "--", *preset)
    elif task == "gold-parity-gate":
        run(sys.executable, "scripts/gold_parity_gate.py", *extra)
    else:
        run("cargo", "build", "--release", "--locked")
        run(sys.executable, "scripts/verify.py")


if __name__ == "__main__":
    main()
