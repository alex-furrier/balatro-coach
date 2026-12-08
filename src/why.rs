//! Factual-only, 100% ASCII explanation (`why` & `tldr`) engine for Balatro Coach.
//! Balatro's `m6x11plus` pixel font drops non-ASCII characters (em-dash, arrows, etc.).
//!
//! Design rule: emit a concise, concrete fact the game UI doesn't already show, or
//! emit `""` (empty) so `view.lua` omits the `why` strip cleanly instead of printing
//! generic filler.

use serde_json::Value;

use crate::advisor::Recommendation;
use crate::hint::canonical_name;

const MAX_WHY_PLAYING: usize = 50;
const MAX_WHY_PACK: usize = 48;
const MAX_WHY_SHOP_BLIND: usize = 44;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyText {
    pub why: String,
    pub tldr: String,
}

pub fn cash_out_why() -> WhyText {
    WhyText {
        why: String::new(),
        tldr: "Cash out".into(),
    }
}

pub fn sanitize_ascii(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii() && !c.is_ascii_control() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn clamp_ascii(s: &str, max_len: usize) -> String {
    let clean = sanitize_ascii(s);
    if clean.len() <= max_len {
        return clean;
    }
    if max_len <= 3 {
        return clean.chars().take(max_len).collect();
    }
    let mut out = clean[..max_len - 3].trim_end().to_string();
    out.push_str("...");
    out
}

pub fn explain(
    phase: &str,
    rec: &Recommendation,
    payload: &Value,
    item_name: &str,
    item_key: Option<&str>,
    cost: Option<i64>,
    sell_value: Option<i64>,
) -> WhyText {
    let (raw_why, raw_tldr, limit) = match phase {
        "Playing" => {
            let w = explain_playing(rec, payload, item_name, item_key, sell_value);
            (w.why, w.tldr, MAX_WHY_PLAYING)
        }
        "Shop" => {
            let w = explain_shop(rec, payload, item_name, item_key, cost, sell_value);
            (w.why, w.tldr, MAX_WHY_SHOP_BLIND)
        }
        "BlindSelect" => {
            let w = explain_blind_select(rec, payload, item_name, item_key);
            (w.why, w.tldr, MAX_WHY_SHOP_BLIND)
        }
        "Pack" => {
            let w = explain_pack(rec, payload, item_name, item_key);
            (w.why, w.tldr, MAX_WHY_PACK)
        }
        "RoundEval" | "CashOut" => {
            let w = cash_out_why();
            (w.why, w.tldr, MAX_WHY_SHOP_BLIND)
        }
        _ => (String::new(), item_name.into(), MAX_WHY_PLAYING),
    };
    WhyText {
        why: clamp_ascii(&raw_why, limit),
        tldr: sanitize_ascii(&raw_tldr),
    }
}

fn is_green_deck(p: &Value) -> bool {
    p.get("deck").and_then(Value::as_str) == Some("b_green")
}

fn interest_params(p: &Value) -> (i64, i64, bool) {
    let cap = p.get("interest_cap").and_then(Value::as_i64).unwrap_or(25);
    let rate = p.get("interest_amount").and_then(Value::as_i64).unwrap_or(1);
    (cap, rate, is_green_deck(p))
}

fn interest_for(money: i64, cap: i64, rate: i64, green: bool) -> i64 {
    if green || money < 5 || cap <= 0 || rate <= 0 {
        return 0;
    }
    (money.min(cap) / 5) * rate
}

fn current_money(p: &Value) -> i64 {
    p.get("money")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .floor() as i64
}

fn explain_playing(
    rec: &Recommendation,
    p: &Value,
    item_name: &str,
    item_key: Option<&str>,
    sell_val: Option<i64>,
) -> WhyText {
    match rec.kind.as_str() {
        "play" => {
            let hand = rec.hand_name.as_deref().unwrap_or(item_name);
            let chips = p.get("chips").and_then(Value::as_f64).unwrap_or(0.0);
            let req = p.get("requirement").and_then(Value::as_f64).unwrap_or(0.0);
            let rem = (req - chips).max(0.0);
            let hands_left = p.get("hands_left").and_then(Value::as_u64).unwrap_or(1);
            if let Some(pts) = rec.expected_chips {
                if rem > 0.0 && pts >= rem {
                    let saved = hands_left.saturating_sub(1);
                    let why = if saved > 0 {
                        let per_hand = if is_green_deck(p) { 2 } else { 1 };
                        let bonus = saved * per_hand;
                        let word = if saved == 1 { "hand" } else { "hands" };
                        format!("Clears now; saves {saved} {word} (+${bonus})")
                    } else {
                        "Clears on final hand".into()
                    };
                    return WhyText {
                        why,
                        tldr: format!("Clears blind with {hand}"),
                    };
                }
                if rem > 0.0 {
                    let pct = ((pts / rem) * 100.0).round() as i64;
                    let rem_i = rem.round() as i64;
                    let why = if hands_left <= 1 {
                        format!("Final hand: {pct}% of {rem_i} left")
                    } else {
                        let after_h = hands_left - 1;
                        let hw = if after_h == 1 { "hand" } else { "hands" };
                        format!("{pct}% of target ({after_h} {hw} left after)")
                    };
                    return WhyText {
                        why,
                        tldr: format!("{hand} ({pct}%)"),
                    };
                }
            }
            WhyText {
                why: String::new(),
                tldr: hand.into(),
            }
        }
        "discard" => explain_discard(rec, p),
        "use_consumable" => WhyText {
            why: explain_consumable_effect(item_key, &rec.targets, p),
            tldr: format!("Use {item_name}"),
        },
        "sell_joker" | "sell_consumable" => {
            let v = sell_val.unwrap_or(0);
            let why = explain_sell_effect(rec.kind == "sell_joker", v, p);
            WhyText {
                why,
                tldr: format!("Sell {item_name} (+${v})"),
            }
        }
        "move_joker" => WhyText {
            why: explain_move_joker(rec, p, item_name, item_key),
            tldr: format!("Move {item_name}"),
        },
        _ => WhyText {
            why: String::new(),
            tldr: item_name.into(),
        },
    }
}

fn explain_sell_effect(is_joker: bool, sell_val: i64, p: &Value) -> String {
    let money = current_money(p);
    let (cap, rate, green) = interest_params(p);
    let old_int = interest_for(money, cap, rate, green);
    let new_int = interest_for(money + sell_val, cap, rate, green);
    if !green && new_int > old_int {
        return format!("Hits ${new_int} interest");
    }
    if is_joker {
        let jc = p
            .get("joker_count")
            .and_then(Value::as_u64)
            .or_else(|| p.get("jokers").and_then(Value::as_array).map(|a| a.len() as u64))
            .unwrap_or(0);
        let jl = p.get("joker_limit").and_then(Value::as_u64).unwrap_or(5);
        if jl > 0 && jc >= jl {
            return "Frees full Joker slot".into();
        }
    }
    String::new()
}

fn explain_move_joker(
    rec: &Recommendation,
    p: &Value,
    item_name: &str,
    item_key: Option<&str>,
) -> String {
    let Some(jokers) = p.get("jokers").and_then(Value::as_array) else {
        return String::new();
    };
    let (Some(from), Some(to)) = (rec.slot, rec.move_to) else {
        return String::new();
    };
    if from >= jokers.len() || to >= jokers.len() || from == to {
        return String::new();
    }
    let mut order: Vec<&Value> = jokers.iter().collect();
    let moved = order.remove(from);
    order.insert(to, moved);

    let joker_desc = |j: &Value| -> String {
        let k = j.get("key").and_then(Value::as_str);
        let name = j
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| k.and_then(canonical_name))
            .unwrap_or("Joker");
        if let Some(xm) = j.get("x_mult").and_then(Value::as_f64).filter(|&x| x > 1.0) {
            if (xm - xm.round()).abs() < 0.01 {
                return format!("{name} (x{})", xm.round() as i64);
            }
            return format!("{name} (x{xm:.1})");
        }
        name.into()
    };

    if item_key == Some("j_blueprint") {
        if let Some(target) = order.get(to + 1) {
            return format!("Copies {}", joker_desc(target));
        }
    }
    if item_key == Some("j_brainstorm") && to != 0 {
        if let Some(leftmost) = order.first() {
            if leftmost.get("key").and_then(Value::as_str) != Some("j_brainstorm") {
                return format!("Copies {}", joker_desc(leftmost));
            }
        }
    }
    if to > 0 && order[to - 1].get("key").and_then(Value::as_str) == Some("j_blueprint") {
        return "Copied by Blueprint".into();
    }
    if to == 0
        && order
            .iter()
            .skip(1)
            .any(|j| j.get("key").and_then(Value::as_str) == Some("j_brainstorm"))
    {
        return format!("Brainstorm copies {item_name}");
    }
    String::new()
}

