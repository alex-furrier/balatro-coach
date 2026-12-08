use balatro_coach_obs::eval;
use balatro_coach_obs::json_input::{build_from_public_json, CoachObsBundle, CoachPhase};
use serde_json::json;

fn assert_all_tensors_finite(bundle: &CoachObsBundle) {
    assert_eq!(
        bundle.tensors.named_tensors().len(),
        25,
        "expected 25 named obs-v5 ONNX tensors"
    );
    bundle
        .tensors
        .validate_finite()
        .expect("all 25 ONNX tensors must be finite");
    assert!(
        bundle.masks.effective_type_mask().iter().any(|&legal| legal),
        "effective_type_mask must have at least one legal action"
    );
}

#[test]
fn playing_phase_obs() {
    let payload = json!({
        "phase": "Playing",
        "blind": "bl_small",
        "requirement": 300.0,
        "hands_left": 4,
        "discards_left": 3,
        "deck_count": 47,
        "hand": [
            {"rank": "Ace", "suit": "Spades"},
            {"rank": "K", "suit": "Spades"},
            {"id": 12, "suit": "Hearts"},
            {"rank": "10", "suit": "Diamonds"},
            {"id": 2, "suit": "Clubs"}
        ],
        "jokers": [{"key": "j_joker"}]
    });

    let bundle = build_from_public_json(&payload).expect("playing phase should build");
    assert_eq!(bundle.phase, CoachPhase::Playing);
    assert_all_tensors_finite(&bundle);
    assert!(bundle.masks.play_mask.iter().any(|&legal| legal));
    let plays = eval::preview_plays(&bundle.env, &bundle.masks);
    assert!(!plays.is_empty(), "preview_plays should return non-empty plays");
}

#[test]
fn shop_phase_obs() {
    let payload = json!({
        "phase": "Shop",
        "blind_states": ["Defeated", "Upcoming", "Upcoming"],
        "money": 10.0,
        "deck_count": 52,
        "shop_cards": [{"key": "j_joker", "cost": 2}],
        "shop_vouchers": [{"key": "v_overstock_norm", "cost": 10}],
        "shop_boosters": [{"key": "p_arcana_normal_1", "cost": 4}]
    });

    let bundle = build_from_public_json(&payload).expect("shop phase should build");
    assert_eq!(bundle.phase, CoachPhase::Shop);
    assert_all_tensors_finite(&bundle);
    assert!(bundle.masks.shop_mask.iter().any(|&legal| legal));
}

#[test]
fn blind_select_phase_obs() {
    let payload = json!({
        "phase": "BlindSelect",
        "blind_states": ["Select", "Upcoming", "Upcoming"],
        "deck_count": 52
    });

    let bundle = build_from_public_json(&payload).expect("blind_select phase should build");
    assert_eq!(bundle.phase, CoachPhase::BlindSelect);
    assert_all_tensors_finite(&bundle);
}

#[test]
fn pack_phase_obs() {
    let payload = json!({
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
    });

    let bundle = build_from_public_json(&payload).expect("pack phase should build");
    assert_eq!(bundle.phase, CoachPhase::Pack);
    assert_all_tensors_finite(&bundle);
    assert!(bundle.masks.pack_mask.iter().any(|&legal| legal));
}
