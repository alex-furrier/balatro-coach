"""Exercise the release benchmark preset without starting Cargo or inference."""

import os
from pathlib import Path
import subprocess
import sys
import unittest

from scripts import tasks


class BenchGateTests(unittest.TestCase):
    def test_release_preset_and_explicit_gold_floor(self):
        model = str(Path(__file__).resolve())
        args = tasks.bench_args([], model)
        for flag, expected in {
            "--white": "32", "--gold": "64", "--min-white-wr": "0.85",
            "--max-exec-errors": "0", "--max-abstains": "0", "--max-step-caps": "0",
            "--model": model,
        }.items():
            self.assertEqual(args[args.index(flag) + 1], expected)
        self.assertNotIn("--min-gold-wr", args)
        args = tasks.bench_args(["--model", model, "--min-gold-wr", "20"], "unused")
        self.assertEqual(args[args.index("--model") + 1], model)
        self.assertEqual(args[args.index("--min-gold-wr") + 1], "20")

    def test_bad_invocations_fail_before_build(self):
        env = os.environ.copy()
        env.pop("BALATRO_COACH_MODEL", None)
        for args, reason in [
            (["bench-gate"], "BALATRO_COACH_MODEL"),
            (["bench-gate", "--model", "missing.onnx"], "missing.onnx"),
            (["bench-gate", "--max-step-caps", "1"], "unrecognized arguments"),
            (["check", "--ignored"], "unrecognized arguments"),
        ]:
            with self.subTest(args=args):
                result = subprocess.run([sys.executable, tasks.__file__, *args], env=env,
                                        capture_output=True, text=True)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn(reason, result.stderr)