struct ParsedCard {
    rank: Option<u8>,
    suit: Option<usize>,
    is_stone: bool,
    is_wild: bool,
}

fn parse_card_obj(c: &Value) -> ParsedCard {
    let enh = c.get("enhancement").and_then(Value::as_str);
    let debuffed = c.get("debuffed").and_then(Value::as_bool).unwrap_or(false);
    let is_stone = enh == Some("m_stone");
    let is_wild = enh == Some("m_wild") && !debuffed;
    let rank = if is_stone {
        None
    } else {
        c.get("rank")
            .and_then(|v| {
                v.as_str()
                    .and_then(parse_rank)
                    .or_else(|| v.as_u64().and_then(|n| u8::try_from(n).ok()))
            })
            .or_else(|| {
                c.get("id")
                    .and_then(Value::as_u64)
                    .and_then(|n| u8::try_from(n).ok())
            })
            .filter(|&r| (2..=14).contains(&r))
    };
    let suit = if is_stone {
        None
    } else {
        c.get("suit").and_then(Value::as_str).and_then(suit_idx)
    };
    ParsedCard {
        rank,
        suit,
        is_stone,
        is_wild,
    }
}

fn explain_discard(rec: &Recommendation, p: &Value) -> WhyText {
    let cards = p
        .get("cards")
        .or_else(|| p.get("hand"))
        .and_then(Value::as_array);
    let kept: Vec<ParsedCard> = cards
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter(|(i, _)| !rec.positions.contains(i))
                .map(|(_, c)| parse_card_obj(c))
                .collect()
        })
        .unwrap_or_default();

    let deck_cards = p.get("deck_cards").and_then(Value::as_array);

    let mut rank_counts = [0u8; 15];
    let mut suit_counts = [0u8; 4];
    for c in &kept {
        if c.is_stone {
            continue;
        }
        if let Some(r) = c.rank {
            rank_counts[r as usize] += 1;
        }
        if c.is_wild {
            for sc in &mut suit_counts {
                *sc += 1;
            }
        } else if let Some(si) = c.suit {
            suit_counts[si] += 1;
        }
    }

    let best_suit = suit_counts
        .iter()
        .enumerate()
        .max_by_key(|&(_, &c)| c)
        .map(|(i, &c)| (i, c))
        .unwrap_or((0, 0));

    let mut groups: Vec<(u8, u8)> = (2..=14u8)
        .filter(|&r| rank_counts[r as usize] >= 2)
        .map(|r| (rank_counts[r as usize], r))
        .collect();
    groups.sort_by(|a, b| b.cmp(a));

    let deck_suit_outs = |si: usize| -> Option<usize> {
        let dc = deck_cards?;
        let n = dc
            .iter()
            .map(parse_card_obj)
            .filter(|c| !c.is_stone && (c.is_wild || c.suit == Some(si)))
            .count();
        Some(n)
    };

    let deck_rank_outs = |ranks: &[u8]| -> Option<usize> {
        let dc = deck_cards?;
        let n = dc
            .iter()
            .map(parse_card_obj)
            .filter(|c| !c.is_stone && c.rank.is_some_and(|r| ranks.contains(&r)))
            .count();
        Some(n)
    };

    let straight_missing = four_straight_missing_ranks(&kept);

    let why = if let Some(&(cnt, r)) = groups.first() {
        if cnt >= 4 {
            format!("Keeps Four {}s", rank_word(r))
        } else if cnt == 3 {
            match deck_rank_outs(&[r]) {
                Some(outs) if outs > 0 => format!("Keeps Three {}s ({outs} in deck)", rank_word(r)),
                _ => format!("Keeps Three {}s", rank_word(r)),
            }
        } else if groups.len() >= 2 {
            format!("Keeps Two Pair ({}s, {}s)", rank_word(r), rank_word(groups[1].1))
        } else if best_suit.1 >= 5 {
            format!("Keeps made {} Flush", SUIT_NAMES[best_suit.0])
        } else if best_suit.1 == 4 {
            match deck_suit_outs(best_suit.0) {
                Some(outs) => format!("Hunts {} Flush ({outs} in deck)", SUIT_NAMES[best_suit.0]),
                None => format!("Hunts {} Flush", SUIT_NAMES[best_suit.0]),
            }
        } else {
            format!("Keeps Pair of {}s", rank_word(r))
        }
    } else if best_suit.1 >= 5 {
        format!("Keeps made {} Flush", SUIT_NAMES[best_suit.0])
    } else if best_suit.1 == 4 {
        match deck_suit_outs(best_suit.0) {
            Some(outs) => format!("Hunts {} Flush ({outs} in deck)", SUIT_NAMES[best_suit.0]),
            None => format!("Hunts {} Flush", SUIT_NAMES[best_suit.0]),
        }
    } else if straight_missing.len() >= 2 {
        match deck_rank_outs(&straight_missing) {
            Some(outs) => format!("Open-ended Straight ({outs} outs)"),
            None => "Open-ended Straight draw".into(),
        }
    } else if straight_missing.len() == 1 {
        match deck_rank_outs(&straight_missing) {
            Some(outs) => format!("Gutshot Straight ({outs} outs)"),
            None => "Gutshot Straight draw".into(),
        }
    } else if best_suit.1 == 3 {
        match deck_suit_outs(best_suit.0) {
            Some(outs) => format!("Hunts {} Flush ({outs} in deck)", SUIT_NAMES[best_suit.0]),
            None => format!("Hunts {} Flush", SUIT_NAMES[best_suit.0]),
        }
    } else {
        String::new()
    };

    WhyText {
        tldr: why.clone(),
        why,
    }
}

