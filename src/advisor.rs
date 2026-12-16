//! 4-phase masked action decoder and advisor over SP320M ONNX policy outputs.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use balatro_coach_obs::eval;
use balatro_coach_obs::json_input::{CoachObsBundle, CoachPhase};
use balatro_coach_obs::spec::HAND_WINDOW;
use balatro_coach_obs::subsets;
use balatro_coach_obs::tensors::{
    OnnxObsTensors, ACTION_BUY_AND_USE, ACTION_BUY_SHOP, ACTION_CASH_OUT, ACTION_DISCARD,
    ACTION_MOVE_JOKER, ACTION_NEXT_ROUND, ACTION_OPEN_PACK, ACTION_PICK_PACK, ACTION_PLAY,
    ACTION_REACH, ACTION_REROLL_BOSS, ACTION_REROLL_SHOP, ACTION_SELECT_BLIND,
    ACTION_SELL_CONSUMABLE, ACTION_SELL_JOKER, ACTION_SKIP_BLIND, ACTION_SKIP_PACK,
    ACTION_USE_CONSUMABLE,
};
use balatro_engine::card::{Card, Enhancement, Seal};
use balatro_engine::consumables::highlight_limits;
use balatro_engine::game::{Game, State};
use balatro_engine::item_gen::center_set;
use balatro_engine::preview::{PlayPreview, Subset};
use balatro_engine::tactics::{
    Choice as TacticsChoice, Scope as TacticsScope, Tactician, TacticianKind, TacticsConfig,
    MAX_SLOTS as TACTICS_MAX_SLOTS,
};
use serde_json::Value;

use crate::onnx_policy::{
    OnnxPolicy, PolicyOutputs, MAX_TGT_STEPS, MOVE_WIDTH, PTR_WIDTH, TGT_HAND_CLASSES,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdviseOptions {
    /// Enable Phase 2 deterministic solvers (joker order, card order, `shortcut_clear` lethal).
    pub use_solvers: bool,
    /// Enable all Phase 3 leak-free, latency-bounded inference-time search stages (3A + 3B + 3C).
    pub use_search: bool,
    /// Phase 3A: 2-hand visible-hand lethal search (`hands_left == 2`, zero deck peeking).
    pub use_search_two_hand: bool,
    /// Phase 3B: Final-hand crisis Tactician search (`hands_left == 1`, no 1-hand lethal).
    pub use_search_tactician: bool,
    /// Phase 3C: Shop 1-ply value-head reranking across top-K deterministic Shop actions.
    pub use_search_shop_rerank: bool,
}

impl AdviseOptions {
    pub fn search_two_hand_enabled(self) -> bool {
        self.use_search || self.use_search_two_hand
    }

    pub fn search_tactician_enabled(self) -> bool {
        self.use_search || self.use_search_tactician
    }

    pub fn search_shop_rerank_enabled(self) -> bool {
        self.use_search || self.use_search_shop_rerank
    }
}

impl Default for AdviseOptions {
    fn default() -> Self {
        Self {
            use_solvers: true,
            use_search: false,
            use_search_two_hand: false,
            use_search_tactician: false,
            use_search_shop_rerank: false,
        }
    }
}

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

/// Tracks consecutive `Move Joker` actions across stateless `public-state/v4`
/// snapshots so `EnvCore.joker_moves` (`move_budget = 3`) natively masks joker
/// move loops in the policy.
#[derive(Debug, Default, Clone)]
pub struct JokerMoveTracker {
    last_non_joker_sig: Option<u64>,
    last_joker_order_sig: Option<u64>,
    joker_moves: u32,
}

impl JokerMoveTracker {
    pub fn reset(&mut self) {
        self.last_non_joker_sig = None;
        self.last_joker_order_sig = None;
        self.joker_moves = 0;
    }

    pub fn current(&self) -> u32 {
        self.joker_moves
    }

    /// Observe a `public-state/v4` payload and return the updated consecutive
    /// `joker_moves` count to pass into `build_from_public_json_with_joker_moves`.
    pub fn observe(&mut self, payload: &Value) -> u32 {
        let non_joker_sig = hash_non_joker_state(payload);
        let joker_order_sig = hash_joker_order(payload);
        match (self.last_non_joker_sig, self.last_joker_order_sig) {
            (Some(prev_nj), Some(prev_jo)) if prev_nj == non_joker_sig => {
                if prev_jo != joker_order_sig {
                    self.joker_moves = self.joker_moves.saturating_add(1);
                }
            }
            _ => {
                self.joker_moves = 0;
            }
        }
        self.last_non_joker_sig = Some(non_joker_sig);
        self.last_joker_order_sig = Some(joker_order_sig);
        self.joker_moves
    }
}

fn hash_non_joker_state(payload: &Value) -> u64 {
    let mut h = DefaultHasher::new();
    const KEYS: &[&str] = &[
        "phase",
        "ante",
        "round",
        "blind",
        "blind_states",
        "chips",
        "requirement",
        "hands_left",
        "discards_left",
        "hands_played",
        "discards_used",
        "money",
        "reroll_cost",
        "free_rerolls",
        "cards",
        "hand",
        "consumables",
        "shop_cards",
        "shop_vouchers",
        "shop_boosters",
        "pack_key",
        "pack_choices_left",
        "pack_cards",
        "vouchers",
        "tags",
    ];
    for &k in KEYS {
        k.hash(&mut h);
        if let Some(v) = payload.get(k) {
            v.to_string().hash(&mut h);
        }
    }
    // Include the order-independent multiset of jokers so buying/selling a joker resets the counter.
    if let Some(jokers) = payload.get("jokers").and_then(Value::as_array) {
        jokers.len().hash(&mut h);
        let mut items: Vec<String> = jokers.iter().map(Value::to_string).collect();
        items.sort();
        items.hash(&mut h);
    }
    h.finish()
}

fn hash_joker_order(payload: &Value) -> u64 {
    let mut h = DefaultHasher::new();
    if let Some(jokers) = payload.get("jokers").and_then(Value::as_array) {
        jokers.len().hash(&mut h);
        for j in jokers {
            j.to_string().hash(&mut h);
        }
    }
    h.finish()
}

const JOKER_ORDER_LIMIT: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq)]
enum JokerOrderAdvice {
    /// Solver did not apply (fewer than 2 jokers or solver returned None).
    Unchecked,
    /// Current joker order is already optimal (no EV-positive move).
    Optimal,
    /// Moving joker `from` -> `to` strictly improves EV toward optimal order.
    Improve { from: usize, to: usize, gain_ratio: f64 },
}

fn solve_joker_order(
    game: &Game,
    phase: CoachPhase,
    joker_move_mask: &[bool],
) -> JokerOrderAdvice {
    if game.jokers.len() < 2 {
        return JokerOrderAdvice::Unchecked;
    }
    let choice = if phase == CoachPhase::Playing && game.joker_order_hand_dependent() {
        game.best_joker_order_for_hand_with(JOKER_ORDER_LIMIT)
            .or_else(|| game.best_joker_order_macro_with(JOKER_ORDER_LIMIT))
    } else {
        game.best_joker_order_macro_with(JOKER_ORDER_LIMIT)
            .or_else(|| {
                if phase == CoachPhase::Playing {
                    game.best_joker_order_for_hand_with(JOKER_ORDER_LIMIT)
                } else {
                    None
                }
            })
    };
    let Some(choice) = choice else {
        return JokerOrderAdvice::Unchecked;
    };
    if !choice.changed || choice.value <= choice.baseline + 1e-6 {
        return JokerOrderAdvice::Optimal;
    }
    // Find the first slot `to` whose desired joker `from = choice.order[to]` is not yet in place.
    // Because 0..to are already fixed, `from > to`, so `move_joker(from, to)` monotonically
    // fixes slot `to` without disturbing `0..to`.
    for (to, &from) in choice.order.iter().enumerate() {
        if from != to
            && from < joker_move_mask.len()
            && to < joker_move_mask.len()
            && joker_move_mask[from]
            && joker_move_mask[to]
        {
            let denom = choice.baseline.abs().max(1.0);
            let gain_ratio = (choice.value - choice.baseline) / denom;
            return JokerOrderAdvice::Improve { from, to, gain_ratio };
        }
    }
    JokerOrderAdvice::Optimal
}

