//! Typed obs-v5 tensor representation and derived legality masks for SP320M ONNX.

use crate::core::{Masks, Obs};
use crate::spec::{
    CONS_X5, DECK_AUX, DECK_REMAINING, F_CARD, F_CE, F_CONS, F_JOKER, F_JOKER_X, F_SHOP, F_SHOP_X,
    F_SUB_PLAY, GLOBAL_IDS_LEN, GLOBAL_LEN, G_PV_LEN, G_R5_LEN, G_X_LEN, HAND_WINDOW, HAND_X5,
    JOK_X5, MAX_CONS, MAX_CONS_R5, MAX_DECK_MODS, MAX_HAND, MAX_HAND_R5, MAX_JOKERS,
    MAX_JOKERS_R5, MAX_PACK, MX5_CARD, MX5_CONS_SELL, MX5_CONS_USE, MX5_FORCED, MX5_JOKER_MOVE,
    MX5_JOKER_SELL, MX5_SHOP_BUY, N_ACTION_TYPES, N_SHOP, N_SUB, R5T_ROWS, VOUCH_X5, X5_ID_LEN,
    X5_LEN,
};
use crate::subsets;

/// Sorted list of all 25 active raw observation tensors consumed by SP320M (`obs-v5`).
/// Matches `scripts/export_onnx.py::OBS_KEYS` and the ONNX graph inputs.
pub const OBS_TENSOR_NAMES: [&str; 25] = [
    "consumables",
    "consumables_id",
    "deck_aux",
    "deck_mods",
    "deck_remaining",
    "g_pv",
    "g_r5",
    "g_x",
    "global",
    "global_ids",
    "hand",
    "jokers",
    "jokers_id",
    "jokers_x",
    "pack",
    "pack_effect",
    "pack_id",
    "pack_x",
    "shop",
    "shop_id",
    "shop_x",
    "sub_play",
    "tok_r5",
    "x5",
    "x5_id",
];

/// Action type indices matching `balatro-env` / SP320M (`crate::spec::A_*`).
pub const ACTION_SELECT_BLIND: usize = crate::spec::A_SELECT_BLIND;
pub const ACTION_SKIP_BLIND: usize = crate::spec::A_SKIP_BLIND;
pub const ACTION_PLAY: usize = crate::spec::A_PLAY;
pub const ACTION_DISCARD: usize = crate::spec::A_DISCARD;
pub const ACTION_SELL_JOKER: usize = crate::spec::A_SELL_JOKER;
pub const ACTION_SELL_CONSUMABLE: usize = crate::spec::A_SELL_CONSUMABLE;
pub const ACTION_USE_CONSUMABLE: usize = crate::spec::A_USE_CONSUMABLE;
pub const ACTION_MOVE_JOKER: usize = crate::spec::A_MOVE_JOKER;
pub const ACTION_BUY_SHOP: usize = crate::spec::A_BUY;
pub const ACTION_BUY_AND_USE: usize = crate::spec::A_BUY_AND_USE;
pub const ACTION_REROLL_SHOP: usize = crate::spec::A_REROLL;
pub const ACTION_OPEN_PACK: usize = crate::spec::A_OPEN_PACK;
pub const ACTION_PICK_PACK: usize = crate::spec::A_PICK_PACK_CARD;
pub const ACTION_SKIP_PACK: usize = crate::spec::A_SKIP_PACK;
pub const ACTION_CASH_OUT: usize = crate::spec::A_CASH_OUT;
pub const ACTION_NEXT_ROUND: usize = crate::spec::A_END_SHOP;
pub const ACTION_REROLL_BOSS: usize = crate::spec::A_REROLL_BOSS;
pub const ACTION_REACH: usize = crate::spec::A_REACH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TensorDtype {
    F32,
    I64,
}

impl TensorDtype {
    pub fn as_onnx_str(self) -> &'static str {
        match self {
            TensorDtype::F32 => "tensor(float)",
            TensorDtype::I64 => "tensor(int64)",
        }
    }
}

/// Owned tensor payload with shape and exact ONNX element type (`f32` or `i64`).
#[derive(Clone, Debug, PartialEq)]
pub enum TensorData {
    F32 { shape: Vec<usize>, data: Vec<f32> },
    I64 { shape: Vec<usize>, data: Vec<i64> },
}

impl TensorData {
    pub fn dtype(&self) -> TensorDtype {
        match self {
            TensorData::F32 { .. } => TensorDtype::F32,
            TensorData::I64 { .. } => TensorDtype::I64,
        }
    }