fn explain_shop(
    rec: &Recommendation,
    p: &Value,
    item_name: &str,
    item_key: Option<&str>,
    cost: Option<i64>,
    sell_val: Option<i64>,
) -> WhyText {
    let money = current_money(p);
    let (cap, rate, green) = interest_params(p);
    let old_int = interest_for(money, cap, rate, green);

    match rec.kind.as_str() {
        "buy_shop" | "buy_and_use" | "open_pack" => {
            if rec.kind == "buy_and_use" {
                let eff = explain_consumable_effect(item_key, &rec.targets, p);
                if !eff.is_empty() {
                    return WhyText {
                        why: eff,
                        tldr: format!("Buy & Use {item_name}"),
                    };
                }
            }
            let c = cost.unwrap_or(0);
            let why = if c <= 0 || green {
                String::new()
            } else {
                let new_int = interest_for(money - c, cap, rate, green);
                if old_int > 0 && new_int == old_int {
                    format!("Keeps ${old_int} interest")
                } else if new_int < old_int {
                    format!("Drops interest ${old_int} -> ${new_int}")
                } else {
                    String::new()
                }
            };
            WhyText {
                why,
                tldr: if c <= 0 {
                    format!("Free {item_name}")
                } else {
                    format!("{item_name} (${c})")
                },
            }
        }
        "reroll_shop" => {
            let free_rerolls = p.get("free_rerolls").and_then(Value::as_i64).unwrap_or(0);
            let c = cost.unwrap_or(5);
            if free_rerolls > 0 || c <= 0 {
                let why = if free_rerolls > 1 {
                    format!("Free reroll ({free_rerolls} left)")
                } else {
                    "Free reroll".into()
                };
                return WhyText {
                    why,
                    tldr: "Free reroll".into(),
                };
            }
            let why = if green {
                String::new()
            } else {
                let new_int = interest_for(money - c, cap, rate, green);
                if old_int > 0 && new_int == old_int {
                    format!("Keeps ${old_int} interest")
                } else if new_int < old_int {
                    format!("Drops interest ${old_int} -> ${new_int}")
                } else {
                    String::new()
                }
            };
            WhyText {
                why,
                tldr: format!("Reroll (${c})"),
            }
        }
        "next_round" => {
            let why = if green || old_int <= 0 {
                String::new()
            } else {
                let max_int = interest_for(cap, cap, rate, green);
                if old_int >= max_int {
                    format!("Banks max ${old_int} interest")
                } else {
                    format!("Banks ${old_int} interest")
                }
            };
            WhyText {
                why,
                tldr: "Next round".into(),
            }
        }
        "sell_joker" | "sell_consumable" => {
            let v = sell_val.unwrap_or(0);
            WhyText {
                why: explain_sell_effect(rec.kind == "sell_joker", v, p),
                tldr: format!("Sell {item_name} (+${v})"),
            }
        }
        _ => WhyText {
            why: String::new(),
            tldr: item_name.into(),
        },
    }
}