/// Deterministic `shortcut_clear` lethal override with "dump filler" tie-breaking
/// (matching `balatro_engine::tactics`).
fn find_deterministic_lethal_play(
    game: &Game,
    play_previews: &[(Vec<usize>, PlayPreview, f32)],
) -> Option<(Vec<usize>, PlayPreview)> {
    // No hidden leak: only shortcut when every card in hand is face-up.
    if game.hand.iter().any(|c| c.face_down) {
        return None;
    }

    let mut best: Option<((i64, i32, i32, i32, i64, f32), Vec<usize>, PlayPreview)> = None;

    for (pos, pv, policy_prob) in play_previews {
        if !pv.valid
            || pv.debuffed_hand
            || !pv.clears_blind
            || pv.luck_dependent
            || pv.pre_scoring_random
            || pv.played_face_down
            || pv.held_hidden_matters
        {
            continue;
        }

        // Net immediate dollars from this play minus Tooth/Ox penalties.
        let mut net_dollars = pv.dollars - pv.tooth_cost;
        if pv.ox_zeroes_dollars {
            net_dollars -= game.dollars.max(0.0);
        }

        // Preserve end-of-round held-in-hand value (Gold Card = +$3, Blue Seal = Planet card).
        let mut played_bits: u32 = 0;
        for &slot in pos {
            if slot < 32 {
                played_bits |= 1u32 << slot;
            }
        }
        for (idx, c) in game.hand.iter().enumerate() {
            if idx < 32 && (played_bits & (1u32 << idx)) == 0 && !c.debuff {
                if c.enhancement == Enhancement::Gold {
                    net_dollars += 3.0;
                }
                if c.seal == Some(Seal::Blue) {
                    net_dollars += 3.0;
                }
            }
        }

        // Avoid shattering scoring Glass cards when a non-Glass lethal exists.
        let mut glass_scoring = 0i32;
        let mut safe_filler_count = 0i32;
        let mut filler_rank_sum = 0i32;
        for &slot in pos {
            let Some(c) = game.hand.get(slot) else { continue };
            let is_scoring = slot < 32 && (pv.scoring_mask & (1u32 << slot)) != 0;
            if is_scoring {
                if c.enhancement == Enhancement::Glass && !c.debuff {
                    glass_scoring += 1;
                }
            } else {
                // Safe non-scoring filler card to dump for free deck cycling.
                let valuable_held =
                    c.enhancement == Enhancement::Gold || c.seal == Some(Seal::Blue);
                if !valuable_held {
                    safe_filler_count += 1;
                    filler_rank_sum += c.id;
                }
            }
        }

        let key = (
            (net_dollars * 100.0).round() as i64,
            -glass_scoring,
            safe_filler_count,
            -filler_rank_sum,
            pv.score.round() as i64,
            *policy_prob,
        );
        if best.as_ref().is_none_or(|(bk, _, _)| key > *bk) {
            best = Some((key, pos.clone(), *pv));
        }
    }

    best.map(|(_, pos, pv)| {
        // Seat optimal played-card order via `best_card_order`.
        if let Some(bco) = game.best_card_order(&pos) {
            if bco.changed {
                return (bco.order.played, bco.preview);
            }
            return (pos, bco.preview);
        }
        (pos, pv)
    })
}

pub fn advise(policy: &mut OnnxPolicy, bundle: &CoachObsBundle, top_k: usize) -> Result<AdviceResult, String> {
    advise_with_options(policy, bundle, top_k, AdviseOptions::default())
}

pub fn advise_with_options(
    policy: &mut OnnxPolicy,
    bundle: &CoachObsBundle,
    top_k: usize,
    opts: AdviseOptions,
) -> Result<AdviceResult, String> {
    let t0 = Instant::now();
    let out = policy.infer(&bundle.tensors)?;
    let mut res = if opts.search_shop_rerank_enabled() {
        let mut eval_fn = |t: &OnnxObsTensors| policy.infer(t).map(|o| o.value);
        decode_policy_outputs_with_value_eval(&out, bundle, top_k, 0.0, opts, Some(&mut eval_fn))?
    } else {
        decode_policy_outputs_with_value_eval(&out, bundle, top_k, 0.0, opts, None)?
    };
    res.latency_ms = t0.elapsed().as_secs_f64() * 1000.0;
    Ok(res)
}

#[allow(dead_code)]
fn decode_policy_outputs(
    out: &PolicyOutputs,
    bundle: &CoachObsBundle,
    top_k: usize,
    latency_ms: f64,
    opts: AdviseOptions,
) -> Result<AdviceResult, String> {
    decode_policy_outputs_with_value_eval(out, bundle, top_k, latency_ms, opts, None)
}

const SHOP_EXTRA_VOUCHER_ROW0: usize = 4;
const SHOP_VOUCHER_ROW: usize = 6;
const N_SHOP: usize = 7;

fn arrange_play_positions_in_game(g: &mut Game, ordered_positions: &[usize]) {
    if ordered_positions.len() <= 1 {
        return;
    }
    let is_sorted = ordered_positions.windows(2).all(|w| w[0] < w[1]);
    if is_sorted {
        return;
    }
    let mut slots = ordered_positions.to_vec();
    slots.sort_unstable();
    let cloned: Vec<Card> = ordered_positions.iter().map(|&idx| g.hand[idx]).collect();
    for (slot, card) in slots.into_iter().zip(cloned.into_iter()) {
        g.hand[slot] = card;
    }
}

/// Strictly leak-free 2-hand visible-hand lethal search for `hands_left == 2`.
///
/// Clears `sim.deck.cards` before simulating the first play so ZERO hidden deck
/// cards can ever be drawn; only cards currently face-up in `game.hand` are used.
fn find_two_hand_visible_lethal(
    game: &Game,
    play_previews: &[(Vec<usize>, PlayPreview, f32)],
) -> Option<(Vec<usize>, PlayPreview)> {
    if game.hands_left != 2
        || game.hand.len() < 2
        || game.hand.iter().any(|c| c.face_down)
        || game.blind.as_ref().is_some_and(|b| b.key == "bl_hook")
    {
        return None;
    }

    // Collect deterministic non-clearing candidates: top-16 by score + top-4 by policy prob.
    let mut det: Vec<(usize, f64, f32)> = play_previews
        .iter()
        .enumerate()
        .filter(|(_, (_, pv, _))| {
            pv.valid
                && !pv.debuffed_hand
                && !pv.clears_blind
                && !pv.luck_dependent
                && !pv.pre_scoring_random
                && !pv.played_face_down
                && !pv.held_hidden_matters
                && pv.score > 0.0
        })
        .map(|(i, (_, pv, prob))| (i, pv.score, *prob))
        .collect();
    if det.is_empty() {
        return None;
    }

    det.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| b.2.total_cmp(&a.2)));
    let mut cand_indices: Vec<usize> = det.iter().take(16).map(|&(i, _, _)| i).collect();
    det.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| b.1.total_cmp(&a.1)));
    for &(i, _, _) in det.iter().take(4) {
        if !cand_indices.contains(&i) {
            cand_indices.push(i);
        }
    }

    let mut best: Option<((i64, i32, i64, f32), Vec<usize>, PlayPreview)> = None;
    let mut pv2_buf: Vec<PlayPreview> = Vec::new();

    for idx in cand_indices {
        let (ref pos1, pv1, prob1) = play_previews[idx];
        let (ordered_pos1, pv1_eff) = if pos1.len() > 1 {
            if let Some(bco) = game.best_card_order(pos1) {
                if bco.changed {
                    (bco.order.played, bco.preview)
                } else {
                    (pos1.clone(), bco.preview)
                }
            } else {
                (pos1.clone(), pv1)
            }
        } else {
            (pos1.clone(), pv1)
        };

        let mut sim = game.clone();
        // CRITICAL: remove all draw-pile cards so play() cannot leak or draw hidden cards.
        sim.deck.cards.clear();
        arrange_play_positions_in_game(&mut sim, &ordered_pos1);
        let mut sorted1 = ordered_pos1.clone();
        sorted1.sort_unstable();
        sim.play(sorted1);

        if sim.state != State::SelectingHand || sim.hand.is_empty() || sim.hands_left == 0 {
            continue;
        }
        if sim.hand.iter().any(|c| c.face_down) {
            continue;
        }

        let rem_n = sim.hand.len().min(TACTICS_MAX_SLOTS);
        let mut subs2: Vec<Subset> = Vec::new();
        for size in 1..=5usize.min(rem_n) {
            let mut c: Vec<usize> = (0..size).collect();
            loop {
                if let Some(sub) = Subset::from_positions(&c) {
                    subs2.push(sub);
                }
                let mut k = size;
                let mut advanced = false;
                while k > 0 {
                    k -= 1;
                    if c[k] < rem_n - size + k {
                        c[k] += 1;
                        for m in k + 1..size {
                            c[m] = c[m - 1] + 1;
                        }
                        advanced = true;
                        break;
                    }
                }
                if !advanced {
                    break;
                }
            }
        }
        if subs2.is_empty() {
            continue;
        }

        sim.preview_subset_list_best_order(&subs2, &mut pv2_buf);
        let best_pv2 = pv2_buf
            .iter()
            .filter(|pv2| {
                pv2.valid
                    && !pv2.debuffed_hand
                    && pv2.clears_blind
                    && !pv2.luck_dependent
                    && !pv2.pre_scoring_random
                    && !pv2.played_face_down
                    && !pv2.held_hidden_matters
            })
            .max_by(|a, b| a.score.total_cmp(&b.score));

        let Some(pv2) = best_pv2 else {
            continue;
        };

        let mut net_dollars = (pv1_eff.dollars - pv1_eff.tooth_cost) + (pv2.dollars - pv2.tooth_cost);
        if pv1_eff.ox_zeroes_dollars || pv2.ox_zeroes_dollars {
            net_dollars -= game.dollars.max(0.0);
        }
        let mut glass1 = 0i32;
        for &slot in &ordered_pos1 {
            if let Some(c) = game.hand.get(slot) {
                let is_scoring = slot < 32 && (pv1_eff.scoring_mask & (1u32 << slot)) != 0;
                if is_scoring && c.enhancement == Enhancement::Glass && !c.debuff {
                    glass1 += 1;
                }
            }
        }
        let total_score = (pv1_eff.score + pv2.score).round() as i64;
        let key = ((net_dollars * 100.0).round() as i64, -glass1, total_score, prob1);
        if best.as_ref().is_none_or(|(bk, _, _)| key > *bk) {
            best = Some((key, ordered_pos1, pv1_eff));
        }
    }

    best.map(|(_, pos, pv)| (pos, pv))
}

