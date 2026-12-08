use std::fs;
use std::path::Path;
use std::process::Command;

use balatro_coach::advisor::Recommendation;
use balatro_coach::hint::{format_cash_out, is_round_eval};
use balatro_coach::why::{cash_out_why, explain};
use serde_json::{json, Value};

const ONNX_PATH: &str = "/tmp/balatro-coach-onnx/balatro-coach-SP320M.onnx";

fn make_rec(kind: &str) -> Recommendation {
    Recommendation {
        action_type: 0,
        kind: kind.into(),
        prob: 0.75,
        positions: Vec::new(),
        slot: Some(0),
        move_to: None,
        targets: Vec::new(),
        hand_name: None,
        expected_chips: None,
    }
}

#[test]
fn why_all_five_states_are_factual_and_ascii() {
    // 1a. Playing: Play (one-shot clear + saved hands)
    let mut play_rec = make_rec("play");
    play_rec.positions = vec![0, 1, 2, 3, 4];
    play_rec.hand_name = Some("Flush".into());
    play_rec.expected_chips = Some(360.0);
    let play_payload = json!({"phase": "Playing", "chips": 0.0, "requirement": 300.0, "hands_left": 4});
    let w_play = explain("Playing", &play_rec, &play_payload, "Flush", None, None, None);
    assert!(!w_play.why.is_empty() && w_play.why.is_ascii());
    assert!(!w_play.tldr.is_empty() && w_play.tldr.is_ascii());
    assert!(w_play.why.contains("Clears now"), "got: {}", w_play.why);

    // 1b. Playing: Discard (keeps Pair of Queens)
    let mut disc_rec = make_rec("discard");
    disc_rec.positions = vec![2, 3, 4];
    let disc_payload = json!({
        "phase": "Playing",
        "cards": [
            {"rank": "Queen", "suit": "Spades"},
            {"rank": "Queen", "suit": "Hearts"},
            {"rank": "2", "suit": "Clubs"},
            {"rank": "5", "suit": "Diamonds"},
            {"rank": "8", "suit": "Clubs"}
        ]
    });
    let w_disc = explain("Playing", &disc_rec, &disc_payload, "Discard 3 cards", None, None, None);
    assert!(w_disc.why.is_ascii() && w_disc.why.contains("Pair of Queens"), "got: {}", w_disc.why);

    // 2. Shop (interest awareness)
    let shop_rec = make_rec("buy_shop");
    let shop_payload = json!({"phase": "Shop", "money": 14.0});
    let w_shop = explain("Shop", &shop_rec, &shop_payload, "Blueprint", Some("j_blueprint"), Some(4), None);
    assert!(w_shop.why.is_ascii() && w_shop.why.contains("interest"), "got: {}", w_shop.why);

    // 3. BlindSelect
    let bs_rec = make_rec("skip_blind");
    let bs_payload = json!({"phase": "BlindSelect", "small_tag": "tag_rare"});
    let w_bs = explain("BlindSelect", &bs_rec, &bs_payload, "Rare Tag", Some("tag_rare"), None, None);
    assert!(!w_bs.why.is_empty() && w_bs.why.is_ascii());

    // 4. Pack
    let mut pk_rec = make_rec("pick_pack");
    pk_rec.targets = vec![0, 1];
    let pk_payload = json!({
        "phase": "Pack",
        "hand": [
            {"rank": "Ace", "suit": "Spades"},
            {"rank": "King", "suit": "Diamonds"}
        ]
    });
    let w_pk = explain("Pack", &pk_rec, &pk_payload, "The Empress", Some("c_empress"), None, None);
    assert_eq!(w_pk.why, "Makes AS, KD Mult cards");
    assert!(w_pk.why.is_ascii());

    // 5. CashOut (omits filler why; keeps tldr)
    let w_co = cash_out_why();
    assert_eq!(w_co.why, "");
    assert_eq!(w_co.tldr, "Cash out");
    assert!(w_co.why.is_ascii() && w_co.tldr.is_ascii());
}

#[test]
fn round_eval_cash_out_hint_matches_lua_contract() {
    let payload = json!({"phase": "RoundEval", "snapshot_id": 42});
    assert!(is_round_eval(&payload));
    let raw = serde_json::to_string(&payload).unwrap();
    let hint = format_cash_out(&raw, &payload);
    assert_eq!(hint["status"], "ok");
    assert_eq!(hint["scope"], "round-eval");
    assert_eq!(hint["request"], raw);
    assert_eq!(hint["snapshot_id"], 42);
    assert_eq!(hint["top_move"]["kind"], "cash_out");
    assert_eq!(hint["top_move"]["action"], "Cash Out");
    assert_eq!(hint["top_move"]["prob"], 1.0);
    assert_eq!(hint["choices"][0]["action"], "Cash Out");
    assert!(hint["why"].as_str().unwrap().is_ascii());
}

#[test]
fn cli_help_and_once_mode() {
    let bin = env!("CARGO_BIN_EXE_balatro-coach-helper");
    let help = Command::new(bin).arg("--help").output().expect("run --help");
    assert!(help.status.success(), "--help failed: {}", String::from_utf8_lossy(&help.stderr));
    assert!(String::from_utf8_lossy(&help.stdout).contains("balatro-coach-helper"));

    let tmp_dir = std::env::temp_dir().join(format!("balatro-coach-cli-test-{}", std::process::id()));
    fs::create_dir_all(&tmp_dir).unwrap();

    // --once on RoundEval works without ONNX
    let co_path = tmp_dir.join("round_eval.json");
    fs::write(&co_path, r#"{"phase":"ROUND_EVAL"}"#).unwrap();
    let co_out = Command::new(bin).args(["--once", co_path.to_str().unwrap()]).output().expect("run --once round_eval");
    assert!(co_out.status.success(), "stderr: {}", String::from_utf8_lossy(&co_out.stderr));
    let co_json: Value = serde_json::from_slice(&co_out.stdout).expect("valid cash_out json");
    assert_eq!(co_json["top_move"]["kind"], "cash_out");

    // --once on Playing with real ONNX if present
    if Path::new(ONNX_PATH).exists() {
        let play_path = tmp_dir.join("playing.json");
        let sample = json!({
            "phase": "Playing",
            "blind": "bl_small",
            "requirement": 300.0,
            "chips": 0.0,
            "hands_left": 4,
            "discards_left": 3,
            "deck_count": 44,
            "hand": [
                {"rank": "Ace", "suit": "Spades"},
                {"rank": "K", "suit": "Spades"},
                {"rank": "Q", "suit": "Spades"},
                {"rank": "J", "suit": "Spades"},
                {"rank": "10", "suit": "Spades"},
                {"rank": "2", "suit": "Hearts"},
                {"rank": "4", "suit": "Clubs"},
                {"rank": "7", "suit": "Diamonds"}
            ],
            "jokers": [{"key": "j_joker"}]
        });
        fs::write(&play_path, serde_json::to_string(&sample).unwrap()).unwrap();
        let out = Command::new(bin)
            .args(["--weights", ONNX_PATH, "--once", play_path.to_str().unwrap()])
            .output()
            .expect("run --once playing");
        assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        let v: Value = serde_json::from_slice(&out.stdout).expect("valid policy_hint json");
        assert_eq!(v["status"], "ok");
        assert_eq!(v["scope"], "playing");
        assert!(!v["choices"].as_array().unwrap().is_empty());
        assert!(v["why"].as_str().unwrap().is_ascii());
    }

    let _ = fs::remove_dir_all(&tmp_dir);
}
