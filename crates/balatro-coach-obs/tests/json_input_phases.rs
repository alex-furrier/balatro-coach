#![recursion_limit = "256"]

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

fn lua_v4_levels() -> serde_json::Value {
    json!({
        "High Card": {"chips": 5, "level": 1, "mult": 1, "played": 0, "played_this_round": 0, "visible": true},
        "Pair": {"chips": 10, "level": 2, "mult": 2, "played": 1, "played_this_round": 0, "visible": true},
        "Two Pair": {"chips": 20, "level": 1, "mult": 2, "played": 0, "played_this_round": 0, "visible": true},
        "Three of a Kind": {"chips": 30, "level": 1, "mult": 3, "played": 0, "played_this_round": 0, "visible": true},
        "Straight": {"chips": 30, "level": 1, "mult": 4, "played": 0, "played_this_round": 0, "visible": true},
        "Flush": {"chips": 35, "level": 1, "mult": 4, "played": 0, "played_this_round": 0, "visible": true},
        "Full House": {"chips": 40, "level": 1, "mult": 4, "played": 1, "played_this_round": 1, "visible": true},
        "Four of a Kind": {"chips": 60, "level": 1, "mult": 7, "played": 0, "played_this_round": 0, "visible": true},
        "Straight Flush": {"chips": 100, "level": 1, "mult": 8, "played": 0, "played_this_round": 0, "visible": true},
        "Five of a Kind": {"chips": 120, "level": 1, "mult": 12, "played": 0, "played_this_round": 0, "visible": false},
        "Flush House": {"chips": 140, "level": 1, "mult": 14, "played": 0, "played_this_round": 0, "visible": false},
        "Flush Five": {"chips": 160, "level": 1, "mult": 16, "played": 0, "played_this_round": 0, "visible": false}
    })
}

fn lua_v4_opening() -> serde_json::Value {
    json!({
        "boss": "bl_hook",
        "small_tag": "tag_charm",
        "big_tag": "tag_uncommon",
        "orbital_small": "Flush",
        "orbital_big": "Four of a Kind",
        "unlocked": ["j_joker", "j_abstract", "v_overstock_norm"],
        "discovered": ["e_foil", "e_negative"]
    })
}

#[test]
fn lua_v4_playing_phase_wire_format() {
    let payload = json!({
        "schema": "public-state/v4",
        "phase": "Playing",
        "ante": 1,
        "round": 1,
        "stake": 1,
        "chips": 0,
        "requirement": 300,
        "blind_dollars": 3,
        "blind": "bl_small",
        "blind_states": ["Current", "Upcoming", "Upcoming"],
        "blind_triggered": false,
        "blind_disabled": false,
        "hands_left": 4,
        "discards_left": 4,
        "hands_played": 0,
        "discards_used": 0,
        "money": 4,
        "bankrupt_at": 0,
        "interest_cap": 25,
        "interest_amount": 1,
        "reroll_cost": 5,
        "free_rerolls": 0,
        "joker_count": 1,
        "deck": "b_red",
        "deck_count": 44,
        "starting_deck_size": 52,
        "hand_limit": 8,
        "joker_limit": 5,
        "consumable_limit": 2,
        "hands_played_total": 0,
        "unused_discards": 0,
        "skips": 0,
        "temp_handsize": 0,
        "ecto_minus": 0,
        "prob_normal": 1,
        "last_hand_played": "Full House",
        "most_played": "High Card",
        "boss_rerolled": false,
        "idol_card": {"rank": "10", "suit": "Hearts"},
        "mail_rank": "Queen",
        "ancient_suit": "Spades",
        "castle_suit": "Diamonds",
        "tarot_used": 0,
        "planets_used": 0,
        "spectral_used": 0,
        "cards": [
            {"visible": true, "rank": "Ace", "suit": "Spades", "perma_bonus": 0, "plain": true, "debuffed": false, "played_this_ante": false, "forced_selection": false},
            {"visible": true, "rank": "King", "suit": "Spades", "perma_bonus": 0, "plain": true, "debuffed": false, "played_this_ante": false, "forced_selection": false},
            {"visible": true, "rank": "Queen", "suit": "Hearts", "perma_bonus": 0, "plain": true, "debuffed": false, "played_this_ante": false, "forced_selection": false},
            {"visible": true, "rank": "Jack", "suit": "Hearts", "perma_bonus": 0, "plain": true, "debuffed": false, "played_this_ante": false, "forced_selection": false},
            {"visible": true, "rank": "10", "suit": "Diamonds", "perma_bonus": 0, "plain": true, "debuffed": false, "played_this_ante": false, "forced_selection": false},
            {"visible": true, "rank": "9", "suit": "Clubs", "perma_bonus": 0, "plain": true, "debuffed": false, "played_this_ante": false, "forced_selection": false},
            {"visible": true, "rank": "5", "suit": "Clubs", "perma_bonus": 0, "plain": true, "debuffed": false, "played_this_ante": false, "forced_selection": false},
            {"visible": true, "rank": "2", "suit": "Diamonds", "perma_bonus": 0, "plain": true, "debuffed": false, "played_this_ante": false, "forced_selection": false}
        ],
        "discarded": [],
        "jokers": [{"key": "j_abstract", "eternal": false, "perishable": false, "rental": false, "perish_tally": 0, "debuffed": false, "sell_value": 2, "pinned": false, "extra": 3}],
        "consumables": [],
        "vouchers": [],
        "tags": [],
        "levels": lua_v4_levels(),
        "opening": lua_v4_opening()
    });

    let bundle = build_from_public_json(&payload).expect("lua v4 Playing should parse");
    assert_eq!(bundle.phase, CoachPhase::Playing);
    assert_eq!(bundle.env.game.hand.len(), 8);
    assert_eq!(bundle.env.game.boss, "bl_hook");
    assert_eq!(bundle.env.game.tag_small, "tag_charm");
    assert_eq!(bundle.env.game.tag_big, "tag_uncommon");
    assert_eq!(bundle.env.game.mail_rank_id, Some(12));
    assert!(bundle.env.game.idol_card.is_some());
    assert_all_tensors_finite(&bundle);
    assert!(bundle.masks.play_mask.iter().any(|&legal| legal));
}

