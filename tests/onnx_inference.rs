use std::path::Path;

use balatro_coach::advisor::{advise, AdviceResult};
use balatro_coach::onnx_policy::OnnxPolicy;
use balatro_coach_obs::json_input::build_from_public_json;
use balatro_coach_obs::tensors::{
    ACTION_BUY_AND_USE, ACTION_BUY_SHOP, ACTION_DISCARD, ACTION_OPEN_PACK, ACTION_PICK_PACK,
    ACTION_PLAY, ACTION_REROLL_SHOP, ACTION_SELECT_BLIND, ACTION_SKIP_BLIND, ACTION_SKIP_PACK,
    ACTION_NEXT_ROUND,
};
use serde_json::json;

const ONNX_PATH: &str = "/tmp/balatro-coach-onnx/balatro-coach-SP320M.onnx";

fn assert_valid_advice(res: &AdviceResult, expected_phase: &str) {
    assert_eq!(res.phase, expected_phase);
    assert!(res.value.is_finite(), "value must be finite");
    assert!(res.latency_ms.is_finite() && res.latency_ms >= 0.0);
    assert!(!res.recommendations.is_empty(), "expected at least one recommendation");
    for rec in &res.recommendations {
        assert!(rec.prob.is_finite() && rec.prob > 0.0 && rec.prob <= 1.0 + 1e-5, "bad prob: {}", rec.prob);
    }
    for w in res.recommendations.windows(2) {
        assert!(w[0].prob >= w[1].prob - 1e-7, "recommendations must be sorted descending");
    }
}

#[test]
fn onnx_advise_all_four_phases_and_warm_latency() {
    let model_path = Path::new(ONNX_PATH);
    if !model_path.exists() {
        eprintln!("skipping ONNX integration test: {} not found", model_path.display());
        return;
    }

    let mut policy = OnnxPolicy::load(model_path).expect("OnnxPolicy::load should succeed");

    // 1. Playing phase
    let playing = build_from_public_json(&json!({
        "phase": "Playing",
        "blind": "bl_small",
        "requirement": 300.0,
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
    })).expect("Playing bundle");
    let play_res = advise(&mut policy, &playing, 5).expect("Playing advise");
    assert_valid_advice(&play_res, "Playing");
    let top_play = &play_res.recommendations[0];
    println!("Playing top-1: {:?}", top_play);
    assert!(matches!(top_play.action_type, ACTION_PLAY | ACTION_DISCARD));
    assert!(!top_play.positions.is_empty());
    if top_play.action_type == ACTION_PLAY {
        assert!(top_play.hand_name.is_some());
        assert!(top_play.expected_chips.is_some());
    }

    // Warm CPU latency: mean over 10 runs on Playing
    let mut total_ms = 0.0;
    for _ in 0..10 {
        let r = advise(&mut policy, &playing, 5).expect("warm run");
        total_ms += r.latency_ms;
    }
    let mean_ms = total_ms / 10.0;
    println!("Warm CPU latency (mean over 10 Playing runs): {:.2} ms", mean_ms);

    // 2. Shop phase
    let shop = build_from_public_json(&json!({
        "phase": "Shop",
        "blind_states": ["Defeated", "Upcoming", "Upcoming"],
        "money": 10.0,
        "deck_count": 52,
        "shop_cards": [{"key": "j_joker", "cost": 2}],
        "shop_vouchers": [{"key": "v_overstock_norm", "cost": 10}],
        "shop_boosters": [{"key": "p_arcana_normal_1", "cost": 4}]
    })).expect("Shop bundle");
    let shop_res = advise(&mut policy, &shop, 5).expect("Shop advise");
    assert_valid_advice(&shop_res, "Shop");
    assert!(matches!(
        shop_res.recommendations[0].action_type,
        ACTION_BUY_SHOP | ACTION_BUY_AND_USE | ACTION_OPEN_PACK | ACTION_REROLL_SHOP | ACTION_NEXT_ROUND
    ));
    println!("Shop top-1: {:?}", shop_res.recommendations[0]);

    // 3. BlindSelect phase
    let blind = build_from_public_json(&json!({
        "phase": "BlindSelect",
        "blind_states": ["Select", "Upcoming", "Upcoming"],
        "deck_count": 52
    })).expect("BlindSelect bundle");
    let blind_res = advise(&mut policy, &blind, 5).expect("BlindSelect advise");
    assert_valid_advice(&blind_res, "BlindSelect");
    assert!(matches!(
        blind_res.recommendations[0].action_type,
        ACTION_SELECT_BLIND | ACTION_SKIP_BLIND
    ));
    println!("BlindSelect top-1: {:?}", blind_res.recommendations[0]);

    // 4. Pack phase
    let pack = build_from_public_json(&json!({
        "phase": "Pack",
        "blind_states": ["Defeated", "Upcoming", "Upcoming"],
        "deck_count": 52,
        "pack_key": "p_buffoon_normal_1",
        "pack_choices_left": 1,
        "in_shop": true,
        "pack_cards": [
            {"key": "j_joker"},
            {"key": "j_greedy_joker"}
        ]
    })).expect("Pack bundle");
    let pack_res = advise(&mut policy, &pack, 5).expect("Pack advise");
    assert_valid_advice(&pack_res, "Pack");
    assert!(matches!(
        pack_res.recommendations[0].action_type,
        ACTION_PICK_PACK | ACTION_SKIP_PACK
    ));
    println!("Pack top-1: {:?}", pack_res.recommendations[0]);
}
