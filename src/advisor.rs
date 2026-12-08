//! 4-phase masked action decoder and advisor over SP320M ONNX policy outputs.

use std::time::Instant;

use balatro_coach_obs::eval;
use balatro_coach_obs::json_input::{CoachObsBundle, CoachPhase};
use balatro_coach_obs::subsets;
use balatro_coach_obs::tensors::{
    ACTION_BUY_AND_USE, ACTION_BUY_SHOP, ACTION_CASH_OUT, ACTION_DISCARD, ACTION_MOVE_JOKER,
    ACTION_NEXT_ROUND, ACTION_OPEN_PACK, ACTION_PICK_PACK, ACTION_PLAY, ACTION_REROLL_BOSS,
    ACTION_REROLL_SHOP, ACTION_SELECT_BLIND, ACTION_SELL_CONSUMABLE, ACTION_SELL_JOKER,
    ACTION_SKIP_BLIND, ACTION_SKIP_PACK, ACTION_USE_CONSUMABLE,
};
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
                    ACTION_SELL_JOKER => (0, &bundle.masks.joker_mask),
                    ACTION_SELL_CONSUMABLE => (1, &bundle.masks.consumable_sell_mask),
                    ACTION_USE_CONSUMABLE => (2, &bundle.masks.consumable_use_mask),
                    ACTION_BUY_SHOP => (3, &bundle.masks.shop_mask),
                    ACTION_BUY_AND_USE => (4, &bundle.masks.shop_buy_and_use_mask),
                    ACTION_OPEN_PACK => (5, &bundle.masks.pack_open_mask),
                    ACTION_PICK_PACK => (6, &bundle.masks.pack_mask),
                    ACTION_MOVE_JOKER => (7, &bundle.masks.joker_move_mask),
                    _ => unreachable!(),
                };
                let row = &out.ptr_logits[head * PTR_WIDTH..head * PTR_WIDTH + mask.len()];
                for (slot, sp) in masked_softmax(row, mask).into_iter().enumerate() {
                    if !mask[slot] || sp <= 0.0 {
                        continue;
                    }
                    let (move_to, extra) = if at == ACTION_MOVE_JOKER {
                        best_move_to(&out.move_to_logits, slot, &bundle.masks.joker_move_mask)
                            .map_or((None, 1.0), |(to, mp)| (Some(to), mp))
                    } else {
                        (None, 1.0)
                    };
                    let targets = match at {
                        ACTION_USE_CONSUMABLE => decode_targets(&out.tgt_cons_logits, slot, bundle.masks.use_target_bounds[slot], &bundle.masks.card_mask, |h| perm.map(h)),
                        ACTION_PICK_PACK => decode_targets(&out.tgt_pack_logits, slot, pack_target_bounds(bundle, slot), &bundle.masks.card_mask, |h| perm.map(h)),
                        _ => Vec::new(),
                    };
                    recs.push(Recommendation {
                        action_type: at, kind: action_kind(at).into(), prob: tp * sp * extra,
                        positions: Vec::new(), slot: Some(slot), move_to, targets, hand_name: None, expected_chips: None,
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
        .map_or([0, 0], |(lo, hi)| [lo as i32, hi as i32])
}

fn decode_targets(tgt_logits: &[f32], slot: usize, bounds: [i32; 2], card_mask: &[bool], map_pos: impl Fn(usize) -> usize) -> Vec<usize> {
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
    real.sort_unstable();
    real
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
        _ => "unknown",
    }
}
