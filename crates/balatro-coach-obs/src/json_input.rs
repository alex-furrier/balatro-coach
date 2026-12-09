use serde_json::{json, Map, Value};

use crate::coach::{
    blind_select_observation, pack_observation, playing_observation, shop_observation,
    PublicBlindSelect, PublicPack, PublicPlaying, PublicShop,
};
use crate::core::{EnvConfig, EnvCore};
use crate::tensors::{CoachMasks, OnnxObsTensors};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoachPhase {
    Playing,
    Shop,
    BlindSelect,
    Pack,
}

pub struct CoachObsBundle {
    pub phase: CoachPhase,
    pub env: EnvCore,
    pub tensors: OnnxObsTensors,
    pub masks: CoachMasks,
}

fn parse_rank_str(s: &str) -> Option<i32> {
    match s.trim() {
        "A" | "Ace" | "14" => Some(14),
        "K" | "King" | "13" => Some(13),
        "Q" | "Queen" | "12" => Some(12),
        "J" | "Jack" | "11" => Some(11),
        "T" | "10" => Some(10),
        "9" => Some(9),
        "8" => Some(8),
        "7" => Some(7),
        "6" => Some(6),
        "5" => Some(5),
        "4" => Some(4),
        "3" => Some(3),
        "2" => Some(2),
        _ => None,
    }
}

fn parse_rank_value(v: &Value) -> Option<i32> {
    match v {
        Value::Number(n) => n.as_i64().and_then(|i| i32::try_from(i).ok()),
        Value::String(s) => parse_rank_str(s),
        _ => None,
    }
}

/// Normalize live `public-state/v4` JSON emitted by `mod/BalatroCoach/public.lua`
/// into the flat `Public*` struct format while staying backwards-compatible with
/// already-normalized flat struct JSON.
pub fn normalize_public_payload(payload: &Value) -> Value {
    let Some(src) = payload.as_object() else {
        return payload.clone();
    };
    let mut obj: Map<String, Value> = src.clone();

    // 1. Flatten `opening` fields (`boss`, `small_tag`, `big_tag`, `orbital_small`,
    //    `orbital_big`, `unlocked`, `discovered`) to top-level if not already set.
    if let Some(opening) = src.get("opening").and_then(Value::as_object) {
        const OPENING_KEYS: &[&str] = &[
            "boss",
            "small_tag",
            "big_tag",
            "orbital_small",
            "orbital_big",
            "unlocked",
            "discovered",
        ];
        for &key in OPENING_KEYS {
            let missing_or_null = obj.get(key).is_none_or(Value::is_null);
            if missing_or_null {
                if let Some(val) = opening.get(key).filter(|v| !v.is_null()) {
                    obj.insert(key.to_owned(), val.clone());
                }
            }
        }
    }

    // 2. Convert `levels` map (`{ "Pair": { ... }, ... }`) to `hand_levels` array.
    let missing_hand_levels = obj.get("hand_levels").is_none_or(Value::is_null);
    if missing_hand_levels {
        if let Some(levels) = src.get("levels").and_then(Value::as_object) {
            let mut hand_levels = Vec::with_capacity(levels.len());
            for (name, val) in levels {
                if let Some(entry_map) = val.as_object() {
                    let mut entry = entry_map.clone();
                    entry.insert("name".to_owned(), Value::String(name.clone()));
                    hand_levels.push(Value::Object(entry));
                }
            }
            obj.insert("hand_levels".to_owned(), Value::Array(hand_levels));
        }
    }

    // 3. Convert `idol_card` object `{"rank": "10", "suit": "Hearts"}` (or tuple with
    //    string rank) into `[rank_i32, suit_string]`.
    if let Some(idol) = obj.get("idol_card").cloned() {
        match idol {
            Value::Object(m) => {
                let rank = m
                    .get("rank")
                    .or_else(|| m.get("id"))
                    .and_then(parse_rank_value);
                let suit = m.get("suit").and_then(Value::as_str);
                if let (Some(r), Some(s)) = (rank, suit) {
                    obj.insert("idol_card".to_owned(), json!([r, s]));
                }
            }
            Value::Array(arr) if arr.len() == 2 => {
                if let (Some(r), Some(s)) = (parse_rank_value(&arr[0]), arr[1].as_str()) {
                    obj.insert("idol_card".to_owned(), json!([r, s]));
                }
            }
            _ => {}
        }
    }

    // 4. Convert string `mail_rank` (e.g. `"Queen"`) to `i32` (`2..=14`).
    if let Some(mail) = obj.get("mail_rank").cloned() {
        if let Value::String(s) = mail {
            if let Some(r) = parse_rank_str(&s) {
                obj.insert("mail_rank".to_owned(), json!(r));
            }
        }
    }

    // 5. Map `cards` -> `hand` when `hand` is absent or null (Playing phase in public.lua).
    if obj.get("hand").is_none_or(Value::is_null) {
        if let Some(cards) = src.get("cards").filter(|v| v.is_array()) {
            obj.insert("hand".to_owned(), cards.clone());
        }
    }

    // 6. Normalize playing-card `rank` -> `id` in `shop_cards` and `pack_cards`
    //    when `id` is absent or null.
    for field in ["shop_cards", "pack_cards"] {
        if let Some(Value::Array(items)) = obj.get_mut(field) {
            for item in items.iter_mut() {
                if let Some(m) = item.as_object_mut() {
                    if m.get("id").is_none_or(Value::is_null) {
                        if let Some(r) = m.get("rank").and_then(parse_rank_value) {
                            m.insert("id".to_owned(), json!(r));
                        }
                    }
                }
            }
        }
    }

    Value::Object(obj)
}

