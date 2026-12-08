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

pub fn detect_phase(payload: &serde_json::Value) -> Result<CoachPhase, String> {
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
    if payload.get("hand").is_some() || payload.get("blind").is_some() {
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

pub fn build_from_public_json(payload: &serde_json::Value) -> Result<CoachObsBundle, String> {
    let phase = detect_phase(payload)?;
    let config = EnvConfig {
        obs_version: 5,
        ..EnvConfig::default()
    };

    let env = match phase {
        CoachPhase::Playing => {
            let public: PublicPlaying = serde_json::from_value(payload.clone())
                .map_err(|e| format!("failed to parse PublicPlaying: {e}"))?;
            playing_observation(public, config)?
        }
        CoachPhase::Shop => {
            let public: PublicShop = serde_json::from_value(payload.clone())
                .map_err(|e| format!("failed to parse PublicShop: {e}"))?;
            shop_observation(public, config)?
        }
        CoachPhase::BlindSelect => {
            let public: PublicBlindSelect = serde_json::from_value(payload.clone())
                .map_err(|e| format!("failed to parse PublicBlindSelect: {e}"))?;
            blind_select_observation(public, config)?
        }
        CoachPhase::Pack => {
            let public: PublicPack = serde_json::from_value(payload.clone())
                .map_err(|e| format!("failed to parse PublicPack: {e}"))?;
            pack_observation(public, config)?
        }
    };

    let tensors = OnnxObsTensors::from(env.obs());
    let masks = CoachMasks::from(&env.masks());

    Ok(CoachObsBundle {
        phase,
        env,
        tensors,
        masks,
    })
}