fn active_blind_kind(p: &Value) -> &'static str {
    if let Some(arr) = p.get("blind_states").and_then(Value::as_array) {
        for (i, name) in ["Small", "Big", "Boss"].iter().enumerate() {
            if arr.get(i).and_then(Value::as_str) == Some("Select") {
                return name;
            }
        }
    }
    "Small"
}

fn orbital_hand(p: &Value) -> Option<&str> {
    let field = match active_blind_kind(p) {
        "Big" => "orbital_big",
        _ => "orbital_small",
    };
    p.get(field)
        .and_then(Value::as_str)
        .or_else(|| p.get("opening").and_then(|o| o.get(field)).and_then(Value::as_str))
        .filter(|s| !s.is_empty())
}

fn explain_blind_select(
    rec: &Recommendation,
    p: &Value,
    item_name: &str,
    item_key: Option<&str>,
) -> WhyText {
    let stake = p.get("stake").and_then(Value::as_i64).unwrap_or(1);
    match rec.kind.as_str() {
        "select_blind" => {
            let blind = active_blind_kind(p);
            let why = match blind {
                "Small" if stake >= 2 => "Small pays $0 (Red+)".into(),
                "Small" => "Pays $3 + shop".into(),
                "Big" => "Pays $4 + shop".into(),
                _ => {
                    let is_showdown = item_key.is_some_and(|k| k.starts_with("bl_final_"));
                    if is_showdown {
                        "Ante 8 Boss; pays $8".into()
                    } else {
                        "Pays $5 + shop".into()
                    }
                }
            };
            WhyText {
                why,
                tldr: format!("Select {item_name}"),
            }
        }
        "skip_blind" => {
            let why = explain_skip_tag(item_key, p);
            WhyText {
                why,
                tldr: format!("Skip for {item_name}"),
            }
        }
        "reroll_boss" => WhyText {
            why: String::new(),
            tldr: "Reroll Boss".into(),
        },
        _ => WhyText {
            why: String::new(),
            tldr: item_name.into(),
        },
    }
}