pub fn detect_phase(payload: &Value) -> Result<CoachPhase, String> {
    if let Some(phase) = payload.get("phase").and_then(|v| v.as_str()) {
        return match phase.trim().to_ascii_lowercase().as_str() {
            "playing" | "selecting_hand" | "hand" => Ok(CoachPhase::Playing),
            "shop" => Ok(CoachPhase::Shop),
            "blind_select" | "blindselect" | "blind" => Ok(CoachPhase::BlindSelect),
            "pack" | "booster" | "pack_open" => Ok(CoachPhase::Pack),
            other => Err(format!("unsupported phase: {other}")),
        };
    }

    if payload.get("pack_key").is_some() || payload.get("pack_cards").is_some() {
        return Ok(CoachPhase::Pack);
    }
    if payload.get("shop_cards").is_some()
        || payload.get("shop_vouchers").is_some()
        || payload.get("shop_boosters").is_some()
    {
        return Ok(CoachPhase::Shop);
    }
    if payload.get("hand").is_some()
        || payload.get("cards").is_some()
        || payload.get("blind").is_some()
    {
        return Ok(CoachPhase::Playing);
    }
    if payload
        .get("blind_states")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| arr.iter().any(|s| s.as_str() == Some("Select")))
    {
        return Ok(CoachPhase::BlindSelect);
    }

    Err("unable to detect coach phase from payload".into())
}

pub fn build_from_public_json(payload: &Value) -> Result<CoachObsBundle, String> {
    build_from_public_json_with_joker_moves(payload, 0)
}

pub fn build_from_public_json_with_joker_moves(
    payload: &Value,
    joker_moves: u32,
) -> Result<CoachObsBundle, String> {
    let normalized = normalize_public_payload(payload);
    let phase = detect_phase(&normalized)?;
    let config = EnvConfig::default().with_obs_version(5);

    let mut env = match phase {
        CoachPhase::Playing => {
            let public: PublicPlaying = serde_json::from_value(normalized)
                .map_err(|e| format!("failed to parse PublicPlaying: {e}"))?;
            playing_observation(public, config)?
        }
        CoachPhase::Shop => {
            let public: PublicShop = serde_json::from_value(normalized)
                .map_err(|e| format!("failed to parse PublicShop: {e}"))?;
            shop_observation(public, config)?
        }
        CoachPhase::BlindSelect => {
            let public: PublicBlindSelect = serde_json::from_value(normalized)
                .map_err(|e| format!("failed to parse PublicBlindSelect: {e}"))?;
            blind_select_observation(public, config)?
        }
        CoachPhase::Pack => {
            let public: PublicPack = serde_json::from_value(normalized)
                .map_err(|e| format!("failed to parse PublicPack: {e}"))?;
            pack_observation(public, config)?
        }
    };

    env.joker_moves = joker_moves;
    let tensors = OnnxObsTensors::from(env.obs());
    let masks = CoachMasks::from(&env.obs_masks());

    Ok(CoachObsBundle {
        phase,
        env,
        tensors,
        masks,
    })
}