/// Deterministic public-state seed for leak-free `Tactician` rollouts.
fn public_tactics_seed(game: &Game) -> u64 {
    let mut h = DefaultHasher::new();
    game.ante.hash(&mut h);
    game.round.hash(&mut h);
    game.hands_left.hash(&mut h);
    game.discards_left.hash(&mut h);
    game.chips.to_bits().hash(&mut h);
    game.hand.len().hash(&mut h);
    for c in &game.hand {
        c.face_down.hash(&mut h);
        if !c.face_down {
            c.id.hash(&mut h);
            (c.suit as u8).hash(&mut h);
            (c.enhancement as u8).hash(&mut h);
        }
    }
    h.finish()
}

/// Run leak-free `Tactician` on final-hand crisis (`hands_left == 1`, no 1-hand lethal).
fn find_final_hand_tactician_override(
    bundle: &CoachObsBundle,
    type_mask: &[bool],
) -> Option<Recommendation> {
    let game = &bundle.env.game;
    if game.hands_left != 1 || game.hand.is_empty() || game.hand.len() > TACTICS_MAX_SLOTS {
        return None;
    }
    let scope = if game.discards_left > 0 && type_mask[ACTION_DISCARD] {
        TacticsScope::Hand
    } else if type_mask[ACTION_PLAY] {
        TacticsScope::Plays
    } else {
        return None;
    };

    let cfg = TacticsConfig {
        kind: TacticianKind::Rollout,
        k_worlds: 12,
        max_play_cands: 8,
        max_discard_cands: 6,
        halving: true,
        shortcut_clear: true,
        stage_a_samples: 6,
        base_samples: 1,
        ..TacticsConfig::default()
    };
    let mut tac = Tactician::new(cfg);
    let decision = tac.decide(game, public_tactics_seed(game), scope)?;
    if decision.value <= 0.0 {
        return None;
    }

    let (action_type, mut pos) = match decision.choice {
        TacticsChoice::Play(p) => (ACTION_PLAY, p),
        TacticsChoice::Discard(p) => (ACTION_DISCARD, p),
    };
    if pos.is_empty() || pos.len() > 5 || !type_mask[action_type] {
        return None;
    }
    pos.sort_unstable();

    // Verify exact legality against the policy's action mask (respecting hand permutation & forced cards).
    let perm = bundle.env.hand_perm();
    let table = subsets::table();
    let mask = if action_type == ACTION_PLAY {
        &bundle.masks.play_mask
    } else {
        &bundle.masks.discard_mask
    };
    let is_legal = mask.iter().enumerate().any(|(sub_idx, &ok)| {
        if !ok {
            return false;
        }
        let sub = &table[sub_idx];
        if sub.len as usize != pos.len() {
            return false;
        }
        let mut mapped: Vec<usize> = sub.idx[..sub.len as usize]
            .iter()
            .map(|&s| perm.map(s as usize))
            .collect();
        mapped.sort_unstable();
        mapped == pos
    });
    if !is_legal {
        return None;
    }

    Some(Recommendation {
        action_type,
        kind: action_kind(action_type).into(),
        prob: 1.0,
        positions: pos,
        slot: None,
        move_to: None,
        targets: Vec::new(),
        hand_name: None,
        expected_chips: None,
    })
}

fn shop_voucher_index(game: &Game, slot: usize) -> Option<usize> {
    if slot == SHOP_VOUCHER_ROW {
        Some(0)
    } else if slot >= N_SHOP {
        Some(1 + (SHOP_VOUCHER_ROW - SHOP_EXTRA_VOUCHER_ROW0) + (slot - N_SHOP))
    } else if slot >= SHOP_EXTRA_VOUCHER_ROW0
        && slot >= game.shop.as_ref().map_or(0, |s| s.jokers.len())
    {
        Some(1 + (slot - SHOP_EXTRA_VOUCHER_ROW0))
    } else {
        None
    }
}

/// Returns true iff applying `rec` in `CoachPhase::Shop` is strictly deterministic
/// (samples ZERO hidden RNG).
fn is_deterministic_shop_action(game: &Game, rec: &Recommendation) -> bool {
    match rec.action_type {
        ACTION_BUY_SHOP => {
            let Some(slot) = rec.slot else { return false };
            let Some(ref shop) = game.shop else { return false };
            if let Some(v_idx) = shop_voucher_index(game, slot) {
                let v = if v_idx == 0 {
                    shop.voucher.as_ref()
                } else {
                    shop.extra_vouchers.get(v_idx - 1)
                };
                let Some(v) = v else { return false };
                // Overstock immediately generates a new random shop card.
                v.center_key != "v_overstock_norm" && v.center_key != "v_overstock_plus"
            } else {
                slot < shop.jokers.len()
            }
        }
        ACTION_SELL_JOKER => {
            let Some(slot) = rec.slot else { return false };
            let Some(j) = game.jokers.get(slot) else { return false };
            // Invisible Joker duplicates a random owned joker when sold at >= 2 rounds.
            !(j.kind.key() == "j_invisible" && j.invis_rounds >= 2)
        }
        ACTION_SELL_CONSUMABLE => rec.slot.is_some_and(|s| s < game.consumables.len()),
        ACTION_NEXT_ROUND => {
            // Perkeo copies a random consumable on end_shop when >1 consumables are held.
            let has_perkeo = game.jokers.iter().any(|j| j.kind.key() == "j_perkeo" && !j.debuff);
            !(has_perkeo && game.consumables.len() > 1)
        }
        _ => false,
    }
}

fn apply_deterministic_shop_action(game: &mut Game, rec: &Recommendation) -> bool {
    match rec.action_type {
        ACTION_BUY_SHOP => {
            let Some(slot) = rec.slot else { return false };
            if let Some(v_idx) = shop_voucher_index(game, slot) {
                game.buy_voucher_at(v_idx)
            } else {
                let Some(key) = game
                    .shop
                    .as_ref()
                    .and_then(|s| s.jokers.get(slot))
                    .map(|c| c.center_key.clone())
                else {
                    return false;
                };
                match center_set(&key).unwrap_or("Default") {
                    "Joker" => game.buy_joker(slot),
                    "Tarot" | "Planet" | "Spectral" => game.buy_consumable(slot),
                    _ => game.buy_playing_card(slot),
                }
            }
        }
        ACTION_SELL_JOKER => rec.slot.is_some_and(|s| game.sell_joker(s)),
        ACTION_SELL_CONSUMABLE => rec.slot.is_some_and(|s| game.sell_consumable(s)),
        ACTION_NEXT_ROUND => {
            game.end_shop();
            true
        }
        _ => false,
    }
}

/// 1-ply `value`-head reranking across top-K deterministic Shop candidates when the
/// policy is uncertain (`recs[0].prob < 0.80`) and `recs[0]` itself is deterministic.
fn rerank_shop_by_value_head(
    bundle: &CoachObsBundle,
    recs: &mut [Recommendation],
    eval_child_value: &mut dyn FnMut(&OnnxObsTensors) -> Result<f32, String>,
) {
    if recs.len() < 2 || recs[0].prob >= 0.80 {
        return;
    }
    if !is_deterministic_shop_action(&bundle.env.game, &recs[0]) {
        return;
    }

    let mut det_indices: Vec<usize> = Vec::with_capacity(4);
    for (idx, r) in recs.iter().enumerate() {
        if is_deterministic_shop_action(&bundle.env.game, r) {
            det_indices.push(idx);
            if det_indices.len() == 4 {
                break;
            }
        }
    }
    if det_indices.len() < 2 {
        return;
    }

    let mut scored: Vec<(usize, f32)> = Vec::with_capacity(det_indices.len());
    for idx in det_indices {
        let mut child_env = bundle.env.clone();
        child_env.joker_moves = 0;
        if !apply_deterministic_shop_action(&mut child_env.game, &recs[idx]) {
            continue;
        }
        let child_tensors = OnnxObsTensors::from(child_env.obs());
        if let Ok(v) = eval_child_value(&child_tensors) {
            if v.is_finite() {
                scored.push((idx, v));
            }
        }
    }

    let Some(&(_, top_val)) = scored.iter().find(|&&(i, _)| i == 0) else {
        return;
    };
    let Some(&(best_idx, best_val)) = scored
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
    else {
        return;
    };

    // Margin guard so value-head noise does not override close policy calls.
    if best_idx != 0 && best_val > top_val + 0.03 {
        let winner = recs[best_idx].clone();
        for i in (1..=best_idx).rev() {
            recs[i] = recs[i - 1].clone();
        }
        recs[0] = winner;
        let max_p = recs.iter().map(|r| r.prob).fold(0.0f32, f32::max);
        recs[0].prob = max_p.max(recs[0].prob);
    }
}

