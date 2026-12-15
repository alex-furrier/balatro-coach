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


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "task",
        choices=("setup", "run", "check", "build", "verify", "bench-gate", "gold-parity-gate"),
    )
    args, extra = parser.parse_known_args()
    task = args.task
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
        run("cargo", "build", "--release", "--locked", "--example", "bench_strength")
        cmd = [
            str(ROOT / "target" / "release" / "examples" / "bench_strength"),
            "--white",
            "32",
            "--gold",
            "64",
            "--unlocks",
            "random",
            "--with-solvers",
            "--min-white-wr",
            "0.85",
            "--max-exec-errors",
            "0",
            "--max-abstains",
            "0",
        ]
        model = os.environ.get("BALATRO_COACH_MODEL")
        if model:
            cmd.extend(["--model", model])
        run(*cmd)
    elif task == "gold-parity-gate":
        run(sys.executable, "scripts/gold_parity_gate.py", *extra)
    else:
        run("cargo", "build", "--release", "--locked")
        run(sys.executable, "scripts/verify.py")


if __name__ == "__main__":
    main()
