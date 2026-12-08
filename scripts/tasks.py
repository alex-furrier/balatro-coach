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
    parser.add_argument("task", choices=("setup", "run", "check", "build", "verify"))
    task = parser.parse_args().task
    if task == "setup":
        run("cargo", "fetch", "--locked")
    elif task == "run":
        run("cargo", "run", "--locked")
    elif task == "check":
        run(sys.executable, "scripts/context-check.py")
        run("cargo", "clippy", "--workspace", "--all-targets", "--locked")
        run("cargo", "test", "--workspace", "--locked")
    elif task == "build":
        run("cargo", "build", "--release", "--locked")
    else:
        run("cargo", "build", "--release", "--locked")
        run(sys.executable, "scripts/verify.py")


if __name__ == "__main__":
    main()
