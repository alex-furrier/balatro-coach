//! Formats `AdviceResult` + `public_hand.json` + `why` into `policy_hint.json`
//! matching `mod/BalatroCoach/{main,view,exec}.lua`, with atomic file writing.

use std::fs;
use std::path::Path;

use balatro_coach_obs::spec::{SHOP_EXTRA_VOUCHER_ROW0, SHOP_VOUCHER_ROW};
use serde_json::{json, Map, Value};

use crate::advisor::{AdviceResult, Recommendation};
use crate::why::{cash_out_why, explain, sanitize_ascii};

pub fn is_round_eval(payload: &Value) -> bool {
    let field = payload.get("phase").or_else(|| payload.get("state")).and_then(Value::as_str);
    matches!(
        field.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("round_eval" | "roundeval" | "cash_out" | "cashout")
    )
}

pub fn format_cash_out(raw_request: &str, payload: &Value) -> Value {
    let w = cash_out_why();
    let choice = json!({
        "action": "Cash Out",
        "kind": "cash_out",
        "label": "Cash Out",
        "policy_probability": 1.0,
        "prob": 1.0,
        "why": w.why,
        "tldr": w.tldr,
    });
    let mut root = json!({
        "schema": "policy-hint/v1",
        "status": "ok",
        "scope": "round-eval",
        "phase": "RoundEval",
        "request": raw_request,
        "value": 0.0,
        "latency_ms": 0.0,
        "why": w.why,
        "tldr": w.tldr,
        "top_move": choice,
        "choices": [choice],
    });
    copy_snapshot_id(&mut root, payload);
    root
}

pub fn format_unsupported(raw_request: &str, payload: &Value, reason: &str) -> Value {
    let mut root = json!({
        "schema": "policy-hint/v1",
        "status": "unsupported",
        "phase": payload.get("phase").and_then(Value::as_str).unwrap_or("Unknown"),
        "reason": sanitize_ascii(reason),
        "request": raw_request,
    });
    copy_snapshot_id(&mut root, payload);
    root
}

pub fn format_advice(advice: &AdviceResult, payload: &Value, raw_request: &str) -> Value {
    let scope = match advice.phase.as_str() {
        "Playing" => "playing",
        "Shop" => "shop",
        "BlindSelect" => "blind-select",
        "Pack" => "pack",
        _ => "round-eval",
    };
    let choices: Vec<Value> = advice.recommendations.iter().map(|r| format_choice(&advice.phase, r, payload)).collect();
    let top = choices.first().cloned().unwrap_or(Value::Null);
    let top_why = top.get("why").and_then(Value::as_str).unwrap_or("").to_string();
    let top_tldr = top.get("tldr").and_then(Value::as_str).unwrap_or("").to_string();
    let mut root = json!({
        "schema": "policy-hint/v1",
        "status": "ok",
        "scope": scope,
        "phase": advice.phase,
        "request": raw_request,
        "value": advice.value,
        "latency_ms": advice.latency_ms,
        "why": top_why,
        "tldr": top_tldr,
        "top_move": top,
        "choices": choices,
    });
    copy_snapshot_id(&mut root, payload);
    root
}

pub fn write_hint_atomic(dir: &Path, hint: &Value) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join("policy_hint.json.tmp");
    let dst = dir.join("policy_hint.json");
    let bytes = serde_json::to_vec(hint).map_err(std::io::Error::other)?;
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, &dst)?;
    Ok(())
}

fn format_choice(phase: &str, rec: &Recommendation, p: &Value) -> Value {
    let (action, label, lua_slot, item_key, cost, sell_val) = resolve_action(rec, p);
    let w = explain(phase, rec, p, &label, cost, sell_val);
    let mut m = Map::new();
    m.insert("action".into(), json!(action));
    m.insert("kind".into(), json!(rec.kind));
    m.insert("label".into(), json!(sanitize_ascii(&label)));
    m.insert("policy_probability".into(), json!(rec.prob));
    m.insert("prob".into(), json!(rec.prob));
    m.insert("why".into(), json!(w.why));
    m.insert("tldr".into(), json!(w.tldr));
    if !rec.positions.is_empty() {
        let slots: Vec<usize> = rec.positions.iter().map(|&i| i + 1).collect();
        m.insert("slots".into(), json!(slots));
    }
    if let Some(s) = lua_slot {
        m.insert("slot".into(), json!(s));
    }
    if let Some(k) = item_key {
        m.insert("item_key".into(), json!(k));
    }
    if !rec.targets.is_empty() {
        let t: Vec<usize> = rec.targets.iter().map(|&i| i + 1).collect();
        m.insert("target_slots".into(), json!(t));
    }
    if let Some(c) = cost {
        m.insert("cost".into(), json!(c));
    }
    if let Some(v) = sell_val {
        m.insert("sell_value".into(), json!(v));
    }
    if rec.kind == "play" {
        if let (Some(hand), Some(pts)) = (&rec.hand_name, rec.expected_chips) {
            m.insert("preview".into(), json!({ "hand": hand, "luck_free_points": pts.round() }));
        }
    }
    Value::Object(m)
}