fn explain_skip_tag(tag_key: Option<&str>, p: &Value) -> String {
    let Some(k) = tag_key else {
        return String::new();
    };
    match k {
        "tag_orbital" => match orbital_hand(p) {
            Some(hand) => format!("Levels {hand} +3"),
            None => "Levels hand +3".into(),
        },
        "tag_investment" => "Pays $25 after Boss Blind".into(),
        "tag_economy" => {
            let gain = current_money(p).clamp(0, 40);
            format!("Doubles money (+${gain})")
        }
        "tag_skip" => {
            let skips = p.get("skips").and_then(Value::as_i64).unwrap_or(0) + 1;
            format!("Pays +${} ($5 x {skips} skips)", skips * 5)
        }
        "tag_handy" => {
            let hp = p.get("hands_played_total").and_then(Value::as_i64).unwrap_or(0);
            format!("Pays +${hp} ($1/hand played)")
        }
        "tag_garbage" => {
            let ud = p.get("unused_discards").and_then(Value::as_i64).unwrap_or(0);
            format!("Pays +${ud} ($1/unused discard)")
        }
        "tag_coupon" => "Next shop cards & packs free".into(),
        "tag_d_six" => "Next shop rerolls start at $0".into(),
        "tag_double" => "Copies next Tag".into(),
        "tag_voucher" => "Adds extra Voucher to shop".into(),
        "tag_uncommon" => "Free Uncommon Joker in shop".into(),
        "tag_rare" => "Free Rare Joker in shop".into(),
        "tag_negative" => "Next shop Joker is Negative".into(),
        "tag_foil" => "Next shop Joker is Foil".into(),
        "tag_holo" => "Next shop Joker is Holo".into(),
        "tag_polychrome" => "Next shop Joker is Polychrome".into(),
        "tag_charm" => "Free Mega Arcana Pack".into(),
        "tag_meteor" => "Free Mega Celestial Pack".into(),
        "tag_buffoon" => "Free Mega Buffoon Pack".into(),
        "tag_standard" => "Free Mega Standard Pack".into(),
        "tag_ethereal" => "Free Spectral Pack".into(),
        "tag_boss" => "Rerolls Boss Blind".into(),
        "tag_juggle" => "+3 hand size next round".into(),
        "tag_top_up" => "Creates up to 2 Common Jokers".into(),
        _ => String::new(),
    }
}

fn explain_pack(
    rec: &Recommendation,
    p: &Value,
    item_name: &str,
    item_key: Option<&str>,
) -> WhyText {
    match rec.kind.as_str() {
        "pick_pack" => WhyText {
            why: explain_consumable_effect(item_key, &rec.targets, p),
            tldr: format!("Pick {item_name}"),
        },
        "skip_pack" => WhyText {
            why: String::new(),
            tldr: "Skip Pack".into(),
        },
        _ => WhyText {
            why: String::new(),
            tldr: item_name.into(),
        },
    }
}

fn target_card_labels(targets: &[usize], p: &Value) -> Vec<String> {
    let Some(hand) = p
        .get("hand")
        .or_else(|| p.get("cards"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    targets
        .iter()
        .filter_map(|&idx| {
            let c = hand.get(idx)?;
            if c.get("enhancement").and_then(Value::as_str) == Some("m_stone") {
                return Some("Stone".into());
            }
            let r = c.get("rank").and_then(Value::as_str).map(rank_short)?;
            let s = c.get("suit").and_then(Value::as_str).map(suit_short)?;
            Some(format!("{r}{s}"))
        })
        .collect()
}

fn explain_consumable_effect(item_key: Option<&str>, targets: &[usize], p: &Value) -> String {
    let Some(k) = item_key else {
        return String::new();
    };
    let tlabels = target_card_labels(targets, p);
    let tstr = tlabels.join(", ");

    // Planets
    if let Some(hand) = planet_hand(k) {
        return format!("Levels {hand} +1");
    }

    match k {
        // Enhancement Tarots
        "c_empress" => if !tstr.is_empty() { format!("Makes {tstr} Mult cards") } else { "Enhances cards to Mult (+4)".into() },
        "c_heirophant" => if !tstr.is_empty() { format!("Makes {tstr} Bonus cards") } else { "Enhances cards to Bonus (+30)".into() },
        "c_magician" => if !tstr.is_empty() { format!("Makes {tstr} Lucky cards") } else { "Enhances cards to Lucky".into() },
        "c_lovers" => if !tstr.is_empty() { format!("Makes {tstr} Wild") } else { "Enhances card to Wild".into() },
        "c_chariot" => if !tstr.is_empty() { format!("Makes {tstr} Steel (x1.5)") } else { "Enhances card to Steel (x1.5)".into() },
        "c_justice" => if !tstr.is_empty() { format!("Makes {tstr} Glass (x2)") } else { "Enhances card to Glass (x2)".into() },
        "c_devil" => if !tstr.is_empty() { format!("Makes {tstr} Gold (+$3)") } else { "Enhances card to Gold (+$3)".into() },
        "c_tower" => if !tstr.is_empty() { format!("Makes {tstr} Stone (+50)") } else { "Enhances card to Stone (+50)".into() },
        // Manipulation Tarots
        "c_strength" => if !tstr.is_empty() { format!("Raises rank of {tstr}") } else { "Raises rank of targets +1".into() },
        "c_hanged_man" => if !tstr.is_empty() { format!("Destroys {tstr}") } else { "Destroys selected cards".into() },
        "c_death" => {
            if tlabels.len() == 2 {
                format!("Turns {} into {}", tlabels[0], tlabels[1])
            } else {
                "Converts left card into right".into()
            }
        }
        "c_star" => if !tstr.is_empty() { format!("Turns {tstr} to Diamonds") } else { "Converts cards to Diamonds".into() },
        "c_moon" => if !tstr.is_empty() { format!("Turns {tstr} to Clubs") } else { "Converts cards to Clubs".into() },
        "c_sun" => if !tstr.is_empty() { format!("Turns {tstr} to Hearts") } else { "Converts cards to Hearts".into() },
        "c_world" => if !tstr.is_empty() { format!("Turns {tstr} to Spades") } else { "Converts cards to Spades".into() },
        // Economy / Generator Tarots
        "c_hermit" => {
            let gain = current_money(p).clamp(0, 20);
            format!("Doubles money (+${gain})")
        }
        "c_temperance" => {
            let total: i64 = p
                .get("jokers")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|j| {
                            j.get("sell_value")
                                .or_else(|| j.get("sell_cost"))
                                .and_then(Value::as_i64)
                        })
                        .sum::<i64>()
                })
                .unwrap_or(0)
                .clamp(0, 50);
            format!("Pays +${total} from Joker values")
        }
        "c_fool" => match p
            .get("last_tarot_planet")
            .and_then(Value::as_str)
            .and_then(canonical_name)
        {
            Some(last) => format!("Copies {last}"),
            None => "Copies last Tarot/Planet".into(),
        },
        "c_emperor" => "Creates up to 2 Tarots".into(),
        "c_high_priestess" => "Creates up to 2 Planets".into(),
        "c_judgement" => "Creates a random Joker".into(),
        "c_wheel_of_fortune" => "1 in 4 for Joker edition".into(),
        // Spectrals
        "c_talisman" => if !tstr.is_empty() { format!("Adds Gold Seal to {tstr}") } else { "Adds Gold Seal".into() },
        "c_deja_vu" => if !tstr.is_empty() { format!("Adds Red Seal to {tstr}") } else { "Adds Red Seal".into() },
        "c_trance" => if !tstr.is_empty() { format!("Adds Blue Seal to {tstr}") } else { "Adds Blue Seal".into() },
        "c_medium" => if !tstr.is_empty() { format!("Adds Purple Seal to {tstr}") } else { "Adds Purple Seal".into() },
        "c_cryptid" => if !tstr.is_empty() { format!("Creates 2 copies of {tstr}") } else { "Creates 2 copies of card".into() },
        "c_aura" => if !tstr.is_empty() { format!("Adds edition to {tstr}") } else { "Adds Foil/Holo/Poly to card".into() },
        "c_immolate" => "Destroys 5 cards for +$20".into(),
        "c_black_hole" => "Levels all hands +1".into(),
        "c_soul" => "Creates a Legendary Joker".into(),
        "c_wraith" => "Rare Joker; sets money to $0".into(),
        "c_ankh" => "Copies a Joker; destroys others".into(),
        "c_hex" => "Polychrome Joker; destroys others".into(),
        "c_ectoplasm" => "Negative Joker (-1 hand size)".into(),
        "c_sigil" => "Converts hand to 1 suit".into(),
        "c_ouija" => "Converts hand to 1 rank (-1 size)".into(),
        "c_familiar" => "Destroys 1; adds 3 enhanced faces".into(),
        "c_grim" => "Destroys 1; adds 2 enhanced Aces".into(),
        "c_incantation" => "Destroys 1; adds 4 enhanced #s".into(),
        _ => String::new(),
    }
}

