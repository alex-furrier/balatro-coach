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

    def test_retail_requires_complete_comparisons(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            trace = Path(tmp) / "trace.jsonl"
            for field in ("engine", "engine.chips", "real", "real.round.chips"):
                with self.subTest(field=field):
                    records = _clean_records()
                    parent = records[1]
                    *parts, key = field.split(".")
                    for part in parts:
                        parent = parent[part]
                    del parent[key]
                    if field == "engine":
                        del records[0]["engine"]
                    _write_trace(trace, records)
                    audit = gate.audit_watch_jsonl(trace)
                    self.assertIn(f"move 1: missing {field}", audit.failures)

    def test_retail_rejects_identity_changes_without_explicit_seed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            trace = Path(tmp) / "trace.jsonl"
            for field in ("seed", "deck", "stake"):
                with self.subTest(field=field):
                    records = _clean_records()
                    records[1]["real"][field] = "OTHER"
                    _write_trace(trace, records)
                    audit = gate.audit_watch_jsonl(trace)
                    self.assertIn(f"move 1: {field} mismatch", " ".join(audit.failures))

    def test_terminal_claim_is_not_play_or_a_comparison(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            trace = Path(tmp) / "trace.jsonl"
            _write_trace(trace, [{"real": {"seed": "GOLD0001", "stake": "GOLD", "deck": "RED"}, "end": "WON"}])
            audit = gate.audit_watch_jsonl(trace)
            self.assertIn("no executed moves", audit.failures)
            self.assertIn("no chip comparisons", audit.failures)

    def test_engine_only_trace_is_dry_run_only(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            trace = Path(tmp) / "trace.jsonl"
            records = _clean_records()
            for snapshot in records[:2]:
                del snapshot["real"]
            _write_trace(trace, records)
            self.assertFalse(gate.audit_watch_jsonl(trace).passed)
            self.assertTrue(gate.audit_watch_jsonl(trace, require_retail=False).passed)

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
