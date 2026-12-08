//! 100% ASCII explanation (`why` & `tldr`) engine for Balatro Coach.
//! Balatro's `m6x11plus` pixel font drops non-ASCII characters (em-dash, arrows, etc.).

use serde_json::Value;

use crate::advisor::Recommendation;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyText {
    pub why: String,
    pub tldr: String,
}

pub fn cash_out_why() -> WhyText {
    WhyText {
        why: "Collect round payout and enter shop".into(),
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

pub fn explain(
    phase: &str,
    rec: &Recommendation,
    payload: &Value,
    label: &str,
    cost: Option<i64>,
    sell_value: Option<i64>,
) -> WhyText {
    let raw = match phase {
        "Playing" => explain_playing(rec, payload, label, sell_value),
        "Shop" => explain_shop(rec, payload, label, cost, sell_value),
        "BlindSelect" => explain_blind_select(rec, payload, label),
        "Pack" => explain_pack(rec, label),
        "RoundEval" | "CashOut" => cash_out_why(),
        _ => WhyText {
            why: format!("Top policy move: {label}"),
            tldr: label.into(),
        },
    };
    WhyText {
        why: sanitize_ascii(&raw.why),
        tldr: sanitize_ascii(&raw.tldr),
    }
}

fn explain_playing(rec: &Recommendation, p: &Value, label: &str, sell_val: Option<i64>) -> WhyText {
    match rec.kind.as_str() {
        "play" => {
            let hand = rec.hand_name.as_deref().unwrap_or("Hand");
            let chips = p.get("chips").and_then(Value::as_f64).unwrap_or(0.0);
            let req = p.get("requirement").and_then(Value::as_f64).unwrap_or(0.0);
            let rem = (req - chips).max(0.0);
            let hands_left = p.get("hands_left").and_then(Value::as_u64).unwrap_or(1);
            if let Some(pts) = rec.expected_chips {
                let pts_i = pts.round() as i64;
                let rem_i = rem.round() as i64;
                if rem > 0.0 && pts >= rem {
                    return WhyText {
                        why: format!("{hand} ({pts_i} pts) clears remaining {rem_i} target"),
                        tldr: format!("Clears blind with {hand}"),
                    };
                }
                if rem > 0.0 {
                    let after = (rem - pts).max(0.0).round() as i64;
                    let pct = ((pts / rem) * 100.0).round() as i64;
                    let why = if hands_left <= 1 {
                        format!("{hand} ({pts_i} pts) on final hand vs {rem_i} left")
                    } else {
                        format!("{hand} ({pts_i} pts) cuts {rem_i} to {after} ({pct}%)")
                    };
                    return WhyText { why, tldr: format!("{hand} for {pts_i} pts") };
                }
                return WhyText {
                    why: format!("{hand} scores ~{pts_i} pts"),
                    tldr: format!("{hand} ({pts_i} pts)"),
                };
            }
            WhyText { why: format!("Play {hand} as top scoring line"), tldr: format!("Play {hand}") }
        }
        "discard" => explain_discard(rec, p),
        "use_consumable" => WhyText {
            why: format!("{label} now to boost hand or scoring"),
            tldr: label.into(),
        },
        "sell_joker" | "sell_consumable" => {
            let v = sell_val.unwrap_or(0);
            WhyText {
                why: format!("{label} (+${v}) for cash or slot space"),
                tldr: format!("{label} (+${v})"),
            }
        }
        "move_joker" => WhyText {
            why: "Reorder joker to improve trigger order".into(),
            tldr: "Reorder joker".into(),
        },
        _ => WhyText { why: format!("Top policy move: {label}"), tldr: label.into() },
    }
}

fn explain_discard(rec: &Recommendation, p: &Value) -> WhyText {
    let cards = p.get("cards").or_else(|| p.get("hand")).and_then(Value::as_array);
    let kept: Vec<(u8, &str)> = cards
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter(|(i, _)| !rec.positions.contains(i))
                .filter_map(|(_, c)| {
                    let r = c
                        .get("rank")
                        .and_then(|v| {
                            v.as_str()
                                .and_then(parse_rank)
                                .or_else(|| v.as_u64().and_then(|n| u8::try_from(n).ok()))
                        })
                        .or_else(|| {
                            c.get("id")
                                .and_then(Value::as_u64)
                                .and_then(|n| u8::try_from(n).ok())
                        })?;
                    let s = c.get("suit").and_then(Value::as_str).unwrap_or("");
                    Some((r, s))
                })
                .collect()
        })
        .unwrap_or_default();

    let mut rank_counts = [0u8; 15];
    let mut suit_counts = [0u8; 4];
    for &(r, s) in &kept {
        if (2..=14).contains(&r) {
            rank_counts[r as usize] += 1;
        }
        if let Some(si) = suit_idx(s) {
            suit_counts[si] += 1;
        }
    }
    let best_suit = suit_counts.iter().enumerate().max_by_key(|&(_, &c)| c).unwrap_or((0, &0));
    let mut groups: Vec<(u8, u8)> = (2..=14u8)
        .filter(|&r| rank_counts[r as usize] >= 2)
        .map(|r| (rank_counts[r as usize], r))
        .collect();
    groups.sort_by(|a, b| b.cmp(a));

    let keep_desc = if let Some(&(cnt, r)) = groups.first() {
        if cnt >= 4 {
            format!("Keeps Four {}s", rank_word(r))
        } else if cnt == 3 {
            format!("Keeps Three {}s", rank_word(r))
        } else if groups.len() >= 2 {
            format!("Keeps Two Pair ({}s, {}s)", rank_word(r), rank_word(groups[1].1))
        } else if *best_suit.1 >= 5 {
            format!("Keeps {} {} (made flush)", best_suit.1, SUIT_NAMES[best_suit.0])
        } else if *best_suit.1 == 4 {
            format!("Keeps 4 {} (9 flush outs)", SUIT_NAMES[best_suit.0])
        } else {
            format!("Keeps Pair of {}s", rank_word(r))
        }
    } else if *best_suit.1 >= 5 {
        format!("Keeps {} {} (made flush)", best_suit.1, SUIT_NAMES[best_suit.0])
    } else if *best_suit.1 == 4 {
        format!("Keeps 4 {} (9 flush outs)", SUIT_NAMES[best_suit.0])
    } else if *best_suit.1 == 3 {
        format!("Keeps 3 {} toward flush", SUIT_NAMES[best_suit.0])
    } else if has_four_straight(&kept) {
        "Keeps 4-card straight draw".into()
    } else {
        let n = rec.positions.len();
        format!("Cycles {n} cards for stronger hand")
    };

    WhyText {
        why: format!("{keep_desc} (digging {} cards)", rec.positions.len()),
        tldr: keep_desc,
    }
}