fn planet_hand(key: &str) -> Option<&'static str> {
    match key {
        "c_pluto" => Some("High Card"),
        "c_mercury" => Some("Pair"),
        "c_uranus" => Some("Two Pair"),
        "c_venus" => Some("Three of a Kind"),
        "c_saturn" => Some("Straight"),
        "c_jupiter" => Some("Flush"),
        "c_earth" => Some("Full House"),
        "c_mars" => Some("Four of a Kind"),
        "c_neptune" => Some("Straight Flush"),
        "c_planet_x" => Some("Five of a Kind"),
        "c_ceres" => Some("Flush House"),
        "c_eris" => Some("Flush Five"),
        _ => None,
    }
}

const SUIT_NAMES: [&str; 4] = ["Spades", "Hearts", "Clubs", "Diamonds"];

fn suit_idx(s: &str) -> Option<usize> {
    match s {
        "Spades" | "S" => Some(0),
        "Hearts" | "H" => Some(1),
        "Clubs" | "C" => Some(2),
        "Diamonds" | "D" => Some(3),
        _ => None,
    }
}

fn suit_short(s: &str) -> &'static str {
    match s {
        "Spades" | "S" => "S",
        "Hearts" | "H" => "H",
        "Clubs" | "C" => "C",
        "Diamonds" | "D" => "D",
        _ => "?",
    }
}

fn rank_short(s: &str) -> &str {
    match s {
        "Ace" | "A" => "A",
        "King" | "K" => "K",
        "Queen" | "Q" => "Q",
        "Jack" | "J" => "J",
        "10" | "T" => "10",
        other => other,
    }
}

fn parse_rank(s: &str) -> Option<u8> {
    match s {
        "Ace" | "A" => Some(14),
        "King" | "K" => Some(13),
        "Queen" | "Q" => Some(12),
        "Jack" | "J" => Some(11),
        "10" | "T" => Some(10),
        other => other.parse::<u8>().ok().filter(|&r| (2..=9).contains(&r)),
    }
}