    pub fn shape(&self) -> &[usize] {
        match self {
            TensorData::F32 { shape, .. } | TensorData::I64 { shape, .. } => shape,
        }
    }

    pub fn len(&self) -> usize {
        match self {
            TensorData::F32 { data, .. } => data.len(),
            TensorData::I64 { data, .. } => data.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn with_batch1(self) -> Self {
        match self {
            TensorData::F32 { shape, data } => {
                let mut batched = Vec::with_capacity(shape.len() + 1);
                batched.push(1);
                batched.extend_from_slice(&shape);
                TensorData::F32 {
                    shape: batched,
                    data,
                }
            }
            TensorData::I64 { shape, data } => {
                let mut batched = Vec::with_capacity(shape.len() + 1);
                batched.push(1);
                batched.extend_from_slice(&shape);
                TensorData::I64 {
                    shape: batched,
                    data,
                }
            }
        }
    }
}

/// Exact 25 named obs-v5 tensors consumed by `balatro-coach-SP320M.onnx`.
#[derive(Clone, Debug)]
pub struct OnnxObsTensors {
    pub consumables: Vec<f32>,    // [4, 9]
    pub consumables_id: Vec<i64>, // [4]
    pub deck_aux: Vec<f32>,       // [19]
    pub deck_mods: Vec<f32>,      // [40, 26]
    pub deck_remaining: Vec<f32>, // [52]
    pub g_pv: Vec<f32>,           // [24]
    pub g_r5: Vec<f32>,           // [135]
    pub g_x: Vec<f32>,            // [40]
    pub global: Vec<f32>,         // [359]
    pub global_ids: Vec<i64>,     // [4]
    pub hand: Vec<f32>,           // [16, 26]
    pub jokers: Vec<f32>,         // [10, 16]
    pub jokers_id: Vec<i64>,      // [10]
    pub jokers_x: Vec<f32>,       // [10, 8]
    pub pack: Vec<f32>,           // [5, 26]
    pub pack_effect: Vec<f32>,    // [5, 6]
    pub pack_id: Vec<i64>,        // [5]
    pub pack_x: Vec<f32>,         // [5, 4]
    pub shop: Vec<f32>,           // [9, 14]
    pub shop_id: Vec<i64>,        // [9]
    pub shop_x: Vec<f32>,         // [9, 4]
    pub sub_play: Vec<f32>,       // [637, 12]
    pub tok_r5: Vec<f32>,         // [81, 26]
    pub x5: Vec<f32>,             // [952]
    pub x5_id: Vec<i64>,          // [32]
}

impl From<Obs> for OnnxObsTensors {
    fn from(o: Obs) -> Self {
        Self {
            consumables: o.consumables,
            consumables_id: o.consumables_id,
            deck_aux: o.deck_aux,
            deck_mods: o.deck_mods,
            deck_remaining: o.deck_remaining,
            g_pv: o.g_pv,
            g_r5: o.g_r5,
            g_x: o.g_x,
            global: o.global,
            global_ids: o.global_ids,
            hand: o.hand,
            jokers: o.jokers,
            jokers_id: o.jokers_id,
            jokers_x: o.jokers_x,
            pack: o.pack,
            pack_effect: o.pack_effect,
            pack_id: o.pack_id,
            pack_x: o.pack_x,
            shop: o.shop,
            shop_id: o.shop_id,
            shop_x: o.shop_x,
            sub_play: o.sub_play,
            tok_r5: o.tok_r5,
            x5: o.x5,
            x5_id: o.x5_id,
        }
    }
}

impl OnnxObsTensors {
    /// Return all 25 unbatched tensors in canonical sorted order (`OBS_TENSOR_NAMES`).
    pub fn named_tensors(&self) -> Vec<(&'static str, TensorData)> {
        vec![
            (
                "consumables",
                TensorData::F32 {
                    shape: vec![MAX_CONS, F_CONS],
                    data: self.consumables.clone(),
                },
            ),
            (
                "consumables_id",
                TensorData::I64 {
                    shape: vec![MAX_CONS],
                    data: self.consumables_id.clone(),
                },
            ),
            (
                "deck_aux",
                TensorData::F32 {
                    shape: vec![DECK_AUX],
                    data: self.deck_aux.clone(),
                },
            ),
            (
                "deck_mods",
                TensorData::F32 {
                    shape: vec![MAX_DECK_MODS, F_CARD],
                    data: self.deck_mods.clone(),
                },
            ),
            (
                "deck_remaining",
                TensorData::F32 {
                    shape: vec![DECK_REMAINING],
                    data: self.deck_remaining.clone(),
                },
            ),
            (
                "g_pv",
                TensorData::F32 {
                    shape: vec![G_PV_LEN],
                    data: self.g_pv.clone(),
                },
            ),
            (
                "g_r5",
                TensorData::F32 {
                    shape: vec![G_R5_LEN],
                    data: self.g_r5.clone(),
                },
            ),
            (
                "g_x",
                TensorData::F32 {
                    shape: vec![G_X_LEN],
                    data: self.g_x.clone(),
                },
            ),
            (
                "global",
                TensorData::F32 {
                    shape: vec![GLOBAL_LEN],
                    data: self.global.clone(),
                },
            ),
            (
                "global_ids",
                TensorData::I64 {
                    shape: vec![GLOBAL_IDS_LEN],
                    data: self.global_ids.clone(),
                },
            ),
            (
                "hand",
                TensorData::F32 {
                    shape: vec![MAX_HAND, F_CARD],
                    data: self.hand.clone(),
                },
            ),
            (
                "jokers",
                TensorData::F32 {
                    shape: vec![MAX_JOKERS, F_JOKER],
                    data: self.jokers.clone(),
                },
            ),
            (
                "jokers_id",
                TensorData::I64 {
                    shape: vec![MAX_JOKERS],
                    data: self.jokers_id.clone(),
                },
            ),
            (
                "jokers_x",
                TensorData::F32 {
                    shape: vec![MAX_JOKERS, F_JOKER_X],
                    data: self.jokers_x.clone(),
                },
            ),
            (
                "pack",
                TensorData::F32 {
                    shape: vec![MAX_PACK, F_CARD],
                    data: self.pack.clone(),
                },
            ),
            (
                "pack_effect",
                TensorData::F32 {
                    shape: vec![MAX_PACK, F_CE],
                    data: self.pack_effect.clone(),
                },
            ),
            (
                "pack_id",
                TensorData::I64 {
                    shape: vec![MAX_PACK],
                    data: self.pack_id.clone(),
                },
            ),
            (
                "pack_x",
                TensorData::F32 {
                    shape: vec![MAX_PACK, F_SHOP_X],
                    data: self.pack_x.clone(),
                },
            ),
            (
                "shop",
                TensorData::F32 {
                    shape: vec![N_SHOP, F_SHOP],
                    data: self.shop.clone(),
                },
            ),
            (
                "shop_id",
                TensorData::I64 {
                    shape: vec![N_SHOP],
                    data: self.shop_id.clone(),
                },
            ),
            (
                "shop_x",
                TensorData::F32 {
                    shape: vec![N_SHOP, F_SHOP_X],
                    data: self.shop_x.clone(),
                },
            ),
            (
                "sub_play",
                TensorData::F32 {
                    shape: vec![N_SUB, F_SUB_PLAY],
                    data: self.sub_play.clone(),
                },
            ),
            (
                "tok_r5",
                TensorData::F32 {
                    shape: vec![R5T_ROWS, F_CARD],
                    data: self.tok_r5.clone(),
                },
            ),
            (
                "x5",
                TensorData::F32 {
                    shape: vec![X5_LEN],
                    data: self.x5.clone(),
                },
            ),
            (
                "x5_id",
                TensorData::I64 {
                    shape: vec![X5_ID_LEN],
                    data: self.x5_id.clone(),
                },
            ),
        ]
    }

    /// Return all 25 tensors with a leading batch dimension of 1 (`[1, ...]`) for ONNX Runtime.
    pub fn onnx_inputs_batch1(&self) -> Vec<(&'static str, TensorData)> {
        self.named_tensors()
            .into_iter()
            .map(|(name, t)| (name, t.with_batch1()))
            .collect()
    }

    /// Verify every float tensor contains only finite values and every tensor matches its shape product.
    pub fn validate_finite(&self) -> Result<(), String> {
        for (name, tensor) in self.named_tensors() {
            let expected_len: usize = tensor.shape().iter().product();
            if tensor.len() != expected_len {
                return Err(format!(
                    "tensor {name} length {} does not match shape {:?} (expected {expected_len})",
                    tensor.len(),
                    tensor.shape()
                ));
            }
            if let TensorData::F32 { data, .. } = tensor {
                if let Some((idx, v)) = data.iter().enumerate().find(|(_, v)| !v.is_finite()) {
                    return Err(format!("tensor {name}[{idx}] is non-finite ({v})"));
                }
            }
        }
        Ok(())
    }
}

/// Legality masks for the current observation, including derived 637-subset `play_mask` and `discard_mask`.
#[derive(Clone, Debug)]
pub struct CoachMasks {
    /// Action-type legality mask (length 19).
    pub type_mask: [bool; N_ACTION_TYPES],
    /// Legal 637-subset play mask (matching `policy._subset_masks_static`).
    pub play_mask: Vec<bool>,
    /// Legal 637-subset discard mask (matching `policy._subset_masks_static`).
    pub discard_mask: Vec<bool>,
    /// Build-goal subset filter (all `true` when no build goal is active).
    pub play_sub_mask: Vec<bool>,
    pub card_mask: [bool; MAX_HAND],
    pub card_forced_mask: [bool; MAX_HAND],
    pub joker_mask: [bool; MAX_JOKERS],
    pub joker_move_mask: [bool; MAX_JOKERS],
    pub consumable_sell_mask: [bool; MAX_CONS],
    pub consumable_use_mask: [bool; MAX_CONS],
    pub shop_mask: [bool; N_SHOP],
    pub shop_buy_and_use_mask: [bool; N_SHOP],
    pub pack_open_mask: [bool; 2],
    pub pack_mask: [bool; MAX_PACK],
    pub select_bounds: [[i32; 2]; 2],
    pub use_target_bounds: [[i32; 2]; MAX_CONS],
    pub mask_x5: Vec<bool>,
    pub use_target_bounds_x5: [[i32; 2]; CONS_X5],
}

impl From<&Masks> for CoachMasks {
    fn from(m: &Masks) -> Self {
        let mut ps_u8 = vec![0u8; N_SUB];
        m.build.write_into(&mut ps_u8);
        let play_sub_mask: Vec<bool> = ps_u8.into_iter().map(|x| x != 0).collect();

        // Check if any forced card lies outside the 10-slot subset window (base or x5 overflow).
        let forced_outside_window = m.card_forced[HAND_WINDOW..].iter().any(|&f| f)
            || m.card_forced_x.iter().any(|&f| f);

        let table = subsets::table();
        let mut play_mask = vec![false; N_SUB];
        let mut discard_mask = vec![false; N_SUB];

        if !forced_outside_window {
            let mut forced_window_mask: u32 = 0;
            for (slot, &forced) in m.card_forced[..HAND_WINDOW].iter().enumerate() {
                if forced {
                    forced_window_mask |= 1u32 << slot;
                }
            }
            let play_min = m.select_bounds[0][0];
            let play_max = m.select_bounds[0][1];
            let disc_min = m.select_bounds[1][0];
            let disc_max = m.select_bounds[1][1];

            for (i, sub) in table.iter().enumerate() {
                let slots = &sub.idx[..sub.len as usize];
                let all_legal = slots.iter().all(|&s| m.card[s as usize]);
                if !all_legal {
                    continue;
                }
                let sub_bits = sub.mask();
                if (sub_bits & forced_window_mask) != forced_window_mask {
                    continue;
                }
                let len = sub.len as i32;
                if len >= play_min && len <= play_max && play_sub_mask[i] {
                    play_mask[i] = true;
                }
                if len >= disc_min && len <= disc_max {
                    discard_mask[i] = true;
                }
            }
        }

        Self {
            type_mask: m.action_type,
            play_mask,
            discard_mask,
            play_sub_mask,
            card_mask: m.card,
            card_forced_mask: m.card_forced,
            joker_mask: m.joker_sell,
            joker_move_mask: m.joker_move,
            consumable_sell_mask: m.consumable_sell,
            consumable_use_mask: m.consumable_use,
            shop_mask: m.shop_buy,
            shop_buy_and_use_mask: m.shop_buy_and_use,
            pack_open_mask: m.pack_open,
            pack_mask: m.pack_pick,
            select_bounds: m.select_bounds,
            use_target_bounds: m.use_target_bounds,
            mask_x5: m.x5_vec(),
            use_target_bounds_x5: m.use_target_bounds_x,
        }
    }
}

impl CoachMasks {
    /// Action-type mask with `ACTION_PLAY` and `ACTION_DISCARD` gated by whether
    /// at least one 637-subset is legal (matching `export_onnx.py` and SP320M).
    pub fn effective_type_mask(&self) -> [bool; N_ACTION_TYPES] {
        let mut tm = self.type_mask;
        tm[ACTION_PLAY] &= self.play_mask.iter().any(|&v| v);
        tm[ACTION_DISCARD] &= self.discard_mask.iter().any(|&v| v);
        tm
    }

    /// Full obs-v5 hand card mask (`MAX_HAND + HAND_X5 = 32`).
    pub fn full_card_mask(&self) -> [bool; MAX_HAND_R5] {
        let mut out = [false; MAX_HAND_R5];
        out[..MAX_HAND].copy_from_slice(&self.card_mask);
        if self.mask_x5.len() >= MX5_CARD + HAND_X5 {
            out[MAX_HAND..].copy_from_slice(&self.mask_x5[MX5_CARD..MX5_CARD + HAND_X5]);
        }
        out
    }

    /// Full obs-v5 forced hand card mask (`MAX_HAND + HAND_X5 = 32`).
    pub fn full_card_forced_mask(&self) -> [bool; MAX_HAND_R5] {
        let mut out = [false; MAX_HAND_R5];
        out[..MAX_HAND].copy_from_slice(&self.card_forced_mask);
        if self.mask_x5.len() >= MX5_FORCED + HAND_X5 {
            out[MAX_HAND..].copy_from_slice(&self.mask_x5[MX5_FORCED..MX5_FORCED + HAND_X5]);
        }
        out
    }

    /// Full obs-v5 joker sell mask (`MAX_JOKERS + JOK_X5 = 24`).
    pub fn full_joker_mask(&self) -> [bool; MAX_JOKERS_R5] {
        let mut out = [false; MAX_JOKERS_R5];
        out[..MAX_JOKERS].copy_from_slice(&self.joker_mask);
        if self.mask_x5.len() >= MX5_JOKER_SELL + JOK_X5 {
            out[MAX_JOKERS..].copy_from_slice(&self.mask_x5[MX5_JOKER_SELL..MX5_JOKER_SELL + JOK_X5]);
        }
        out
    }

    /// Full obs-v5 joker move mask (`MAX_JOKERS + JOK_X5 = 24`).
    pub fn full_joker_move_mask(&self) -> [bool; MAX_JOKERS_R5] {
        let mut out = [false; MAX_JOKERS_R5];
        out[..MAX_JOKERS].copy_from_slice(&self.joker_move_mask);
        if self.mask_x5.len() >= MX5_JOKER_MOVE + JOK_X5 {
            out[MAX_JOKERS..].copy_from_slice(&self.mask_x5[MX5_JOKER_MOVE..MX5_JOKER_MOVE + JOK_X5]);
        }
        out
    }

    /// Full obs-v5 consumable sell mask (`MAX_CONS + CONS_X5 = 16`).
    pub fn full_consumable_sell_mask(&self) -> [bool; MAX_CONS_R5] {
        let mut out = [false; MAX_CONS_R5];
        out[..MAX_CONS].copy_from_slice(&self.consumable_sell_mask);
        if self.mask_x5.len() >= MX5_CONS_SELL + CONS_X5 {
            out[MAX_CONS..].copy_from_slice(&self.mask_x5[MX5_CONS_SELL..MX5_CONS_SELL + CONS_X5]);
        }
        out
    }

    /// Full obs-v5 consumable use mask (`MAX_CONS + CONS_X5 = 16`).
    pub fn full_consumable_use_mask(&self) -> [bool; MAX_CONS_R5] {
        let mut out = [false; MAX_CONS_R5];
        out[..MAX_CONS].copy_from_slice(&self.consumable_use_mask);
        if self.mask_x5.len() >= MX5_CONS_USE + CONS_X5 {
            out[MAX_CONS..].copy_from_slice(&self.mask_x5[MX5_CONS_USE..MX5_CONS_USE + CONS_X5]);
        }
        out
    }

    /// Full obs-v5 shop buy mask (`N_SHOP + VOUCH_X5 = 15`).
    pub fn full_shop_mask(&self) -> [bool; N_SHOP + VOUCH_X5] {
        let mut out = [false; N_SHOP + VOUCH_X5];
        out[..N_SHOP].copy_from_slice(&self.shop_mask);
        if self.mask_x5.len() >= MX5_SHOP_BUY + VOUCH_X5 {
            out[N_SHOP..].copy_from_slice(&self.mask_x5[MX5_SHOP_BUY..MX5_SHOP_BUY + VOUCH_X5]);
        }
        out
    }

    /// Target bounds for consumable `slot` across both base (`0..4`) and `x5` (`4..16`) slots.
    pub fn full_use_target_bounds(&self, slot: usize) -> [i32; 2] {
        if slot < MAX_CONS {
            self.use_target_bounds[slot]
        } else if slot < MAX_CONS_R5 {
            self.use_target_bounds_x5[slot - MAX_CONS]
        } else {
            [0, 0]
        }
    }
}
