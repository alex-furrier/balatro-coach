//! 4-phase masked action decoder and advisor over SP320M ONNX policy outputs.

use std::time::Instant;

use balatro_coach_obs::eval;
use balatro_coach_obs::json_input::{CoachObsBundle, CoachPhase};
use balatro_coach_obs::spec::HAND_WINDOW;
use balatro_coach_obs::subsets;
use balatro_coach_obs::tensors::{
    ACTION_BUY_AND_USE, ACTION_BUY_SHOP, ACTION_CASH_OUT, ACTION_DISCARD, ACTION_MOVE_JOKER,
    ACTION_NEXT_ROUND, ACTION_OPEN_PACK, ACTION_PICK_PACK, ACTION_PLAY, ACTION_REACH,
    ACTION_REROLL_BOSS, ACTION_REROLL_SHOP, ACTION_SELECT_BLIND, ACTION_SELL_CONSUMABLE,
    ACTION_SELL_JOKER, ACTION_SKIP_BLIND, ACTION_SKIP_PACK, ACTION_USE_CONSUMABLE,
};
use balatro_engine::card::{Card, Enhancement};
use balatro_engine::consumables::highlight_limits;

use crate::onnx_policy::{OnnxPolicy, MAX_TGT_STEPS, MOVE_WIDTH, PTR_WIDTH, TGT_HAND_CLASSES};