fn rank_word(r: u8) -> &'static str {
    match r {
        14 => "Ace",
        13 => "King",
        12 => "Queen",
        11 => "Jack",
        10 => "10",
        9 => "9",
        8 => "8",
        7 => "7",
        6 => "6",
        5 => "5",
        4 => "4",
        3 => "3",
        _ => "2",
    }
}

/// Returns the distinct ranks (in 2..=14) that complete a 5-card straight from
/// the non-Stone kept cards. `len() >= 2` means open-ended; `len() == 1` means gutshot.
fn four_straight_missing_ranks(kept: &[ParsedCard]) -> Vec<u8> {
    let mut present = [false; 15];
    for c in kept {
        if c.is_stone {
            continue;
        }
        if let Some(r) = c.rank {
            if (2..=14).contains(&r) {
                present[r as usize] = true;
            }
        }
    }
    let has = |v: u8| -> bool {
        if v == 1 {
            present[14]
        } else {
            present[v as usize]
        }
    };
    let mut missing: Vec<u8> = Vec::new();
    for low in 1..=10u8 {
        let mut count = 0u8;
        let mut miss = 0u8;
        for r in low..low + 5 {
            if has(r) {
                count += 1;
            } else {
                miss = if r == 1 { 14 } else { r };
            }
        }
        if count == 4 && !missing.contains(&miss) {
            missing.push(miss);
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rec(kind: &str) -> Recommendation {
        Recommendation {
            action_type: 0,
            kind: kind.into(),
            prob: 0.8,
            positions: vec![],
            slot: None,
            move_to: None,
            targets: vec![],
            hand_name: None,
            expected_chips: None,
        }
    }

    #[test]
    fn play_clears_reports_saved_hands_and_green_deck_bonus() {
        let mut r = rec("play");
        r.hand_name = Some("Flush".into());
        r.expected_chips = Some(350.0);
        let p = json!({"chips": 0, "requirement": 300, "hands_left": 4});
        let w = explain("Playing", &r, &p, "Flush", None, None, None);
        assert_eq!(w.why, "Clears now; saves 3 hands (+$3)");

        let pg = json!({"chips": 0, "requirement": 300, "hands_left": 3, "deck": "b_green"});
        let wg = explain("Playing", &r, &pg, "Flush", None, None, None);
        assert_eq!(wg.why, "Clears now; saves 2 hands (+$4)");
    }

    #[test]
    fn shop_honors_interest_cap_amount_green_deck_and_free_rerolls() {
        let r_buy = rec("buy_shop");
        // Seed Money (interest_cap=50, interest_amount=1): $48 -> $40 keeps $8 interest
        let p_cap = json!({"money": 48, "interest_cap": 50, "interest_amount": 1});
        let w = explain("Shop", &r_buy, &p_cap, "Blueprint", Some("j_blueprint"), Some(8), None);
        assert_eq!(w.why, "Drops interest $9 -> $8");

        // To the Moon (interest_amount=2): $15 -> $10 drops $6 -> $4
        let p_moon = json!({"money": 15, "interest_cap": 25, "interest_amount": 2});
        let wm = explain("Shop", &r_buy, &p_moon, "Joker", Some("j_joker"), Some(5), None);
        assert_eq!(wm.why, "Drops interest $6 -> $4");

        // Green Deck earns $0 interest: omit interest chatter
        let p_green = json!({"money": 30, "deck": "b_green"});
        let wg = explain("Shop", &r_buy, &p_green, "Blueprint", Some("j_blueprint"), Some(10), None);
        assert_eq!(wg.why, "");
        let wg_next = explain("Shop", &rec("next_round"), &p_green, "Next Round", None, None, None);
        assert_eq!(wg_next.why, "");

        // Free buy emits no double-verb filler
        let w_free = explain("Shop", &r_buy, &p_cap, "Blueprint", Some("j_blueprint"), Some(0), None);
        assert_eq!(w_free.why, "");

        // Free reroll
        let p_reroll = json!({"money": 12, "free_rerolls": 1});
        let wr = explain("Shop", &rec("reroll_shop"), &p_reroll, "Reroll", None, Some(0), None);
        assert_eq!(wr.why, "Free reroll");
    }

    #[test]
    fn blind_select_honors_red_stake_orbital_and_concrete_tags() {
        let p_red = json!({"stake": 2, "blind_states": ["Select", "Upcoming", "Upcoming"]});
        let w = explain("BlindSelect", &rec("select_blind"), &p_red, "Small Blind", Some("bl_small"), None, None);
        assert_eq!(w.why, "Small pays $0 (Red+)");

        let p_orb = json!({
            "stake": 1,
            "blind_states": ["Select", "Upcoming", "Upcoming"],
            "opening": {"small_tag": "tag_orbital", "orbital_small": "Flush"}
        });
        let wo = explain("BlindSelect", &rec("skip_blind"), &p_orb, "Orbital Tag", Some("tag_orbital"), None, None);
        assert_eq!(wo.why, "Levels Flush +3");

        let p_unk = json!({"stake": 1, "blind_states": ["Select", "Upcoming", "Upcoming"]});
        let wu = explain("BlindSelect", &rec("skip_blind"), &p_unk, "Unknown", None, None, None);
        assert_eq!(wu.why, "");
    }

    #[test]
    fn discard_excludes_stone_counts_wild_real_deck_outs_and_straight_types() {
        // Two Stone cards must NOT be reported as a Pair
        let mut r = rec("discard");
        r.positions = vec![2];
        let p_stone = json!({
            "cards": [
                {"rank": "Ace", "suit": "Spades", "enhancement": "m_stone"},
                {"rank": "Ace", "suit": "Hearts", "enhancement": "m_stone"},
                {"rank": "3", "suit": "Clubs"}
            ]
        });
        let ws = explain("Playing", &r, &p_stone, "Discard 1 cards", None, None, None);
        assert_eq!(ws.why, "");

        // Wild card counts toward Hearts flush, and real deck_cards count is used (7, not hardcoded 9)
        let mut deck_hearts = vec![json!({"rank": "2", "suit": "Hearts"}); 6];
        deck_hearts.push(json!({"rank": "3", "suit": "Spades", "enhancement": "m_wild"}));
        deck_hearts.push(json!({"rank": "4", "suit": "Hearts", "enhancement": "m_stone"})); // excluded
        let p_flush = json!({
            "cards": [
                {"rank": "Ace", "suit": "Hearts"},
                {"rank": "King", "suit": "Hearts"},
                {"rank": "Queen", "suit": "Hearts"},
                {"rank": "2", "suit": "Clubs", "enhancement": "m_wild"},
                {"rank": "7", "suit": "Spades"}
            ],
            "deck_cards": deck_hearts
        });
        let mut r_f = rec("discard");
        r_f.positions = vec![4];
        let wf = explain("Playing", &r_f, &p_flush, "Discard 1 cards", None, None, None);
        assert_eq!(wf.why, "Hunts Hearts Flush (7 in deck)");

        // Open-ended vs gutshot straight
        let p_oe = json!({
            "cards": [
                {"rank": "5", "suit": "Spades"},
                {"rank": "6", "suit": "Hearts"},
                {"rank": "7", "suit": "Clubs"},
                {"rank": "8", "suit": "Diamonds"},
                {"rank": "2", "suit": "Spades"}
            ],
            "deck_cards": [
                {"rank": "4", "suit": "Hearts"},
                {"rank": "4", "suit": "Clubs"},
                {"rank": "9", "suit": "Spades"}
            ]
        });
        let woe = explain("Playing", &r_f, &p_oe, "Discard 1 cards", None, None, None);
        assert_eq!(woe.why, "Open-ended Straight (3 outs)");

        let p_gs = json!({
            "cards": [
                {"rank": "5", "suit": "Spades"},
                {"rank": "6", "suit": "Hearts"},
                {"rank": "8", "suit": "Clubs"},
                {"rank": "9", "suit": "Diamonds"},
                {"rank": "2", "suit": "Spades"}
            ],
            "deck_cards": [
                {"rank": "7", "suit": "Hearts"},
                {"rank": "7", "suit": "Clubs"}
            ]
        });
        let wgs = explain("Playing", &r_f, &p_gs, "Discard 1 cards", None, None, None);
        assert_eq!(wgs.why, "Gutshot Straight (2 outs)");
    }

    #[test]
    fn pack_and_move_joker_emit_concrete_facts_or_empty() {
        let mut r_pk = rec("pick_pack");
        r_pk.slot = Some(0);
        r_pk.targets = vec![0, 1];
        let p_pk = json!({
            "hand": [
                {"rank": "Ace", "suit": "Spades"},
                {"rank": "King", "suit": "Diamonds"}
            ]
        });
        let w_emp = explain("Pack", &r_pk, &p_pk, "The Empress", Some("c_empress"), None, None);
        assert_eq!(w_emp.why, "Makes AS, KD Mult cards");

        // Standard Joker pick in Buffoon Pack has no extra filler
        let w_jok = explain("Pack", &r_pk, &p_pk, "Blueprint", Some("j_blueprint"), None, None);
        assert_eq!(w_jok.why, "");
        assert_eq!(explain("Pack", &rec("skip_pack"), &p_pk, "Skip Pack", None, None, None).why, "");

        // Move Blueprint next to Cavendish (x3)
        let mut r_mv = rec("move_joker");
        r_mv.slot = Some(1);
        r_mv.move_to = Some(0);
        let p_mv = json!({
            "jokers": [
                {"key": "j_cavendish", "x_mult": 3.0},
                {"key": "j_blueprint"}
            ]
        });
        let w_mv = explain("Playing", &r_mv, &p_mv, "Blueprint", Some("j_blueprint"), None, None);
        assert_eq!(w_mv.why, "Copies Cavendish (x3)");

        // Generic move with no Blueprint/Brainstorm emits empty string
        let p_mv2 = json!({
            "jokers": [{"key": "j_joker"}, {"key": "j_greedy_joker"}]
        });
        let w_mv2 = explain("Playing", &r_mv, &p_mv2, "Greedy Joker", Some("j_greedy_joker"), None, None);
        assert_eq!(w_mv2.why, "");
    }
}