fn decode_policy_outputs_with_value_eval(
    out: &PolicyOutputs,
    bundle: &CoachObsBundle,
    top_k: usize,
    latency_ms: f64,
    opts: AdviseOptions,
    eval_child_value: Option<&mut dyn FnMut(&OnnxObsTensors) -> Result<f32, String>>,
) -> Result<AdviceResult, String> {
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

    // Phase 2: Deterministic joker order check (prune zero/negative-EV moves, surface EV-positive).
    let joker_order_advice = if opts.use_solvers && type_mask[ACTION_MOVE_JOKER] {
        solve_joker_order(&bundle.env.game, bundle.phase, &full_joker_move_mask)
    } else {
        JokerOrderAdvice::Unchecked
    };
    let has_other_legal_action = type_mask
        .iter()
        .enumerate()
        .any(|(at, &ok)| ok && at != ACTION_MOVE_JOKER);
    let prune_policy_move_joker = opts.use_solvers
        && has_other_legal_action
        && !matches!(joker_order_advice, JokerOrderAdvice::Unchecked);

    let mut recs: Vec<Recommendation> = Vec::new();
    let mut winning_action_type: Option<(usize, f32)> = None;
    let mut play_sub_probs: Option<Vec<f32>> = None;

    // Hierarchical decoding matching Forkei `policy.py:_heads_static`:
    // Pick the winning action type via `argmax(type_probs)`, then rank sub-actions
    // within each action type via `sp / max_sp` scaled by `tp`. Thus the top sub-action
    // of every action type `at` has `prob = tp`, guaranteeing `recs[0]` is strictly
    // `argmax(type) -> argmax(sub | type)` while keeping `recs` monotonically descending
    // and preserving rich alternatives from both the winning and runner-up action types.
    for (at, &legal) in type_mask.iter().enumerate() {
        let tp = type_probs[at];
        if !legal || tp <= 0.0 || !tp.is_finite() {
            continue;
        }
        if at == ACTION_MOVE_JOKER && prune_policy_move_joker {
            continue;
        }
        let prev_len = recs.len();
        match at {
            ACTION_PLAY => {
                let probs = masked_softmax(&out.play_logits, &bundle.masks.play_mask);
                let max_sp = probs
                    .iter()
                    .enumerate()
                    .filter(|&(idx, &sp)| bundle.masks.play_mask[idx] && sp > 0.0)
                    .map(|(_, &sp)| sp)
                    .fold(0.0f32, f32::max);
                if max_sp > 0.0 {
                    for (sub_idx, &sp) in probs.iter().enumerate() {
                        if !bundle.masks.play_mask[sub_idx] || sp <= 0.0 {
                            continue;
                        }
                        let sub = &table[sub_idx];
                        let mut positions: Vec<usize> = sub.idx[..sub.len as usize]
                            .iter()
                            .map(|&s| perm.map(s as usize))
                            .collect();
                        positions.sort_unstable();
                        let hier_prob = (tp * (sp / max_sp)).min(tp);
                        recs.push(Recommendation {
                            action_type: at,
                            kind: action_kind(at).into(),
                            prob: hier_prob,
                            positions,
                            slot: None,
                            move_to: None,
                            targets: Vec::new(),
                            hand_name: None,
                            expected_chips: None,
                        });
                    }
                }
                play_sub_probs = Some(probs);
            }
            ACTION_DISCARD => {
                let mask = &bundle.masks.discard_mask;
                let probs = masked_softmax(&out.discard_logits, mask);
                let max_sp = probs
                    .iter()
                    .enumerate()
                    .filter(|&(idx, &sp)| mask[idx] && sp > 0.0)
                    .map(|(_, &sp)| sp)
                    .fold(0.0f32, f32::max);
                if max_sp > 0.0 {
                    for (sub_idx, sp) in probs.into_iter().enumerate() {
                        if !mask[sub_idx] || sp <= 0.0 {
                            continue;
                        }
                        let sub = &table[sub_idx];
                        let mut positions: Vec<usize> = sub.idx[..sub.len as usize]
                            .iter()
                            .map(|&s| perm.map(s as usize))
                            .collect();
                        positions.sort_unstable();
                        let hier_prob = (tp * (sp / max_sp)).min(tp);
                        recs.push(Recommendation {
                            action_type: at,
                            kind: action_kind(at).into(),
                            prob: hier_prob,
                            positions,
                            slot: None,
                            move_to: None,
                            targets: Vec::new(),
                            hand_name: None,
                            expected_chips: None,
                        });
                    }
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
                let probs = masked_softmax(row, mask);
                let max_sp = probs
                    .iter()
                    .enumerate()
                    .filter(|&(slot, &sp)| mask[slot] && sp > 0.0)
                    .map(|(_, &sp)| sp)
                    .fold(0.0f32, f32::max);
                if max_sp > 0.0 {
                    for (slot, sp) in probs.into_iter().enumerate() {
                        if !mask[slot] || sp <= 0.0 {
                            continue;
                        }
                        let move_to = if at == ACTION_MOVE_JOKER {
                            best_move_to(&out.move_to_logits, slot, &full_joker_move_mask)
                                .map(|(to, _)| to)
                        } else {
                            None
                        };
                        let targets = match at {
                            ACTION_USE_CONSUMABLE => {
                                let cons_key = bundle
                                    .env
                                    .game
                                    .consumables
                                    .get(slot)
                                    .map(|c| c.key.as_str())
                                    .unwrap_or("");
                                let target_mask = target_card_mask(bundle, &full_card_mask, cons_key);
                                decode_targets(
                                    &out.tgt_cons_logits,
                                    slot,
                                    bundle.masks.full_use_target_bounds(slot),
                                    &target_mask,
                                    |h| perm.map(h),
                                    cons_key == "c_death",
                                )
                            }
                            ACTION_PICK_PACK => {
                                let pack_key = bundle
                                    .env
                                    .game
                                    .pack
                                    .as_ref()
                                    .and_then(|p| p.cards.get(slot))
                                    .map(|it| it.card.center_key.as_str())
                                    .unwrap_or("");
                                let target_mask = target_card_mask(bundle, &full_card_mask, pack_key);
                                decode_targets(
                                    &out.tgt_pack_logits,
                                    slot,
                                    pack_target_bounds(bundle, slot),
                                    &target_mask,
                                    |h| perm.map(h),
                                    pack_key == "c_death",
                                )
                            }
                            _ => Vec::new(),
                        };
                        let hier_prob = (tp * (sp / max_sp)).min(tp);
                        recs.push(Recommendation {
                            action_type: at,
                            kind: action_kind(at).into(),
                            prob: hier_prob,
                            positions: Vec::new(),
                            slot: Some(slot),
                            move_to,
                            targets,
                            hand_name: None,
                            expected_chips: None,
                        });
                    }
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
                    action_type: at,
                    kind: action_kind(at).into(),
                    prob: tp,
                    positions: Vec::new(),
                    slot: None,
                    move_to: None,
                    targets: Vec::new(),
                    hand_name: None,
                    expected_chips: None,
                });
            }
            _ => {}
        }

        if recs.len() > prev_len
            && winning_action_type.is_none_or(|(_, best_tp)| tp > best_tp)
        {
            winning_action_type = Some((at, tp));
        }
    }

    // Phase 2 solvers:
    // 1. Surface genuinely EV-positive deterministic joker order move.
    // 2. Deterministic `shortcut_clear` lethal override + "dump filler" tie-breaking,
    //    STRICTLY scoped to when the policy's winning action type is `Play` or `Discard`
    //    (NEVER preempting `Use Consumable`, `Move Joker`, etc.).
    let mut solver_override: Option<Recommendation> = None;
    if opts.use_solvers {
        if let JokerOrderAdvice::Improve { from, to, gain_ratio } = joker_order_advice {
            if gain_ratio >= 0.01 {
                solver_override = Some(Recommendation {
                    action_type: ACTION_MOVE_JOKER,
                    kind: action_kind(ACTION_MOVE_JOKER).into(),
                    prob: 1.0,
                    positions: Vec::new(),
                    slot: Some(from),
                    move_to: Some(to),
                    targets: Vec::new(),
                    hand_name: None,
                    expected_chips: None,
                });
            }
        }

        if solver_override.is_none()
            && bundle.phase == CoachPhase::Playing
            && type_mask[ACTION_PLAY]
            && matches!(
                winning_action_type.map(|(at, _)| at),
                Some(ACTION_PLAY | ACTION_DISCARD)
            )
        {
            let mut play_sub_indices: Vec<usize> = Vec::new();
            let mut play_positions_list: Vec<Vec<usize>> = Vec::new();
            let mut play_eng_subsets: Vec<Subset> = Vec::new();
            for (sub_idx, &ok) in bundle.masks.play_mask.iter().enumerate() {
                if !ok {
                    continue;
                }
                let sub = &table[sub_idx];
                let mut positions: Vec<usize> = sub.idx[..sub.len as usize]
                    .iter()
                    .map(|&s| perm.map(s as usize))
                    .collect();
                positions.sort_unstable();
                if let Some(esub) = Subset::from_positions(&positions) {
                    play_sub_indices.push(sub_idx);
                    play_positions_list.push(positions);
                    play_eng_subsets.push(esub);
                }
            }
            if !play_eng_subsets.is_empty() {
                let mut play_pv_buf: Vec<PlayPreview> = Vec::new();
                bundle
                    .env
                    .game
                    .preview_subset_list_best_order(&play_eng_subsets, &mut play_pv_buf);
                let tp_play = type_probs[ACTION_PLAY];
                let lethal_candidates: Vec<(Vec<usize>, PlayPreview, f32)> = play_sub_indices
                    .iter()
                    .zip(play_positions_list.into_iter())
                    .zip(play_pv_buf.into_iter())
                    .map(|((&sub_idx, positions), pv)| {
                        let sp = play_sub_probs
                            .as_ref()
                            .and_then(|p| p.get(sub_idx).copied())
                            .unwrap_or(0.0);
                        (positions, pv, tp_play * sp)
                    })
                    .collect();
                if let Some((lethal_pos, lethal_pv)) =
                    find_deterministic_lethal_play(&bundle.env.game, &lethal_candidates)
                {
                    let mut lethal_set = lethal_pos.clone();
                    lethal_set.sort_unstable();
                    recs.retain(|r| {
                        if r.action_type != ACTION_PLAY {
                            return true;
                        }
                        let mut s = r.positions.clone();
                        s.sort_unstable();
                        s != lethal_set
                    });
                    solver_override = Some(Recommendation {
                        action_type: ACTION_PLAY,
                        kind: action_kind(ACTION_PLAY).into(),
                        prob: 1.0,
                        positions: lethal_pos,
                        slot: None,
                        move_to: None,
                        targets: Vec::new(),
                        hand_name: Some(lethal_pv.hand.name().to_string()),
                        expected_chips: Some(lethal_pv.score),
                    });
                } else if opts.search_two_hand_enabled() {
                    // Phase 3A: Guaranteed 2-hand visible-hand lethal (zero deck peeking).
                    if let Some((two_pos, two_pv)) =
                        find_two_hand_visible_lethal(&bundle.env.game, &lethal_candidates)
                    {
                        let mut two_set = two_pos.clone();
                        two_set.sort_unstable();
                        recs.retain(|r| {
                            if r.action_type != ACTION_PLAY {
                                return true;
                            }
                            let mut s = r.positions.clone();
                            s.sort_unstable();
                            s != two_set
                        });
                        solver_override = Some(Recommendation {
                            action_type: ACTION_PLAY,
                            kind: action_kind(ACTION_PLAY).into(),
                            prob: 1.0,
                            positions: two_pos,
                            slot: None,
                            move_to: None,
                            targets: Vec::new(),
                            hand_name: Some(two_pv.hand.name().to_string()),
                            expected_chips: Some(two_pv.score),
                        });
                    }
                }
            }
        }
    }

    // Phase 3B: Final-hand crisis Tactician search (`hands_left == 1`, no 1-hand lethal).
    if opts.search_tactician_enabled()
        && solver_override.is_none()
        && bundle.phase == CoachPhase::Playing
        && matches!(
            winning_action_type.map(|(at, _)| at),
            Some(ACTION_PLAY | ACTION_DISCARD)
        )
    {
        if let Some(tac_rec) = find_final_hand_tactician_override(bundle, &type_mask) {
            let mut tac_set = tac_rec.positions.clone();
            tac_set.sort_unstable();
            let tac_at = tac_rec.action_type;
            recs.retain(|r| {
                if r.action_type != tac_at {
                    return true;
                }
                let mut s = r.positions.clone();
                s.sort_unstable();
                s != tac_set
            });
            solver_override = Some(tac_rec);
        }
    }

    recs.sort_by(|a, b| {
        b.prob
            .total_cmp(&a.prob)
            .then_with(|| type_probs[b.action_type].total_cmp(&type_probs[a.action_type]))
            .then_with(|| a.action_type.cmp(&b.action_type))
    });

    // Phase 3C: Shop 1-ply value-head reranking across top-K deterministic Shop actions.
    if opts.search_shop_rerank_enabled()
        && solver_override.is_none()
        && bundle.phase == CoachPhase::Shop
    {
        if let Some(eval_fn) = eval_child_value {
            rerank_shop_by_value_head(bundle, &mut recs, eval_fn);
        }
    }
    if let Some(ovr) = solver_override {
        for r in &mut recs {
            r.prob = r.prob.min(0.999);
        }
        recs.insert(0, ovr);
    }
    recs.truncate(top_k);

    // Populate `hand_name` / `expected_chips` for returned `Play` recommendations, and
    // when Phase 2 solvers are enabled, apply exact `best_card_order`.
    for rec in &mut recs {
        if rec.action_type == ACTION_PLAY {
            if opts.use_solvers && rec.positions.len() > 1 {
                if let Some(bco) = bundle.env.game.best_card_order(&rec.positions) {
                    if bco.changed {
                        rec.positions = bco.order.played;
                    }
                    rec.hand_name = Some(bco.preview.hand.name().to_string());
                    rec.expected_chips = Some(bco.preview.score);
                    continue;
                }
            }
            if rec.hand_name.is_none() {
                if let Ok(pv) = eval::score_play(&bundle.env, &rec.positions) {
                    rec.hand_name = Some(pv.hand_name.to_string());
                    rec.expected_chips = Some(pv.score);
                }
            }
        }
    }

    Ok(AdviceResult {
        phase: phase_name(bundle.phase).into(),
        value: out.value,
        latency_ms,
        recommendations: recs,
    })
}