#[test]
fn lua_v4_shop_phase_wire_format() {
    let payload = json!({
        "schema": "public-state/v4",
        "phase": "Shop",
        "ante": 1,
        "round": 1,
        "stake": 1,
        "blind_states": ["Defeated", "Upcoming", "Upcoming"],
        "hands_left": 4,
        "discards_left": 4,
        "money": 10,
        "bankrupt_at": 0,
        "interest_cap": 25,
        "interest_amount": 1,
        "reroll_cost": 5,
        "free_rerolls": 0,
        "joker_count": 0,
        "deck": "b_red",
        "deck_count": 52,
        "starting_deck_size": 52,
        "hand_limit": 8,
        "joker_limit": 5,
        "consumable_limit": 2,
        "idol_card": {"rank": "Ace", "suit": "Spades"},
        "mail_rank": "King",
        "ancient_suit": "Hearts",
        "castle_suit": "Clubs",
        "jokers": [],
        "consumables": [],
        "vouchers": [],
        "tags": [],
        "levels": lua_v4_levels(),
        "opening": lua_v4_opening(),
        "current_voucher": "v_overstock_norm",
        "shop_cards": [
            {"key": "j_joker", "cost": 2, "eternal": false, "perishable": false, "rental": false, "couponed": false},
            {"key": "c_base", "cost": 1, "rank": "Ace", "suit": "Hearts", "eternal": false, "perishable": false, "rental": false, "couponed": false}
        ],
        "shop_vouchers": [{"key": "v_overstock_norm", "cost": 10}],
        "shop_boosters": [{"key": "p_arcana_normal_1", "cost": 4, "couponed": false}]
    });

    let bundle = build_from_public_json(&payload).expect("lua v4 Shop should parse");
    assert_eq!(bundle.phase, CoachPhase::Shop);
    assert_eq!(bundle.env.game.mail_rank_id, Some(13));
    assert_eq!(bundle.env.game.tag_small, "tag_charm");
    assert_all_tensors_finite(&bundle);
    assert!(bundle.masks.shop_mask.iter().any(|&legal| legal));
}