fn resolve_action(rec: &Recommendation, p: &Value) -> (&'static str, String, Option<usize>, Option<String>, Option<i64>, Option<i64>) {
    let slot = rec.slot.unwrap_or(0);
    match rec.kind.as_str() {
        "play" => ("Play", rec.hand_name.clone().unwrap_or_else(|| "Play cards".into()), None, None, None, None),
        "discard" => ("Discard", format!("Discard {} cards", rec.positions.len()), None, None, None, None),
        "buy_shop" => {
            let cards = p.get("shop_cards").and_then(Value::as_array);
            let n_cards = cards.map_or(0, Vec::len);
            if slot < n_cards {
                let (name, key, cost, _) = item_info(cards.and_then(|a| a.get(slot)), "Shop Card");
                ("Buy", format!("Buy {name}"), Some(slot + 1), key, cost, None)
            } else {
                let vi = if slot == SHOP_VOUCHER_ROW { 0 } else { 1 + slot.saturating_sub(SHOP_EXTRA_VOUCHER_ROW0) };
                let (name, key, cost, _) = item_info(arr_get(p, "shop_vouchers", vi), "Voucher");
                ("Buy Voucher", format!("Buy Voucher: {name}"), Some(vi + 1), key, cost, None)
            }
        }
        "buy_and_use" => {
            let (name, key, cost, _) = item_info(arr_get(p, "shop_cards", slot), "Consumable");
            ("Buy & Use", format!("Buy & Use {name}"), Some(slot + 1), key, cost, None)
        }
        "open_pack" => {
            let (name, key, cost, _) = item_info(arr_get(p, "shop_boosters", slot), "Pack");
            ("Open Pack", format!("Open {name}"), Some(slot + 1), key, cost, None)
        }
        "reroll_shop" => ("Reroll", "Reroll".into(), None, None, p.get("reroll_cost").and_then(Value::as_i64).or(Some(5)), None),
        "next_round" => ("Next Round", "Next Round".into(), None, None, None, None),
        "select_blind" => ("Select Blind", format!("Select {} Blind", active_blind(p)), None, None, None, None),
        "skip_blind" => ("Skip Blind", format!("Skip for {}", active_tag(p)), None, None, None, None),
        "reroll_boss" => ("Reroll Boss", "Reroll Boss".into(), None, None, Some(10), None),
        "pick_pack" => {
            let (name, key, _, _) = item_info(arr_get(p, "pack_cards", slot), "Pack Card");
            ("Pick Pack", format!("Pick {name}"), Some(slot + 1), key, None, None)
        }
        "skip_pack" => ("Skip Pack", "Skip Pack".into(), None, None, None, None),
        "use_consumable" => {
            let (name, key, _, _) = item_info(arr_get(p, "consumables", slot), "Consumable");
            ("Use Consumable", format!("Use {name}"), Some(slot + 1), key, None, None)
        }
        "sell_joker" => {
            let (name, key, _, sv) = item_info(arr_get(p, "jokers", slot), "Joker");
            ("Sell Joker", format!("Sell {name}"), Some(slot + 1), key, None, sv)
        }
        "sell_consumable" => {
            let (name, key, _, sv) = item_info(arr_get(p, "consumables", slot), "Consumable");
            ("Sell Consumable", format!("Sell {name}"), Some(slot + 1), key, None, sv)
        }
        "cash_out" => ("Cash Out", "Cash Out".into(), None, None, None, None),
        "move_joker" => ("Move Joker", format!("Move Joker #{}", slot + 1), Some(slot + 1), None, None, None),
        _ => ("Wait", rec.kind.clone(), None, None, None, None),
    }
}

fn arr_get<'a>(p: &'a Value, field: &str, idx: usize) -> Option<&'a Value> {
    p.get(field).and_then(Value::as_array).and_then(|a| a.get(idx))
}

fn item_info(v: Option<&Value>, fallback: &str) -> (String, Option<String>, Option<i64>, Option<i64>) {
    let Some(obj) = v else { return (fallback.into(), None, None, None) };
    let key = obj.get("key").and_then(Value::as_str).map(String::from);
    let name = obj.get("name").and_then(Value::as_str).map(String::from)
        .or_else(|| key.as_deref().map(pretty_key))
        .unwrap_or_else(|| fallback.into());
    let cost = obj.get("cost").and_then(Value::as_i64);
    let sv = obj.get("sell_value").and_then(Value::as_i64).or_else(|| obj.get("sell_cost").and_then(Value::as_i64));
    (name, key, cost, sv)
}

fn pretty_key(k: &str) -> String {
    let trimmed = k.strip_prefix("j_").or_else(|| k.strip_prefix("v_"))
        .or_else(|| k.strip_prefix("p_")).or_else(|| k.strip_prefix("c_"))
        .or_else(|| k.strip_prefix("tag_")).unwrap_or(k);
    trimmed.split('_').filter(|s| !s.is_empty()).map(|w| {
        let mut c = w.chars();
        match c.next() { Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(), None => String::new() }
    }).collect::<Vec<_>>().join(" ")
}

fn active_blind(p: &Value) -> &'static str {
    if let Some(arr) = p.get("blind_states").and_then(Value::as_array) {
        for (i, name) in ["Small", "Big", "Boss"].iter().enumerate() {
            if arr.get(i).and_then(Value::as_str) == Some("Select") { return name; }
        }
    }
    "Small"
}

fn active_tag(p: &Value) -> String {
    let field = match active_blind(p) {
        "Big" => "big_tag",
        _ => "small_tag",
    };
    let key = p
        .get(field)
        .and_then(Value::as_str)
        .or_else(|| p.get("opening").and_then(|o| o.get(field)).and_then(Value::as_str));
    key.filter(|s| !s.is_empty()).map(pretty_key).unwrap_or_else(|| "Tag".into())
}

fn copy_snapshot_id(root: &mut Value, payload: &Value) {
    if let Some(id) = payload.get("snapshot_id") {
        if let Some(obj) = root.as_object_mut() { obj.insert("snapshot_id".into(), id.clone()); }
    }
}
