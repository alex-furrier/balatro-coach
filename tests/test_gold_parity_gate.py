"""Unit tests for scripts/gold_parity_gate.py trace auditing and CLI."""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
SCRIPT_PATH = REPO_ROOT / "scripts" / "gold_parity_gate.py"

_spec = importlib.util.spec_from_file_location("gold_parity_gate", SCRIPT_PATH)
assert _spec and _spec.loader
gate = importlib.util.module_from_spec(_spec)
sys.modules["gold_parity_gate"] = gate
_spec.loader.exec_module(gate)


def _write_trace(path: Path, records: list[dict]) -> None:
    path.write_text("\n".join(json.dumps(r) for r in records) + "\n", encoding="utf-8")


def _clean_records(seed: str = "GOLD0001", end: str = "lost", won_flag: bool = False) -> list[dict]:
    state = "GAME_OVER" if end == "lost" else "SHOP"
    return [
        {
            "move": 0,
            "real": {"seed": seed, "stake": "GOLD", "deck": "RED", "ante_num": 1, "state": "BLIND_SELECT", "won": False, "round": {"chips": 0}},
            "engine": {"ante": 1, "chips": 0, "won": False},
            "start_diffs": [],
        },
        {
            "move": 1,
            "executed": "PLAY",
            "real": {"seed": seed, "stake": "GOLD", "deck": "RED", "ante_num": 8, "state": state, "won": won_flag, "round": {"chips": 400000}},
            "engine": {"ante": 8, "chips": 400000, "won": end == "WON"},
            "diffs": [],
            "chips_readback": [],
        },
        {"end": end, "moves": 1, "drifts": 0},
    ]


class GoldParityGateTests(unittest.TestCase):
    def test_clean_retail_trace_passes_and_normalizes_game_over_won_flag(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            trace = Path(tmp) / "VL18P82N.jsonl"
            _write_trace(trace, _clean_records(seed="VL18P82N", end="lost", won_flag=True))
            audit = gate.audit_watch_jsonl(trace, expected_seed="VL18P82N")
            self.assertTrue(audit.passed, audit.failures)
            self.assertFalse(audit.won)
            self.assertEqual(audit.moves, 1)

    def test_state_drift_fails_gate(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            trace = Path(tmp) / "GOLD0001.jsonl"
            recs = _clean_records(seed="GOLD0001")
            recs[1]["diffs"] = ["hand[0].debuff: real=False engine=True"]
            _write_trace(trace, recs)
            audit = gate.audit_watch_jsonl(trace, expected_seed="GOLD0001")
            self.assertFalse(audit.passed)
            self.assertEqual(len(audit.state_drifts), 1)

    def test_chip_diff_fails_gate(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            trace = Path(tmp) / "GOLD0012.jsonl"
            recs = _clean_records(seed="GOLD0012", end="WON", won_flag=True)
            recs[1]["real"]["round"]["chips"] = 117323
            recs[1]["engine"]["chips"] = 117322
            _write_trace(trace, recs)
            audit = gate.audit_watch_jsonl(trace, expected_seed="GOLD0012")
            self.assertFalse(audit.passed)
            self.assertEqual(len(audit.chip_diffs), 1)

    def test_fallback_and_rejection_fail_gate(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            trace = Path(tmp) / "COACHE2E.jsonl"
            recs = _clean_records(seed="COACHE2E")
            recs[1]["fallback"] = True
            recs[1]["real_error"] = "RPC rejected"
            _write_trace(trace, recs)
            audit = gate.audit_watch_jsonl(trace, expected_seed="COACHE2E")
            self.assertFalse(audit.passed)
            self.assertEqual(len(audit.fallbacks), 1)
            self.assertEqual(len(audit.rejections), 1)

    def test_verify_only_cli_exit_codes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            good = Path(tmp) / "good.jsonl"
            _write_trace(good, _clean_records(seed="F57VSZ8J", end="WON", won_flag=True))
            res_ok = subprocess.run(
                [sys.executable, str(SCRIPT_PATH), "--verify-only", str(good)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res_ok.returncode, 0, res_ok.stdout + res_ok.stderr)

            bad = Path(tmp) / "bad.jsonl"
            recs = _clean_records(seed="STALLED1")
            recs[-1] = {"end": "stalled", "moves": 1, "drifts": 0}
            _write_trace(bad, recs)
            res_fail = subprocess.run(
                [sys.executable, str(SCRIPT_PATH), "--verify-only", str(bad)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res_fail.returncode, 1, res_fail.stdout + res_fail.stderr)


if __name__ == "__main__":
    unittest.main()