fn target_card_mask(bundle: &CoachObsBundle, full_card_mask: &[bool], cons_key: &str) -> Vec<bool> {
    let mut mask = full_card_mask.to_vec();
    if cons_key == "c_aura" {
        let perm = bundle.env.hand_perm();
        let hand = &bundle.env.game.hand;
        for (h, ok) in mask.iter_mut().enumerate() {
            if !*ok {
                continue;
            }
            let real = perm.map(h);
            // Match Forkei policy.py L1437-1439 & obs-v5:
            // Aura cannot target a face-up hand card that already has an edition.
            if hand.get(real).is_some_and(|c| !c.face_down && c.edition.is_some()) {
                *ok = false;
            }
        }
    }
    mask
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
    let Some(item) = bundle.env.game.pack.as_ref().and_then(|p| p.cards.get(slot)) else {
        return [0, 0];
    };
    if item.card.center_key == "c_aura" {
        return [1, 1];
    }
    highlight_limits(&item.card.center_key)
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

#[cfg(test)]
mod phase2_tests {
    use super::*;
    use balatro_coach_obs::json_input::build_from_public_json_with_joker_moves;
    use serde_json::json;

    fn playing_payload(jokers: Value, cards: Value, requirement: f64) -> Value {
        json!({
            "schema": "public-state/v4",
            "phase": "Playing",
            "ante": 1,
            "round": 1,
            "stake": 1,
            "deck": "b_red",
            "blind": "bl_small",
            "blind_states": ["Current", "Upcoming", "Upcoming"],
            "chips": 0.0,
            "requirement": requirement,
            "hands_left": 4,
            "discards_left": 3,
            "hands_played": 0,
            "discards_used": 0,
            "money": 10.0,
            "hand_limit": 8,
            "jokers": jokers,
            "cards": cards,
            "discarded": [],
            "deck_cards": [],
            "deck_count": 0,
            "opening": { "boss": "bl_hook", "small_tag": "tag_uncommon", "big_tag": "tag_rare" }
        })
    }

    #[test]
    fn joker_move_tracker_increments_and_masks_at_budget() {
        let cards = json!([
            {"visible": true, "rank": "Ace", "suit": "Spades"},
            {"visible": true, "rank": "King", "suit": "Hearts"},
            {"visible": true, "rank": "Queen", "suit": "Clubs"},
            {"visible": true, "rank": "Jack", "suit": "Diamonds"},
            {"visible": true, "rank": "10", "suit": "Spades"}
        ]);
        let j_ab = json!([{"key": "j_joker"}, {"key": "j_cavendish"}]);
        let j_ba = json!([{"key": "j_cavendish"}, {"key": "j_joker"}]);
        let p_ab = playing_payload(j_ab, cards.clone(), 300.0);
        let p_ba = playing_payload(j_ba, cards.clone(), 300.0);

        let mut tracker = JokerMoveTracker::default();
        assert_eq!(tracker.observe(&p_ab), 0);
        // Same snapshot re-queried does not increment
        assert_eq!(tracker.observe(&p_ab), 0);
        // Reorder increments 1 -> 2 -> 3
        assert_eq!(tracker.observe(&p_ba), 1);
        assert_eq!(tracker.observe(&p_ab), 2);
        assert_eq!(tracker.observe(&p_ba), 3);

        // At joker_moves = 3 (move_budget = 3), ACTION_MOVE_JOKER is natively masked!
        let b3 = build_from_public_json_with_joker_moves(&p_ba, 3).expect("build bundle");
        assert!(
            !b3.masks.effective_type_mask()[ACTION_MOVE_JOKER],
            "joker_moves=3 must mask ACTION_MOVE_JOKER natively"
        );

        // Changing money resets tracker to 0
        let mut p_money = p_ba.clone();
        p_money["money"] = json!(15.0);
        assert_eq!(tracker.observe(&p_money), 0);
    }

    #[test]
    fn joker_order_solver_fixes_xmult_before_plus_mult_and_prunes_optimal() {
        let cards = json!([
            {"visible": true, "rank": "Ace", "suit": "Spades"},
            {"visible": true, "rank": "Ace", "suit": "Hearts"},
            {"visible": true, "rank": "7", "suit": "Clubs"},
            {"visible": true, "rank": "5", "suit": "Diamonds"},
            {"visible": true, "rank": "2", "suit": "Spades"}
        ]);
        // Suboptimal: x3 (Cavendish) BEFORE +4 (Joker)
        let bad = playing_payload(
            json!([{"key": "j_cavendish"}, {"key": "j_joker"}]),
            cards.clone(),
            300.0,
        );
        let b_bad = build_from_public_json_with_joker_moves(&bad, 0).expect("build bad");
        let mask = b_bad.masks.full_joker_move_mask();
        let adv = solve_joker_order(&b_bad.env.game, b_bad.phase, &mask);
        assert!(
            matches!(adv, JokerOrderAdvice::Improve { from: 1, to: 0, gain_ratio } if gain_ratio > 0.05),
            "expected Improve(1 -> 0) for [Cavendish, Joker], got {adv:?}"
        );

        // Optimal: +4 (Joker) BEFORE x3 (Cavendish)
        let good = playing_payload(
            json!([{"key": "j_joker"}, {"key": "j_cavendish"}]),
            cards,
            300.0,
        );
        let b_good = build_from_public_json_with_joker_moves(&good, 0).expect("build good");
        let mask_g = b_good.masks.full_joker_move_mask();
        let adv_g = solve_joker_order(&b_good.env.game, b_good.phase, &mask_g);
        assert_eq!(adv_g, JokerOrderAdvice::Optimal, "optimal [Joker, Cavendish] must prune Move Joker");
    }

    #[test]
    fn card_order_solver_places_face_card_first_for_hanging_chad_photograph() {
        // Hanging Chad (retriggers FIRST played card twice) + Photograph (x2 on first face card).
        // Two Pair of 5s and Kings: putting King first scores dramatically higher than 5 first!
        let cards = json!([
            {"visible": true, "rank": "5", "suit": "Spades"},
            {"visible": true, "rank": "5", "suit": "Hearts"},
            {"visible": true, "rank": "King", "suit": "Clubs"},
            {"visible": true, "rank": "King", "suit": "Diamonds"},
            {"visible": true, "rank": "2", "suit": "Spades"}
        ]);
        let payload = playing_payload(
            json!([{"key": "j_hanging_chad"}, {"key": "j_photograph"}]),
            cards,
            10_000.0,
        );
        let bundle = build_from_public_json_with_joker_moves(&payload, 0).expect("build");
        let bco = bundle
            .env
            .game
            .best_card_order(&[0, 1, 2, 3])
            .expect("best_card_order");
        assert!(bco.changed, "Hanging Chad + Photograph must reorder King ahead of 5");
        assert!(
            bco.order.played[0] == 2 || bco.order.played[0] == 3,
            "first played card must be a King (slot 2 or 3), got {:?}",
            bco.order.played
        );
        assert!(bco.preview.score > bco.baseline.score);
    }

    #[test]
    fn lethal_override_clears_and_dumps_safe_filler_while_preserving_gold_card() {
        // Pair of Aces easily clears 50-chip blind; slots 2, 3 are safe low filler (2, 3),
        // slot 4 is a Gold Card that should be HELD in hand for +$3!
        let cards = json!([
            {"visible": true, "rank": "Ace", "suit": "Spades"},
            {"visible": true, "rank": "Ace", "suit": "Hearts"},
            {"visible": true, "rank": "2", "suit": "Clubs"},
            {"visible": true, "rank": "3", "suit": "Diamonds"},
            {"visible": true, "rank": "4", "suit": "Spades", "enhancement": "m_gold"}
        ]);
        let payload = playing_payload(json!([]), cards, 50.0);
        let bundle = build_from_public_json_with_joker_moves(&payload, 0).expect("build");
        let table = subsets::table();
        let perm = bundle.env.hand_perm();
        let mut subs = Vec::new();
        let mut pos_list = Vec::new();
        for (idx, &ok) in bundle.masks.play_mask.iter().enumerate() {
            if !ok {
                continue;
            }
            let sub = &table[idx];
            let mut pos: Vec<usize> = sub.idx[..sub.len as usize]
                .iter()
                .map(|&s| perm.map(s as usize))
                .collect();
            pos.sort_unstable();
            if let Some(es) = Subset::from_positions(&pos) {
                subs.push(es);
                pos_list.push(pos);
            }
        }
        let mut pvs = Vec::new();
        bundle.env.game.preview_subset_list_best_order(&subs, &mut pvs);
        let cands: Vec<(Vec<usize>, PlayPreview, f32)> = pos_list
            .into_iter()
            .zip(pvs.into_iter())
            .map(|(p, pv)| (p, pv, 0.01))
            .collect();

        let (lethal_pos, lethal_pv) =
            find_deterministic_lethal_play(&bundle.env.game, &cands).expect("must find lethal");
        assert!(lethal_pv.clears_blind);
        assert!(
            !lethal_pos.contains(&4),
            "must hold Gold Card (slot 4) in hand for +$3, got {lethal_pos:?}"
        );
        assert!(
            lethal_pos.contains(&2) && lethal_pos.contains(&3),
            "must dump safe non-scoring filler cards (slots 2, 3), got {lethal_pos:?}"
        );
    }
}

#[cfg(test)]
mod step_a_tests {
    use super::*;
    use crate::onnx_policy::{
        N_ACTION_TYPES, N_PTR_HEADS, N_SUBSETS, TGT_CONS_SLOTS, TGT_PACK_SLOTS,
    };
    use balatro_coach_obs::json_input::build_from_public_json;
    use serde_json::json;

    fn zero_policy_outputs() -> PolicyOutputs {
        PolicyOutputs {
            type_logits: vec![-100.0; N_ACTION_TYPES],
            play_logits: vec![0.0; N_SUBSETS],
            discard_logits: vec![0.0; N_SUBSETS],
            ptr_logits: vec![0.0; N_PTR_HEADS * PTR_WIDTH],
            move_to_logits: vec![0.0; MOVE_WIDTH * MOVE_WIDTH],
            tgt_cons_logits: vec![0.0; TGT_CONS_SLOTS * MAX_TGT_STEPS * TGT_HAND_CLASSES],
            tgt_pack_logits: vec![0.0; TGT_PACK_SLOTS * MAX_TGT_STEPS * TGT_HAND_CLASSES],
            value: 0.5,
        }
    }

    #[test]
    fn hierarchical_buy_split_across_two_jokers_beats_next_round() {
        let payload = json!({
            "schema": "public-state/v4",
            "phase": "Shop",
            "ante": 1,
            "round": 1,
            "stake": 1,
            "deck": "b_red",
            "blind_states": ["Defeated", "Upcoming", "Upcoming"],
            "money": 10.0,
            "reroll_cost": 5.0,
            "deck_count": 52,
            "shop_cards": [
                {"key": "j_joker", "cost": 2},
                {"key": "j_greedy_joker", "cost": 5}
            ],
            "shop_vouchers": [],
            "shop_boosters": [],
            "opening": { "boss": "bl_hook", "small_tag": "tag_uncommon", "big_tag": "tag_rare" }
        });
        let bundle = build_from_public_json(&payload).expect("build shop bundle");
        let mut out = zero_policy_outputs();
        // P(Buy) = 0.55, P(Next Round) = 0.30, P(Reroll) = 0.15
        out.type_logits[ACTION_BUY_SHOP] = 0.55f32.ln();
        out.type_logits[ACTION_NEXT_ROUND] = 0.30f32.ln();
        out.type_logits[ACTION_REROLL_SHOP] = 0.15f32.ln();
        // Buy split nearly evenly across slot 0 and slot 1 (0.275 each in flat tp*sp!)
        // Under flat tp*sp, 0.275 < 0.30 so Next Round wrongly won; under hierarchical decoding,
        // Buy (0.55) strictly beats Next Round (0.30).
        out.ptr_logits[3 * PTR_WIDTH] = 0.01;
        out.ptr_logits[3 * PTR_WIDTH + 1] = 0.0;

        let res = decode_policy_outputs(
            &out,
            &bundle,
            4,
            0.1,
            AdviseOptions { use_solvers: false, ..Default::default() },
        )
        .expect("decode");
        assert_eq!(
            res.recommendations[0].action_type, ACTION_BUY_SHOP,
            "P(Buy)=0.55 split across 2 jokers must beat P(Next Round)=0.30"
        );
        assert_eq!(res.recommendations[0].slot, Some(0));
        // Runner-up alternatives include both second Buy slot and Next Round, sorted descending.
        assert!(res.recommendations.iter().any(|r| r.action_type == ACTION_NEXT_ROUND));
        for w in res.recommendations.windows(2) {
            assert!(w[0].prob >= w[1].prob - 1e-6);
        }
    }

    #[test]
    fn hierarchical_pick_pack_split_across_three_cards_beats_skip_pack() {
        let payload = json!({
            "schema": "public-state/v4",
            "phase": "Pack",
            "ante": 1,
            "round": 1,
            "stake": 1,
            "deck": "b_red",
            "blind_states": ["Defeated", "Upcoming", "Upcoming"],
            "money": 6.0,
            "deck_count": 52,
            "pack_key": "p_buffoon_jumbo_1",
            "pack_choices_left": 1,
            "in_shop": true,
            "pack_cards": [
                {"key": "j_joker"},
                {"key": "j_greedy_joker"},
                {"key": "j_lusty_joker"}
            ],
            "opening": { "boss": "bl_hook", "small_tag": "tag_uncommon", "big_tag": "tag_rare" }
        });
        let bundle = build_from_public_json(&payload).expect("build pack bundle");
        let mut out = zero_policy_outputs();
        // P(Pick Pack) = 0.65 split across 3 cards (~0.217 each) vs P(Skip Pack) = 0.35
        out.type_logits[ACTION_PICK_PACK] = 0.65f32.ln();
        out.type_logits[ACTION_SKIP_PACK] = 0.35f32.ln();
        out.ptr_logits[6 * PTR_WIDTH] = 0.0;
        out.ptr_logits[6 * PTR_WIDTH + 1] = 0.05;
        out.ptr_logits[6 * PTR_WIDTH + 2] = 0.0;

        let res = decode_policy_outputs(
            &out,
            &bundle,
            4,
            0.1,
            AdviseOptions { use_solvers: false, ..Default::default() },
        )
        .expect("decode");
        assert_eq!(
            res.recommendations[0].action_type, ACTION_PICK_PACK,
            "P(Pick Pack)=0.65 split across 3 cards must beat P(Skip Pack)=0.35"
        );
        assert_eq!(res.recommendations[0].slot, Some(1));
        assert!(res.recommendations.iter().any(|r| r.action_type == ACTION_SKIP_PACK));
        for w in res.recommendations.windows(2) {
            assert!(w[0].prob >= w[1].prob - 1e-6);
        }
    }

    #[test]
    fn aura_pack_and_use_mask_out_editioned_hand_cards() {
        // Spectral pack with c_aura; hand slot 0 already has Foil edition, slot 1 is editionless.
        let pack_payload = json!({
            "schema": "public-state/v4",
            "phase": "Pack",
            "ante": 1,
            "round": 1,
            "stake": 1,
            "deck": "b_red",
            "blind_states": ["Defeated", "Upcoming", "Upcoming"],
            "money": 6.0,
            "deck_count": 50,
            "pack_key": "p_spectral_normal_1",
            "pack_choices_left": 1,
            "in_shop": true,
            "pack_cards": [
                {"key": "c_aura"},
                {"key": "c_wraith"}
            ],
            "hand": [
                {"visible": true, "rank": "Ace", "suit": "Spades", "edition": "e_foil"},
                {"visible": true, "rank": "King", "suit": "Hearts"}
            ],
            "opening": { "boss": "bl_hook", "small_tag": "tag_uncommon", "big_tag": "tag_rare" }
        });
        let bundle = build_from_public_json(&pack_payload).expect("build spectral pack bundle");
        assert_eq!(
            pack_target_bounds(&bundle, 0),
            [1, 1],
            "c_aura in pack must have target bounds [1, 1]"
        );

        let mut out = zero_policy_outputs();
        out.type_logits[ACTION_PICK_PACK] = 10.0;
        out.ptr_logits[6 * PTR_WIDTH] = 10.0; // slot 0 = c_aura
        // Policy target logits strongly prefer hand slot 0 (Foil Ace), which is ILLEGAL for Aura.
        out.tgt_pack_logits[0] = 20.0;
        out.tgt_pack_logits[1] = 1.0;

        let res = decode_policy_outputs(
            &out,
            &bundle,
            3,
            0.1,
            AdviseOptions { use_solvers: false, ..Default::default() },
        )
        .expect("decode pack aura");
        assert_eq!(res.recommendations[0].action_type, ACTION_PICK_PACK);
        assert_eq!(res.recommendations[0].slot, Some(0));
        assert_eq!(
            res.recommendations[0].targets,
            vec![1],
            "c_aura must mask out editioned hand card 0 and pick editionless card 1"
        );

        // Also verify ACTION_USE_CONSUMABLE with c_aura held in consumables.
        let use_payload = json!({
            "schema": "public-state/v4",
            "phase": "Playing",
            "ante": 1,
            "round": 1,
            "stake": 1,
            "deck": "b_red",
            "blind": "bl_small",
            "blind_states": ["Current", "Upcoming", "Upcoming"],
            "chips": 0.0,
            "requirement": 300.0,
            "hands_left": 4,
            "discards_left": 3,
            "hands_played": 0,
            "discards_used": 0,
            "money": 10.0,
            "hand_limit": 8,
            "consumables": [{"key": "c_aura"}],
            "cards": [
                {"visible": true, "rank": "Ace", "suit": "Spades", "edition": "e_holo"},
                {"visible": true, "rank": "King", "suit": "Hearts"}
            ],
            "discarded": [],
            "deck_cards": [],
            "deck_count": 0,
            "opening": { "boss": "bl_hook", "small_tag": "tag_uncommon", "big_tag": "tag_rare" }
        });
        let use_bundle = build_from_public_json(&use_payload).expect("build use aura bundle");
        let mut use_out = zero_policy_outputs();
        use_out.type_logits[ACTION_USE_CONSUMABLE] = 10.0;
        use_out.ptr_logits[2 * PTR_WIDTH] = 10.0;
        use_out.tgt_cons_logits[0] = 20.0; // Holo Ace (illegal)
        use_out.tgt_cons_logits[1] = 1.0; // Editionless King (legal)

        let use_res = decode_policy_outputs(
            &use_out,
            &use_bundle,
            3,
            0.1,
            AdviseOptions { use_solvers: true, ..Default::default() },
        )
        .expect("decode use aura");
        assert_eq!(use_res.recommendations[0].action_type, ACTION_USE_CONSUMABLE);
        assert_eq!(use_res.recommendations[0].targets, vec![1]);
    }

    #[test]
    fn shortcut_clear_does_not_preempt_use_consumable_but_applies_to_play() {
        // Pair of Aces easily clears 50-chip blind, AND player holds c_hermit ($10 -> +$10).
        let payload = json!({
            "schema": "public-state/v4",
            "phase": "Playing",
            "ante": 1,
            "round": 1,
            "stake": 1,
            "deck": "b_red",
            "blind": "bl_small",
            "blind_states": ["Current", "Upcoming", "Upcoming"],
            "chips": 0.0,
            "requirement": 50.0,
            "hands_left": 4,
            "discards_left": 3,
            "hands_played": 0,
            "discards_used": 0,
            "money": 10.0,
            "hand_limit": 8,
            "consumables": [{"key": "c_hermit"}],
            "cards": [
                {"visible": true, "rank": "Ace", "suit": "Spades"},
                {"visible": true, "rank": "Ace", "suit": "Hearts"},
                {"visible": true, "rank": "2", "suit": "Clubs"},
                {"visible": true, "rank": "3", "suit": "Diamonds"},
                {"visible": true, "rank": "4", "suit": "Spades", "enhancement": "m_gold"}
            ],
            "discarded": [],
            "deck_cards": [],
            "deck_count": 0,
            "opening": { "boss": "bl_hook", "small_tag": "tag_uncommon", "big_tag": "tag_rare" }
        });
        let bundle = build_from_public_json(&payload).expect("build bundle");

        // Case 1: Policy's winning action type is Use Consumable (c_hermit).
        // shortcut_clear MUST NOT preempt it!
        let mut out_cons = zero_policy_outputs();
        out_cons.type_logits[ACTION_USE_CONSUMABLE] = 2.0;
        out_cons.type_logits[ACTION_PLAY] = 0.0;
        out_cons.ptr_logits[2 * PTR_WIDTH] = 5.0;

        let res_cons = decode_policy_outputs(
            &out_cons,
            &bundle,
            3,
            0.1,
            AdviseOptions { use_solvers: true, ..Default::default() },
        )
        .expect("decode cons");
        assert_eq!(
            res_cons.recommendations[0].action_type, ACTION_USE_CONSUMABLE,
            "shortcut_clear must NEVER preempt Use Consumable (Hermit/Temperance/Death)"
        );

        // Case 2: Policy's winning action type is Play (or Discard).
        // shortcut_clear SHOULD fire and pick the lethal dump-filler play holding Gold card (slot 4).
        let mut out_play = zero_policy_outputs();
        out_play.type_logits[ACTION_PLAY] = 2.0;
        out_play.type_logits[ACTION_USE_CONSUMABLE] = 0.0;

        let res_play = decode_policy_outputs(
            &out_play,
            &bundle,
            3,
            0.1,
            AdviseOptions { use_solvers: true, ..Default::default() },
        )
        .expect("decode play");
        assert_eq!(res_play.recommendations[0].action_type, ACTION_PLAY);
        assert!(
            !res_play.recommendations[0].positions.contains(&4),
            "shortcut_clear must hold Gold Card (slot 4), got {:?}",
            res_play.recommendations[0].positions
        );
    }

    #[test]
    fn phase3_two_hand_visible_lethal_finds_guaranteed_split() {
        // Requirement = 130, hands_left = 2, discards_left = 1.
        // Hand has Pair of Aces (10 + 11 + 11 = 32 * 2 = 64) and Pair of Kings (10 + 10 + 10 = 30 * 2 = 60) ->
        // Wait: Two Pair AAKK = (20 + 22 + 20) * 2 = 124 (not lethal in 1 hand!).
        // Even better: Pair of Aces + Pair of Kings + Pair of Queens:
        // Two Pair AAKK = 124, Pair of Queens = (10 + 20) * 2 = 60 -> 124 + 60 = 184 >= 150!
        // Whereas if you play 5 cards (AAKKQ), you only leave 1 Queen (High Card = 15) -> 124 + 15 = 139 < 150!
        // So 2-hand visible lethal MUST NOT dump the second Queen!
        let payload = json!({
            "schema": "public-state/v4",
            "phase": "Playing",
            "ante": 1,
            "round": 1,
            "stake": 1,
            "deck": "b_red",
            "blind": "bl_small",
            "blind_states": ["Current", "Upcoming", "Upcoming"],
            "chips": 0.0,
            "requirement": 150.0,
            "hands_left": 2,
            "discards_left": 1,
            "hands_played": 2,
            "discards_used": 0,
            "money": 4.0,
            "hand_limit": 8,
            "cards": [
                {"visible": true, "rank": "Ace", "suit": "Spades"},
                {"visible": true, "rank": "Ace", "suit": "Hearts"},
                {"visible": true, "rank": "King", "suit": "Clubs"},
                {"visible": true, "rank": "King", "suit": "Diamonds"},
                {"visible": true, "rank": "Queen", "suit": "Spades"},
                {"visible": true, "rank": "Queen", "suit": "Hearts"}
            ],
            "discarded": [],
            "deck_cards": [
                {"visible": true, "rank": "2", "suit": "Clubs"},
                {"visible": true, "rank": "3", "suit": "Diamonds"}
            ],
            "deck_count": 2,
            "opening": { "boss": "bl_hook", "small_tag": "tag_uncommon", "big_tag": "tag_rare" }
        });
        let bundle = build_from_public_json(&payload).expect("build bundle");
        let mut out = zero_policy_outputs();
        // Policy wants to Discard, risking bricking, when guaranteed 2-hand lethal exists!
        out.type_logits[ACTION_DISCARD] = 2.0;
        out.type_logits[ACTION_PLAY] = 0.0;

        let res = decode_policy_outputs(
            &out,
            &bundle,
            3,
            0.1,
            AdviseOptions {
                use_solvers: true,
                use_search: true,
                ..Default::default()
            },
        )
        .expect("decode phase3");
        assert_eq!(
            res.recommendations[0].action_type, ACTION_PLAY,
            "Phase 3 2-hand visible lethal should override risky Discard with guaranteed Play"
        );
        // Must play at most 4 cards (leaving a Pair for the second hand), never 5 cards.
        assert!(
            res.recommendations[0].positions.len() <= 4,
            "must leave a Pair for hand 2, played {:?}",
            res.recommendations[0].positions
        );
    }

    #[test]
    fn phase3_shop_value_reranking_respects_determinism_and_margin() {
        let payload = json!({
            "schema": "public-state/v4",
            "phase": "Shop",
            "ante": 1,
            "round": 1,
            "stake": 1,
            "deck": "b_red",
            "blind_states": ["Defeated", "Upcoming", "Upcoming"],
            "money": 10.0,
            "deck_count": 52,
            "shop_cards": [
                {"key": "j_joker", "cost": 2},
                {"key": "j_greedy_joker", "cost": 5}
            ],
            "shop_vouchers": [],
            "shop_boosters": [],
            "opening": { "boss": "bl_hook", "small_tag": "tag_uncommon", "big_tag": "tag_rare" }
        });
        let bundle = build_from_public_json(&payload).expect("build shop bundle");
        let mut out = zero_policy_outputs();
        // Policy slightly prefers Buy slot 0 (prob ~0.55) over Buy slot 1 / Next Round.
        out.type_logits[ACTION_BUY_SHOP] = 0.55f32.ln();
        out.type_logits[ACTION_NEXT_ROUND] = 0.45f32.ln();
        out.ptr_logits[3 * PTR_WIDTH] = 0.2;
        out.ptr_logits[3 * PTR_WIDTH + 1] = 0.0;

        // Mock value head strongly favors the child state after Next Round (which enters BlindSelect,
        // i.e. phase != Shop). Let's score calls in order:
        // cand 0 (Buy slot 0) -> 0.40, cand 1 (Buy slot 1) -> 0.85, cand 2 (Next Round) -> 0.30.
        let mut call_idx = 0usize;
        let mock_vals = [0.40f32, 0.85f32, 0.30f32];
        let mut eval_fn = |_t: &OnnxObsTensors| -> Result<f32, String> {
            let v = mock_vals.get(call_idx).copied().unwrap_or(0.0);
            call_idx += 1;
            Ok(v)
        };

        let res = decode_policy_outputs_with_value_eval(
            &out,
            &bundle,
            4,
            0.1,
            AdviseOptions {
                use_solvers: true,
                use_search: true,
                ..Default::default()
            },
            Some(&mut eval_fn),
        )
        .expect("decode shop rerank");

        assert_eq!(res.recommendations[0].action_type, ACTION_BUY_SHOP);
        assert_eq!(
            res.recommendations[0].slot,
            Some(1),
            "Shop 1-ply value reranking should promote slot 1 (val 0.85 > 0.40 + 0.03)"
        );

        // Verify granular 3C flag works without `use_search`, and 3A-only does not trigger 3C.
        let mut call_idx_3c = 0usize;
        let mut eval_fn_3c = |_t: &OnnxObsTensors| -> Result<f32, String> {
            let v = mock_vals.get(call_idx_3c).copied().unwrap_or(0.0);
            call_idx_3c += 1;
            Ok(v)
        };
        let res_3c = decode_policy_outputs_with_value_eval(
            &out,
            &bundle,
            4,
            0.1,
            AdviseOptions {
                use_solvers: true,
                use_search_shop_rerank: true,
                ..Default::default()
            },
            Some(&mut eval_fn_3c),
        )
        .expect("decode shop rerank 3c");
        assert_eq!(res_3c.recommendations[0].slot, Some(1));

        let mut call_idx_3a = 0usize;
        let mut eval_fn_3a = |_t: &OnnxObsTensors| -> Result<f32, String> {
            let v = mock_vals.get(call_idx_3a).copied().unwrap_or(0.0);
            call_idx_3a += 1;
            Ok(v)
        };
        let res_3a_only = decode_policy_outputs_with_value_eval(
            &out,
            &bundle,
            4,
            0.1,
            AdviseOptions {
                use_solvers: true,
                use_search_two_hand: true,
                ..Default::default()
            },
            Some(&mut eval_fn_3a),
        )
        .expect("decode shop rerank 3a only");
        assert_eq!(res_3a_only.recommendations[0].slot, Some(0));
        assert_eq!(call_idx_3a, 0, "3A-only must not invoke shop value-head eval");
    }

    #[test]
    fn advise_options_default_keeps_search_disabled() {
        let d = AdviseOptions::default();
        assert!(d.use_solvers);
        assert!(!d.use_search);
        assert!(!d.search_two_hand_enabled());
        assert!(!d.search_tactician_enabled());
        assert!(!d.search_shop_rerank_enabled());
    }
}