#[test]
fn lua_v4_blind_select_phase_wire_format() {
    let payload = json!({
        "schema": "public-state/v4",
        "phase": "BlindSelect",
        "ante": 1,
        "round": 1,
        "stake": 1,
        "blind_states": ["Defeated", "Select", "Upcoming"],
        "hands_left": 4,
        "discards_left": 4,
        "money": 1,
        "bankrupt_at": 0,
        "interest_cap": 25,
        "interest_amount": 1,
        "reroll_cost": 6,
        "free_rerolls": 0,
        "joker_count": 1,
        "deck": "b_red",
        "deck_count": 52,
        "starting_deck_size": 52,
        "hand_limit": 8,
        "joker_limit": 5,
        "consumable_limit": 2,
        "hands_played_total": 1,
        "unused_discards": 2,
        "skips": 0,
        "temp_handsize": 0,
        "ecto_minus": 1,
        "prob_normal": 1,
        "last_hand_played": "Full House",
        "most_played": "High Card",
        "boss_rerolled": false,
        "idol_card": {"rank": "10", "suit": "Hearts"},
        "mail_rank": "Queen",
        "ancient_suit": "Spades",
        "castle_suit": "Diamonds",
        "jokers": [{"key": "j_abstract", "debuffed": false, "eternal": false, "extra": 3, "hands_played_at_create": 1, "mult": 0, "perish_tally": 0, "perishable": false, "pinned": false, "rental": false, "sell_value": 2, "t_chips": 0, "t_mult": 0, "x_mult": 1}],
        "consumables": [],
        "vouchers": [],
        "tags": [],
        "levels": lua_v4_levels(),
        "opening": lua_v4_opening()
    });

    let bundle = build_from_public_json(&payload).expect("lua v4 BlindSelect should parse");
    assert_eq!(bundle.phase, CoachPhase::BlindSelect);
    assert_eq!(bundle.env.game.boss, "bl_hook");
    assert_eq!(bundle.env.game.tag_big, "tag_uncommon");
    assert_eq!(bundle.env.game.mail_rank_id, Some(12));
    assert_all_tensors_finite(&bundle);
}

#[test]
fn lua_v4_pack_phase_wire_format() {
    let payload = json!({
        "schema": "public-state/v4",
        "phase": "Pack",
        "ante": 1,
        "round": 1,
        "stake": 1,
        "blind_states": ["Defeated", "Upcoming", "Upcoming"],
        "hands_left": 4,
        "discards_left": 4,
        "money": 6,
        "bankrupt_at": 0,
        "interest_cap": 25,
        "interest_amount": 1,
        "reroll_cost": 5,
        "free_rerolls": 0,
        "joker_count": 0,
        "deck": "b_red",
        "deck_count": 52,
        "starting_deck_size": 52,
        "hand_limit": 8,
        "joker_limit": 5,
        "consumable_limit": 2,
        "idol_card": {"rank": "Jack", "suit": "Clubs"},
        "mail_rank": "7",
        "jokers": [],
        "consumables": [],
        "vouchers": [],
        "tags": [],
        "levels": lua_v4_levels(),
        "opening": lua_v4_opening(),
        "pack_key": "p_standard_normal_1",
        "pack_choices_left": 1,
        "in_shop": true,
        "hand": [],
        "pack_cards": [
            {"key": "c_base", "rank": "King", "suit": "Spades", "eternal": false, "perishable": false, "rental": false},
            {"key": "m_bonus", "rank": "10", "suit": "Diamonds", "eternal": false, "perishable": false, "rental": false}
        ],
        "shop_cards": [{"key": "j_joker", "cost": 2}],
        "shop_vouchers": [{"key": "v_overstock_norm", "cost": 10}],
        "shop_boosters": []
    });

    let bundle = build_from_public_json(&payload).expect("lua v4 Pack should parse");
    assert_eq!(bundle.phase, CoachPhase::Pack);
    assert_eq!(bundle.env.game.mail_rank_id, Some(7));
    assert_all_tensors_finite(&bundle);
    assert!(bundle.masks.pack_mask.iter().any(|&legal| legal));
}

