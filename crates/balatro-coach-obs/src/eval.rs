//! Hand evaluation and luck-free play scoring previews for the coach advisor and `why` engine.

use balatro_engine::hand_eval::{evaluate_poker_hand, HandType};
use balatro_engine::preview::{PlayPreview, PreviewMode};

use crate::core::EnvCore;
use crate::subsets;
use crate::tensors::CoachMasks;

/// Result of evaluating a set of hand card positions as a poker hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandEvalSummary {
    pub hand_type: HandType,
    pub hand_name: &'static str,
    /// Indices into the submitted `positions` slice that score (including Stone cards when Splash isn't active).
    pub scoring_indices: Vec<usize>,
    /// Real hand positions that score.
    pub scoring_positions: Vec<usize>,
}

/// Luck-free scoring preview of a candidate play.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayScorePreview {
    /// Subset index in the 637-row policy table (if this play corresponds to a window subset).
    pub subset_index: Option<usize>,
    /// Real hand positions (0-indexed into `game.hand`).
    pub positions: Vec<usize>,
    pub valid: bool,
    pub hand_type: HandType,
    pub hand_name: &'static str,
    pub chips: f64,
    pub mult: f64,
    pub score: f64,
    pub dollars: f64,
    pub debuffed_hand: bool,
    pub clears_blind: bool,
    pub luck_dependent: bool,
    pub pre_scoring_random: bool,
    pub played_face_down: bool,
    pub held_hidden_matters: bool,
}

impl PlayScorePreview {
    fn from_engine(
        subset_index: Option<usize>,
        positions: Vec<usize>,
        preview: PlayPreview,
    ) -> Self {
        Self {
            subset_index,
            positions,
            valid: preview.valid,
            hand_type: preview.hand,
            hand_name: preview.hand.name(),
            chips: preview.chips,
            mult: preview.mult,
            score: preview.score,
            dollars: preview.dollars,
            debuffed_hand: preview.debuffed_hand,
            clears_blind: preview.clears_blind,
            luck_dependent: preview.luck_dependent,
            pre_scoring_random: preview.pre_scoring_random,
            played_face_down: preview.played_face_down,
            held_hidden_matters: preview.held_hidden_matters,
        }
    }
}

/// Evaluate the poker hand for the given real hand positions under the current game's joker rules.
pub fn eval_hand(env: &EnvCore, positions: &[usize]) -> Result<HandEvalSummary, String> {
    if positions.is_empty() || positions.len() > 5 {
        return Err(format!(
            "hand evaluation requires 1..=5 positions, got {}",
            positions.len()
        ));
    }
    let g = &env.game;
    let mut cards = Vec::with_capacity(positions.len());
    for &pos in positions {
        let card = g.hand.get(pos).ok_or_else(|| {
            format!(
                "hand position {pos} out of bounds (hand length {})",
                g.hand.len()
            )
        })?;
        cards.push(card.clone());
    }

    let ctx = g.eval_ctx();
    let splash = g.has_joker("j_splash");

    let results = evaluate_poker_hand(&cards, ctx);
    let hand_type = results
        .top
        .ok_or_else(|| "no poker hand evaluated".to_string())?;
    let mut scoring_indices: Vec<usize> = if splash {
        (0..cards.len()).collect()
    } else {
        let mut idxs: Vec<usize> = results
            .groups(hand_type)
            .first()
            .cloned()
            .unwrap_or_default();
        for (i, c) in cards.iter().enumerate() {
            if c.is_stone() && !idxs.contains(&i) {
                idxs.push(i);
            }
        }
        idxs.sort_unstable();
        idxs
    };
    scoring_indices.dedup();
    let scoring_positions = scoring_indices.iter().map(|&i| positions[i]).collect();

    Ok(HandEvalSummary {
        hand_type,
        hand_name: hand_type.name(),
        scoring_indices,
        scoring_positions,
    })
}

/// Compute the luck-free exact scoring preview for playing `positions` (0-indexed into `game.hand`).
pub fn score_play(env: &EnvCore, positions: &[usize]) -> Result<PlayScorePreview, String> {
    if positions.is_empty() || positions.len() > 5 {
        return Err(format!(
            "score_play requires 1..=5 positions, got {}",
            positions.len()
        ));
    }
    for &pos in positions {
        if pos >= env.game.hand.len() {
            return Err(format!(
                "hand position {pos} out of bounds (hand length {})",
                env.game.hand.len()
            ));
        }
    }
    let preview = env.game.preview_play(positions, PreviewMode::LuckFree);
    Ok(PlayScorePreview::from_engine(
        None,
        positions.to_vec(),
        preview,
    ))
}

/// Compute luck-free scoring previews for every legal play subset in the current Playing hand.
///
/// Window slots in the 637-row subset table are mapped back to real hand positions through
/// `env.hand_perm()`.
pub fn preview_plays(env: &EnvCore, masks: &CoachMasks) -> Vec<PlayScorePreview> {
    let table = subsets::table();
    let perm = env.hand_perm();
    let mut out = Vec::new();
    for (sub_idx, &legal) in masks.play_mask.iter().enumerate() {
        if !legal {
            continue;
        }
        let sub = &table[sub_idx];
        let mut positions: Vec<usize> = Vec::with_capacity(sub.len as usize);
        let mut ok = true;
        for &slot in &sub.idx[..sub.len as usize] {
            let real_pos = perm.map(slot as usize);
            if real_pos >= env.game.hand.len() {
                ok = false;
                break;
            }
            positions.push(real_pos);
        }
        if !ok {
            continue;
        }
        positions.sort_unstable();
        let preview = env.game.preview_play(&positions, PreviewMode::LuckFree);
        out.push(PlayScorePreview::from_engine(
            Some(sub_idx),
            positions,
            preview,
        ));
    }
    out
}