#[derive(Debug, Clone, serde::Serialize)]
pub struct Recommendation {
    pub action_type: usize,
    pub kind: String,
    pub prob: f32,
    pub positions: Vec<usize>,
    pub slot: Option<usize>,
    pub move_to: Option<usize>,
    pub targets: Vec<usize>,
    pub hand_name: Option<String>,
    pub expected_chips: Option<f64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AdviceResult {
    pub phase: String,
    pub value: f32,
    pub latency_ms: f64,
    pub recommendations: Vec<Recommendation>,
}

pub fn advise(policy: &mut OnnxPolicy, bundle: &CoachObsBundle, top_k: usize) -> Result<AdviceResult, String> {
    let t0 = Instant::now();
    let out = policy.infer(&bundle.tensors)?;
    let latency_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let type_mask = bundle.masks.effective_type_mask();
    if !type_mask.iter().any(|&v| v) {
        return Err("no legal actions in effective_type_mask".into());
    }
    let type_probs = masked_softmax(&out.type_logits, &type_mask);
    let perm = bundle.env.hand_perm();
    let table = subsets::table();
    let full_card_mask = bundle.masks.full_card_mask();
    let full_card_forced = bundle.masks.full_card_forced_mask();
    let full_joker_mask = bundle.masks.full_joker_mask();
    let full_joker_move_mask = bundle.masks.full_joker_move_mask();
    let full_cons_sell_mask = bundle.masks.full_consumable_sell_mask();
    let full_cons_use_mask = bundle.masks.full_consumable_use_mask();
    let full_shop_mask = bundle.masks.full_shop_mask();
    let mut recs = Vec::new();

    for (at, &legal) in type_mask.iter().enumerate() {
        let tp = type_probs[at];
        if !legal || tp <= 0.0 || !tp.is_finite() {
            continue;
        }
        match at {
            ACTION_PLAY | ACTION_DISCARD => {
                let is_play = at == ACTION_PLAY;
                let mask = if is_play { &bundle.masks.play_mask } else { &bundle.masks.discard_mask };
                let logits = if is_play { &out.play_logits } else { &out.discard_logits };
                for (sub_idx, sp) in masked_softmax(logits, mask).into_iter().enumerate() {
                    if !mask[sub_idx] || sp <= 0.0 {
                        continue;
                    }
                    let sub = &table[sub_idx];
                    let mut positions: Vec<usize> = sub.idx[..sub.len as usize].iter().map(|&s| perm.map(s as usize)).collect();
                    positions.sort_unstable();
                    let (hand_name, expected_chips) = if is_play {
                        eval::score_play(&bundle.env, &positions)
                            .ok()
                            .map_or((None, None), |pv| (Some(pv.hand_name.to_string()), Some(pv.score)))
                    } else {
                        (None, None)
                    };
                    recs.push(Recommendation {
                        action_type: at, kind: action_kind(at).into(), prob: tp * sp,
                        positions, slot: None, move_to: None, targets: Vec::new(), hand_name, expected_chips,
                    });
                }
            }
            ACTION_SELL_JOKER | ACTION_SELL_CONSUMABLE | ACTION_USE_CONSUMABLE
            | ACTION_BUY_SHOP | ACTION_BUY_AND_USE | ACTION_OPEN_PACK | ACTION_PICK_PACK
            | ACTION_MOVE_JOKER => {
                let (head, mask): (usize, &[bool]) = match at {
                    ACTION_SELL_JOKER => (0, &full_joker_mask),
                    ACTION_SELL_CONSUMABLE => (1, &full_cons_sell_mask),
                    ACTION_USE_CONSUMABLE => (2, &full_cons_use_mask),
                    ACTION_BUY_SHOP => (3, &full_shop_mask),
                    ACTION_BUY_AND_USE => (4, &bundle.masks.shop_buy_and_use_mask),
                    ACTION_OPEN_PACK => (5, &bundle.masks.pack_open_mask),
                    ACTION_PICK_PACK => (6, &bundle.masks.pack_mask),
                    ACTION_MOVE_JOKER => (7, &full_joker_move_mask),
                    _ => unreachable!(),
                };
                let row = &out.ptr_logits[head * PTR_WIDTH..head * PTR_WIDTH + mask.len()];
                for (slot, sp) in masked_softmax(row, mask).into_iter().enumerate() {
                    if !mask[slot] || sp <= 0.0 {
                        continue;
                    }
                    let (move_to, extra) = if at == ACTION_MOVE_JOKER {
                        best_move_to(&out.move_to_logits, slot, &full_joker_move_mask)
                            .map_or((None, 1.0), |(to, mp)| (Some(to), mp))
                    } else {
                        (None, 1.0)
                    };
                    let targets = match at {
                        ACTION_USE_CONSUMABLE => {
                            let is_death = bundle
                                .env
                                .game
                                .consumables
                                .get(slot)
                                .is_some_and(|c| c.key == "c_death");
                            decode_targets(
                                &out.tgt_cons_logits,
                                slot,
                                bundle.masks.full_use_target_bounds(slot),
                                &full_card_mask,
                                |h| perm.map(h),
                                is_death,
                            )
                        }
                        ACTION_PICK_PACK => {
                            let is_death = bundle
                                .env
                                .game
                                .pack
                                .as_ref()
                                .and_then(|p| p.cards.get(slot))
                                .is_some_and(|it| it.card.center_key == "c_death");
                            decode_targets(
                                &out.tgt_pack_logits,
                                slot,
                                pack_target_bounds(bundle, slot),
                                &full_card_mask,
                                |h| perm.map(h),
                                is_death,
                            )
                        }
                        _ => Vec::new(),
                    };
                    recs.push(Recommendation {
                        action_type: at, kind: action_kind(at).into(), prob: tp * sp * extra,
                        positions: Vec::new(), slot: Some(slot), move_to, targets, hand_name: None, expected_chips: None,
                    });
                }
            }
            ACTION_REACH => {
                if let Some((from_real, to_real)) =
                    best_reach_pair(bundle, &full_card_mask, &full_card_forced)
                {
                    recs.push(Recommendation {
                        action_type: at,
                        kind: action_kind(at).into(),
                        prob: tp,
                        positions: Vec::new(),
                        slot: Some(from_real),
                        move_to: Some(to_real),
                        targets: Vec::new(),
                        hand_name: None,
                        expected_chips: None,
                    });
                }
            }
            ACTION_SELECT_BLIND | ACTION_SKIP_BLIND | ACTION_REROLL_BOSS | ACTION_REROLL_SHOP
            | ACTION_SKIP_PACK | ACTION_CASH_OUT | ACTION_NEXT_ROUND => {
                recs.push(Recommendation {
                    action_type: at, kind: action_kind(at).into(), prob: tp,
                    positions: Vec::new(), slot: None, move_to: None, targets: Vec::new(), hand_name: None, expected_chips: None,
                });
            }
            _ => {}
        }
    }

    recs.sort_by(|a, b| b.prob.total_cmp(&a.prob));
    recs.truncate(top_k);
    Ok(AdviceResult { phase: phase_name(bundle.phase).into(), value: out.value, latency_ms, recommendations: recs })
}

fn masked_softmax(logits: &[f32], mask: &[bool]) -> Vec<f32> {
    let n = logits.len().min(mask.len());
    let max_v = (0..n).filter(|&i| mask[i] && logits[i].is_finite()).map(|i| logits[i]).fold(f32::NEG_INFINITY, f32::max);
    if !max_v.is_finite() {
        return vec![0.0; n];
    }
    let mut probs = vec![0.0; n];
    let mut sum = 0.0f64;
    for i in 0..n {
        if mask[i] && logits[i].is_finite() {
            let e = ((logits[i] - max_v) as f64).exp();
            probs[i] = e as f32;
            sum += e;
        }
    }
    if sum > 0.0 {
        for p in &mut probs { *p = (*p as f64 / sum) as f32; }
    }
    probs
}

fn best_move_to(move_logits: &[f32], from: usize, joker_mask: &[bool]) -> Option<(usize, f32)> {
    let legal: Vec<bool> = joker_mask.iter().enumerate().map(|(i, &m)| m && i != from).collect();
    let row = &move_logits[from * MOVE_WIDTH..from * MOVE_WIDTH + joker_mask.len()];
    masked_softmax(row, &legal).into_iter().enumerate()
        .filter(|&(i, p)| legal[i] && p > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn pack_target_bounds(bundle: &CoachObsBundle, slot: usize) -> [i32; 2] {
    bundle.env.game.pack.as_ref().and_then(|p| p.cards.get(slot))
        .and_then(|item| highlight_limits(&item.card.center_key))
        .map_or([0, 0], |(max_t, min_t)| [min_t as i32, max_t as i32])
}

fn decode_targets(
    tgt_logits: &[f32],
    slot: usize,
    bounds: [i32; 2],
    card_mask: &[bool],
    map_pos: impl Fn(usize) -> usize,
    preserve_order: bool,
) -> Vec<usize> {
    let (min_t, max_t) = (bounds[0].max(0) as usize, bounds[1].max(0).min(MAX_TGT_STEPS as i32) as usize);
    let mut picked = Vec::with_capacity(max_t);
    for step in 0..max_t {
        let row = &tgt_logits[(slot * MAX_TGT_STEPS + step) * TGT_HAND_CLASSES..(slot * MAX_TGT_STEPS + step + 1) * TGT_HAND_CLASSES];
        let best = card_mask.iter().enumerate()
            .filter(|&(h, &ok)| ok && !picked.contains(&h) && row[h].is_finite())
            .max_by(|a, b| row[a.0].total_cmp(&row[b.0]))
            .map(|(h, _)| (h, row[h]));
        let stop = row[TGT_HAND_CLASSES - 1];
        if step >= min_t && stop.is_finite() && best.is_none_or(|(_, v)| stop >= v) { break; }
        match best { Some((h, _)) => picked.push(h), None => break }
    }
    let mut real: Vec<usize> = picked.into_iter().map(map_pos).collect();
    if !preserve_order {
        real.sort_unstable();
    }
    real
}

fn reach_card_priority(c: &Card) -> i32 {
    if c.face_down {
        return 0;
    }
    let mut score = c.id;
    if c.enhancement != Enhancement::None {
        score += 15;
    }
    if c.edition.is_some() {
        score += 20;
    }
    if c.seal.is_some() {
        score += 12;
    }
    if c.debuff {
        score -= 25;
    }
    score
}

fn best_reach_pair(
    bundle: &CoachObsBundle,
    full_card_mask: &[bool],
    full_card_forced: &[bool],
) -> Option<(usize, usize)> {
    let hand = &bundle.env.game.hand;
    let hand_len = hand.len().min(full_card_mask.len());
    if hand_len <= HAND_WINDOW {
        return None;
    }
    let perm = bundle.env.hand_perm();
    let from_win = (HAND_WINDOW..hand_len)
        .filter(|&p| full_card_mask[p])
        .max_by_key(|&p| {
            let real = perm.map(p);
            let forced_bonus = if full_card_forced[p] { 10_000 } else { 0 };
            forced_bonus + hand.get(real).map_or(0, reach_card_priority)
        })?;
    let to_win = (0..HAND_WINDOW)
        .filter(|&s| full_card_mask[s] && !full_card_forced[s])
        .min_by_key(|&s| {
            let real = perm.map(s);
            hand.get(real).map_or(0, reach_card_priority)
        })?;
    let from_real = perm.map(from_win);
    let to_real = perm.map(to_win);
    if from_real == to_real {
        return None;
    }
    Some((from_real, to_real))
}

fn phase_name(phase: CoachPhase) -> &'static str {
    match phase { CoachPhase::Playing => "Playing", CoachPhase::Shop => "Shop", CoachPhase::BlindSelect => "BlindSelect", CoachPhase::Pack => "Pack" }
}

fn action_kind(at: usize) -> &'static str {
    match at {
        ACTION_SELECT_BLIND => "select_blind", ACTION_SKIP_BLIND => "skip_blind", ACTION_REROLL_BOSS => "reroll_boss",
        ACTION_PLAY => "play", ACTION_DISCARD => "discard", ACTION_SELL_JOKER => "sell_joker",
        ACTION_SELL_CONSUMABLE => "sell_consumable", ACTION_USE_CONSUMABLE => "use_consumable",
        ACTION_BUY_SHOP => "buy_shop", ACTION_BUY_AND_USE => "buy_and_use", ACTION_OPEN_PACK => "open_pack",
        ACTION_REROLL_SHOP => "reroll_shop", ACTION_PICK_PACK => "pick_pack", ACTION_SKIP_PACK => "skip_pack",
        ACTION_CASH_OUT => "cash_out", ACTION_NEXT_ROUND => "next_round", ACTION_MOVE_JOKER => "move_joker",
        ACTION_REACH => "reach",
        _ => "unknown",
    }
}

#[cfg(test)]
mod phase1_tests {
    use super::*;
    use balatro_coach_obs::json_input::build_from_public_json;
    use serde_json::json;