#[test]
fn orbital_tag_post_boss_shop_without_orbital_hand_does_not_abstain() {
    // Reproduces the live dogfood bug: in vanilla Balatro's post-boss Shop,
    // Ante N+1's blind_tags (including tag_orbital) are rolled before
    // G.GAME.orbital_choices[ante] is populated on BlindSelect UI creation.
    let payload = json!({
        "schema": "public-state/v4",
        "phase": "Shop",
        "ante": 2,
        "round": 3,
        "stake": 1,
        "blind_states": ["Upcoming", "Upcoming", "Upcoming"],
        "money": 12,
        "deck": "b_red",
        "deck_count": 52,
        "levels": lua_v4_levels(),
        "opening": {
            "boss": "bl_hook",
            "small_tag": "tag_uncommon",
            "big_tag": "tag_orbital",
            "unlocked": [],
            "discovered": []
        },
        "shop_cards": [{"key": "j_joker", "cost": 2}],
        "shop_vouchers": [{"key": "v_overstock_norm", "cost": 10}],
        "shop_boosters": [{"key": "p_arcana_normal_1", "cost": 4}]
    });

    let bundle = build_from_public_json(&payload)
        .expect("post-boss Shop with Orbital big_tag and missing orbital_big must not abstain");
    assert_eq!(bundle.phase, CoachPhase::Shop);
    assert_eq!(bundle.env.game.tag_big, "tag_orbital");
    assert_all_tensors_finite(&bundle);

    // Invalid orbital_big hand string must still fail closed.
    let mut bad = payload.clone();
    bad["opening"]["orbital_big"] = json!("Not A Poker Hand");
    assert!(build_from_public_json(&bad).is_err());
}

#[test]
fn wheel_flipped_hidden_discard_does_not_abstain_while_hidden_hand_fails_closed() {
    let payload = json!({
        "schema": "public-state/v4",
        "phase": "Playing",
        "ante": 2,
        "round": 4,
        "stake": 1,
        "blind": "bl_wheel",
        "boss": "bl_wheel",
        "blind_states": ["Defeated", "Defeated", "Current"],
        "requirement": 1600,
        "chips": 0,
        "hands_left": 4,
        "discards_left": 2,
        "deck": "b_red",
        "deck_count": 46,
        "deck_cards": (0..46).map(|i| json!({
            "visible": true,
            "rank": match (i % 13) + 2 { 14 => "Ace", 13 => "King", 12 => "Queen", 11 => "Jack", 10 => "10", 9 => "9", 8 => "8", 7 => "7", 6 => "6", 5 => "5", 4 => "4", 3 => "3", _ => "2" },
            "suit": match i / 13 { 0 => "Spades", 1 => "Hearts", 2 => "Clubs", _ => "Diamonds" }
        })).collect::<Vec<_>>(),
        "cards": [
            {"visible": true, "rank": "Ace", "suit": "Spades"},
            {"visible": true, "rank": "King", "suit": "Spades"},
            {"visible": true, "rank": "Queen", "suit": "Hearts"},
            {"visible": true, "rank": "Jack", "suit": "Hearts"},
            {"visible": true, "rank": "10", "suit": "Diamonds"}
        ],
        "discarded": [
            {"hidden": true, "visible": false}
        ],
        "levels": lua_v4_levels(),
        "opening": {
            "boss": "bl_wheel",
            "small_tag": "tag_orbital",
            "big_tag": "tag_orbital",
            "orbital_small": "Flush",
            "orbital_big": "Pair",
            "unlocked": [],
            "discovered": []
        }
    });

    let bundle = build_from_public_json(&payload)
        .expect("wheel-flipped hidden discard must not cause abstention");
    assert_eq!(bundle.phase, CoachPhase::Playing);
    assert_all_tensors_finite(&bundle);

    // Face-down card in active hand (e.g. The Wheel / House / Fish / Mark) is supported
    // natively via `card.face_down = true` when `deck_cards` is provided (zero identity leaked).
    let mut hidden_hand = payload.clone();
    hidden_hand["cards"][0] = json!({"visible": false});
    let hidden_bundle = build_from_public_json(&hidden_hand)
        .expect("face-down hand card with deck_cards should build leak-free observation");
    assert!(hidden_bundle.env.game.hand[0].face_down);
    assert_all_tensors_finite(&hidden_bundle);

    // Without deck_cards, hidden hand card still fails closed (cannot reconcile standard 52).
    let mut hidden_no_deck = hidden_hand.clone();
    hidden_no_deck.as_object_mut().unwrap().remove("deck_cards");
    assert!(build_from_public_json(&hidden_no_deck).is_err());
}