fn explain_shop(rec: &Recommendation, p: &Value, label: &str, cost: Option<i64>, sell_val: Option<i64>) -> WhyText {
    let money = p.get("money").and_then(Value::as_f64).unwrap_or(0.0).floor() as i64;
    let old_int = (money / 5).clamp(0, 5);
    match rec.kind.as_str() {
        "buy_shop" | "buy_and_use" | "open_pack" => {
            let c = cost.unwrap_or(0);
            if c <= 0 {
                return WhyText { why: format!("Free {label} adds value at $0"), tldr: format!("Free: {label}") };
            }
            let after = (money - c).max(0);
            let new_int = (after / 5).clamp(0, 5);
            let why = if new_int == old_int {
                format!("{label} (${c}); keeps ${old_int} interest")
            } else {
                format!("{label} (${c}); drops interest to ${new_int}")
            };
            WhyText { why, tldr: format!("{label} (${c})") }
        }
        "reroll_shop" => {
            let c = cost.unwrap_or(5);
            let after = (money - c).max(0);
            WhyText {
                why: format!("Reroll (${c}) to hunt upgrades (${after} left)"),
                tldr: format!("Reroll (${c})"),
            }
        }
        "next_round" => {
            let why = if money >= 25 {
                format!("Bank ${money} at max interest and advance")
            } else if old_int > 0 {
                format!("Save ${money} (${old_int} interest) for next blind")
            } else {
                "No high-value buy; advance to next blind".into()
            };
            WhyText { why, tldr: "Advance to next blind".into() }
        }
        "sell_joker" | "sell_consumable" => {
            let v = sell_val.unwrap_or(0);
            WhyText {
                why: format!("{label} (+${v}) for cash or slot space"),
                tldr: format!("{label} (+${v})"),
            }
        }
        _ => WhyText { why: format!("Top shop move: {label}"), tldr: label.into() },
    }
}

fn explain_blind_select(rec: &Recommendation, _p: &Value, label: &str) -> WhyText {
    match rec.kind.as_str() {
        "select_blind" => WhyText {
            why: format!("{label} for round payout and shop access"),
            tldr: label.into(),
        },
        "skip_blind" => WhyText {
            why: format!("{label} outweighs one shop visit"),
            tldr: label.into(),
        },
        "reroll_boss" => WhyText {
            why: "Reroll boss blind to avoid bad matchup".into(),
            tldr: "Reroll boss".into(),
        },
        _ => WhyText { why: label.into(), tldr: label.into() },
    }
}

fn explain_pack(rec: &Recommendation, label: &str) -> WhyText {
    match rec.kind.as_str() {
        "pick_pack" => WhyText {
            why: format!("{label} is highest-value pack option"),
            tldr: label.into(),
        },
        "skip_pack" => WhyText {
            why: "Skip pack to keep deck lean or save slot".into(),
            tldr: "Skip pack".into(),
        },
        _ => WhyText { why: label.into(), tldr: label.into() },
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
        14 => "Ace", 13 => "King", 12 => "Queen", 11 => "Jack",
        10 => "10", 9 => "9", 8 => "8", 7 => "7", 6 => "6",
        5 => "5", 4 => "4", 3 => "3", _ => "2",
    }
}

fn has_four_straight(kept: &[(u8, &str)]) -> bool {
    let mut vals: Vec<u8> = kept.iter().map(|&(r, _)| r).collect();
    if vals.contains(&14) {
        vals.push(1);
    }
    vals.sort_unstable();
    vals.dedup();
    vals.windows(4).any(|w| w[3] - w[0] <= 4)
}