    #[test]
    fn pack_target_bounds_unpacks_max_min_as_min_max() {
        // highlight_limits("c_empress") == Some((2, 1)) -> [min=1, max=2]
        // highlight_limits("c_sun") == Some((3, 1)) -> [min=1, max=3]
        assert_eq!(highlight_limits("c_empress"), Some((2, 1)));
        assert_eq!(highlight_limits("c_sun"), Some((3, 1)));
        let (max_e, min_e) = highlight_limits("c_empress").unwrap();
        assert_eq!([min_e as i32, max_e as i32], [1, 2]);
        let (max_s, min_s) = highlight_limits("c_sun").unwrap();
        assert_eq!([min_s as i32, max_s as i32], [1, 3]);
    }

    #[test]
    fn decode_targets_preserves_death_order_and_sorts_others() {
        let mut logits = vec![-10.0f32; TGT_HAND_CLASSES * MAX_TGT_STEPS];
        // Step 0 picks hand slot 5 (dest); step 1 picks hand slot 1 (source).
        logits[5] = 10.0;
        logits[TGT_HAND_CLASSES + 1] = 10.0;
        let mut card_mask = [false; 32];
        card_mask[1] = true;
        card_mask[5] = true;

        let death = decode_targets(&logits, 0, [2, 2], &card_mask, |h| h, true);
        assert_eq!(death, vec![5, 1], "c_death must preserve [dest, source] order");

        let empress = decode_targets(&logits, 0, [1, 2], &card_mask, |h| h, false);
        assert_eq!(empress, vec![1, 5], "non-Death tarots sort targets ascending");
    }

    #[test]
    fn obs_v5_config_and_cerulean_bell_forced_card_beyond_window() {
        // 12-card hand with forced_selection on card index 11 (outside 0..10 window).
        let mut cards = Vec::new();
        let ranks = ["2", "3", "4", "5", "6", "7", "8", "9", "10", "Jack", "Queen", "King"];
        for (i, r) in ranks.iter().enumerate() {
            cards.push(json!({
                "visible": true,
                "rank": r,
                "suit": "Spades",
                "forced_selection": i == 11,
            }));
        }
        let payload = json!({
            "schema": "public-state/v4",
            "phase": "Playing",
            "ante": 8,
            "round": 24,
            "stake": 1,
            "deck": "b_red",
            "blind": "bl_final_bell",
            "blind_states": ["Defeated", "Defeated", "Current"],
            "chips": 0.0,
            "requirement": 50000.0,
            "hands_left": 4,
            "discards_left": 3,
            "hands_played": 0,
            "discards_used": 0,
            "money": 10.0,
            "hand_limit": 12,
            "cards": cards,
            "discarded": [],
            "deck_cards": [],
            "deck_count": 0,
            "opening": { "boss": "bl_final_bell", "small_tag": "tag_uncommon", "big_tag": "tag_rare" }
        });
        let bundle = build_from_public_json(&payload).expect("build obs for 12-card Cerulean Bell");
        assert!(bundle.env.config.auto_card_order, "obs-v5 must enable auto_card_order");
        assert!(bundle.env.config.ordered_targets, "obs-v5 must enable ordered_targets");
        assert!(bundle.env.config.mask_unmodeled_skips, "obs-v5 must enable mask_unmodeled_skips");
        assert_eq!(bundle.env.config.move_budget, 3, "obs-v5 must set move_budget = 3");
        // obs_masks() places the forced card into the 0..10 window so play_mask stays legal!
        assert!(
            bundle.masks.effective_type_mask()[ACTION_PLAY],
            "Cerulean Bell forced card at index 11 must remain playable via obs_masks()"
        );
        assert!(
            bundle.masks.effective_type_mask()[ACTION_REACH],
            "12-card hand must enable ACTION_REACH"
        );
        let reach = best_reach_pair(
            &bundle,
            &bundle.masks.full_card_mask(),
            &bundle.masks.full_card_forced_mask(),
        );
        assert!(reach.is_some(), "best_reach_pair must find a legal swap for >10-card hand");
    }
}
