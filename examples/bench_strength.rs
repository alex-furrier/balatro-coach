//! Paired fixed-seed strength benchmark for the real `balatro-coach` decision path:
//! `public-state/v4` JSON -> `build_from_public_json` -> `advisor::advise` -> `balatro_engine::Game`.
//!
//! Evaluates:
//! - 32 White Stake seeds (Red Deck, seeds 1000..1032)
//! - 32 Gold Stake seeds  (Red Deck, seeds 2000..2032)

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use balatro_coach::advisor::{advise_with_options, AdviseOptions, JokerMoveTracker, Recommendation};
use balatro_coach::onnx_policy::OnnxPolicy;
use balatro_coach_obs::catalog;
use balatro_coach_obs::core::{select_unlock_groups, UnlockMode};
use balatro_coach_obs::json_input::build_from_public_json_with_joker_moves;
use balatro_coach_obs::tensors::{
    ACTION_BUY_AND_USE, ACTION_BUY_SHOP, ACTION_CASH_OUT, ACTION_DISCARD, ACTION_MOVE_JOKER,
    ACTION_NEXT_ROUND, ACTION_OPEN_PACK, ACTION_PICK_PACK, ACTION_PLAY, ACTION_REROLL_BOSS,
    ACTION_REROLL_SHOP, ACTION_SELECT_BLIND, ACTION_SELL_CONSUMABLE, ACTION_SELL_JOKER,
    ACTION_SKIP_BLIND, ACTION_SKIP_PACK, ACTION_USE_CONSUMABLE,
};
use balatro_engine::card::{Card, Edition, Enhancement, Seal, Suit};
use balatro_engine::content;
use balatro_engine::game::{BlindState, Game, State};
use balatro_engine::hand_eval::HandType;
use balatro_engine::item_gen::{self, center_set, GenCard};
use serde_json::{json, Map, Value};

const MAX_STEPS_PER_GAME: usize = 1200;
const ACTION_REACH_CODE: usize = 18;

const SHOP_EXTRA_VOUCHER_ROW0: usize = 4;
const SHOP_VOUCHER_ROW: usize = 6;
const N_SHOP: usize = 7;

fn rank_name(id: i32) -> &'static str {
    match id {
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
        2 => "2",
        _ => "2",
    }
}

fn suit_name(s: Suit) -> &'static str {
    match s {
        Suit::Spades => "Spades",
        Suit::Hearts => "Hearts",
        Suit::Clubs => "Clubs",
        Suit::Diamonds => "Diamonds",
    }
}

fn enh_key(e: Enhancement) -> Option<&'static str> {
    match e {
        Enhancement::None => None,
        Enhancement::Bonus => Some("m_bonus"),
        Enhancement::Mult => Some("m_mult"),
        Enhancement::Wild => Some("m_wild"),
        Enhancement::Glass => Some("m_glass"),
        Enhancement::Steel => Some("m_steel"),
        Enhancement::Stone => Some("m_stone"),
        Enhancement::Gold => Some("m_gold"),
        Enhancement::Lucky => Some("m_lucky"),
    }
}

fn ed_key(e: Option<Edition>) -> Option<&'static str> {
    match e {
        None => None,
        Some(Edition::Foil) => Some("e_foil"),
        Some(Edition::Holo) => Some("e_holo"),
        Some(Edition::Polychrome) => Some("e_polychrome"),
        Some(Edition::Negative) => Some("e_negative"),
    }
}

fn gen_ed_key(e: Option<item_gen::Edition>) -> Option<&'static str> {
    match e {
        None => None,
        Some(item_gen::Edition::Foil) => Some("e_foil"),
        Some(item_gen::Edition::Holo) => Some("e_holo"),
        Some(item_gen::Edition::Polychrome) => Some("e_polychrome"),
        Some(item_gen::Edition::Negative) => Some("e_negative"),
    }
}

fn seal_key(s: Option<Seal>) -> Option<&'static str> {
    match s {
        None => None,
        Some(Seal::Gold) => Some("Gold"),
        Some(Seal::Red) => Some("Red"),
        Some(Seal::Blue) => Some("Blue"),
        Some(Seal::Purple) => Some("Purple"),
    }
}

fn blind_state_name(s: BlindState) -> &'static str {
    match s {
        BlindState::Select => "Select",
        BlindState::Upcoming => "Upcoming",
        BlindState::Current => "Current",
        BlindState::Defeated => "Defeated",
        BlindState::Skipped => "Skipped",
        BlindState::Hide => "Hide",
    }
}

fn hand_type_name(ht: HandType) -> &'static str {
    match ht {
        HandType::HighCard => "High Card",
        HandType::Pair => "Pair",
        HandType::TwoPair => "Two Pair",
        HandType::ThreeOfAKind => "Three of a Kind",
        HandType::Straight => "Straight",
        HandType::Flush => "Flush",
        HandType::FullHouse => "Full House",
        HandType::FourOfAKind => "Four of a Kind",
        HandType::StraightFlush => "Straight Flush",
        HandType::FiveOfAKind => "Five of a Kind",
        HandType::FlushHouse => "Flush House",
        HandType::FlushFive => "Flush Five",
    }
}

const ALL_HANDS: [HandType; 12] = [
    HandType::HighCard,
    HandType::Pair,
    HandType::TwoPair,
    HandType::ThreeOfAKind,
    HandType::Straight,
    HandType::Flush,
    HandType::FullHouse,
    HandType::FourOfAKind,
    HandType::StraightFlush,
    HandType::FiveOfAKind,
    HandType::FlushHouse,
    HandType::FlushFive,
];

fn card_to_public(c: &Card, include_forced: bool) -> Value {
    if c.face_down {
        return json!({ "visible": false });
    }
    let mut m = Map::new();
    m.insert("visible".into(), json!(true));
    m.insert("rank".into(), json!(rank_name(c.id)));
    m.insert("suit".into(), json!(suit_name(c.suit)));
    if let Some(e) = enh_key(c.enhancement) {
        m.insert("enhancement".into(), json!(e));
    }
    if let Some(ed) = ed_key(c.edition) {
        m.insert("edition".into(), json!(ed));
    }
    if let Some(s) = seal_key(c.seal) {
        m.insert("seal".into(), json!(s));
    }
    m.insert("perma_bonus".into(), json!(c.perma_bonus));
    m.insert("debuffed".into(), json!(c.debuff));
    m.insert("played_this_ante".into(), json!(c.played_this_ante));
    if include_forced {
        m.insert("forced_selection".into(), json!(c.forced_selection));
    }
    Value::Object(m)
}

fn parse_front_key(fk: &str) -> Option<(i32, &'static str)> {
    let mut parts = fk.split('_');
    let s = match parts.next()? {
        "S" => "Spades",
        "H" => "Hearts",
        "C" => "Clubs",
        "D" => "Diamonds",
        _ => return None,
    };
    let id = match parts.next()? {
        "A" => 14,
        "K" => 13,
        "Q" => 12,
        "J" => 11,
        "T" => 10,
        other => other.parse::<i32>().ok()?,
    };
    Some((id, s))
}

fn shop_card_to_public(c: &GenCard, visible_hands: &[HandType]) -> Value {
    let mut m = Map::new();
    m.insert("key".into(), json!(c.center_key));
    m.insert("cost".into(), json!(c.cost));
    if let Some(ed) = gen_ed_key(c.edition) {
        m.insert("edition".into(), json!(ed));
    }
    m.insert("eternal".into(), json!(c.eternal));
    m.insert("perishable".into(), json!(c.perishable));
    m.insert("rental".into(), json!(c.rental));
    m.insert("couponed".into(), json!(c.couponed));
    if let Some(ref fk) = c.front_key {
        if let Some((id, suit)) = parse_front_key(fk) {
            m.insert("rank".into(), json!(rank_name(id)));
            m.insert("suit".into(), json!(suit));
            m.insert("id".into(), json!(id));
        }
    }
    if c.center_key == "j_todo_list" {
        if let Some(pick) = c.todo_pick {
            if let Some(&ht) = visible_hands.get(pick.saturating_sub(1)) {
                m.insert("to_do_hand".into(), json!(hand_type_name(ht)));
            }
        }
    }
    Value::Object(m)
}

fn game_to_public_v4_json(g: &Game) -> Value {
    let phase = match g.state {
        State::SelectingHand => "Playing",
        State::Shop => "Shop",
        State::BlindSelect => "BlindSelect",
        State::PackOpen => "Pack",
        State::RoundEval => "ROUND_EVAL",
        State::GameOver => "GameOver",
    };

    let deck_key = content::BACKS
        .get(g.deck_id as usize)
        .map(|b| b.key)
        .unwrap_or("b_red");

    let mut levels = Map::new();
    for ht in ALL_HANDS {
        let lv = g.levels.get(ht);
        levels.insert(
            hand_type_name(ht).into(),
            json!({
                "level": lv.level,
                "chips": lv.chips,
                "mult": lv.mult,
                "played": lv.played,
                "played_this_round": lv.played_this_round,
                "visible": lv.visible,
            }),
        );
    }

    let jokers: Vec<Value> = g
        .jokers
        .iter()
        .enumerate()
        .map(|(i, j)| {
            let mut m = Map::new();
            m.insert("key".into(), json!(j.kind.key()));
            if let Some(ed) = ed_key(j.edition) {
                m.insert("edition".into(), json!(ed));
            }
            m.insert("eternal".into(), json!(j.eternal));
            m.insert("perishable".into(), json!(j.perishable));
            m.insert("rental".into(), json!(j.rental));
            m.insert("perish_tally".into(), json!(j.perish_tally));
            m.insert("debuffed".into(), json!(j.debuff));
            m.insert("pinned".into(), json!(j.pinned));
            if let Some(meta) = g.joker_meta.get(i) {
                let cost = if j.rental {
                    1
                } else {
                    item_gen::card_cost(&g.item_ctx, meta.base_cost, meta.edition)
                };
                let base_sell = (cost as f64 / 2.0).floor().max(1.0);
                let egg_chips = if j.kind.key() == "j_egg" { j.chips } else { 0.0 };
                m.insert("sell_value".into(), json!(base_sell + egg_chips + meta.extra_value));
            }
            m.insert("mult".into(), json!(j.mult));
            m.insert("t_mult".into(), json!(j.t_mult));
            m.insert("t_chips".into(), json!(j.t_chips));
            m.insert("x_mult".into(), json!(j.x_mult));
            m.insert("chips".into(), json!(j.chips));
            m.insert("extra".into(), json!(j.extra));
            m.insert("hands_played_at_create".into(), json!(j.hands_played_at_create));
            m.insert("invis_rounds".into(), json!(j.invis_rounds));
            if let Some(ht) = j.to_do_hand {
                m.insert("to_do_hand".into(), json!(hand_type_name(ht)));
            }
            Value::Object(m)
        })
        .collect();

    let consumables: Vec<Value> = g
        .consumables
        .iter()
        .map(|c| {
            let mut m = Map::new();
            m.insert("key".into(), json!(c.key));
            if c.negative {
                m.insert("edition".into(), json!("e_negative"));
            }
            Value::Object(m)
        })
        .collect();

    let mut vouchers: Vec<String> = g.item_ctx.used_vouchers.iter().cloned().collect();
    vouchers.sort();

    let tags: Vec<String> = g.tags.iter().map(|t| t.key.clone()).collect();

    let deck_cards: Vec<Value> = g
        .deck
        .cards
        .iter()
        .map(|c| {
            let mut c2 = c.clone();
            c2.face_down = false;
            card_to_public(&c2, false)
        })
        .collect();

    let mut opening = Map::new();
    opening.insert("boss".into(), json!(g.boss));
    opening.insert("small_tag".into(), json!(g.tag_small));
    opening.insert("big_tag".into(), json!(g.tag_big));
    if g.orbital_drawn() {
        opening.insert("orbital_small".into(), json!(hand_type_name(g.orbital_choices[0])));
        opening.insert("orbital_big".into(), json!(hand_type_name(g.orbital_choices[1])));
    }
    let mut unlocked: Vec<String> = g.item_ctx.unlocked_extra.iter().cloned().collect();
    unlocked.sort();
    let mut discovered: Vec<String> = g.item_ctx.discovered.iter().cloned().collect();
    discovered.sort();
    opening.insert("unlocked".into(), json!(unlocked));
    opening.insert("discovered".into(), json!(discovered));

    let mut p = Map::new();
    p.insert("schema".into(), json!("public-state/v4"));
    p.insert("phase".into(), json!(phase));
    p.insert("ante".into(), json!(g.ante));
    p.insert("round".into(), json!(g.round.max(0) as u32));
    p.insert("stake".into(), json!(g.stake));
    p.insert("deck".into(), json!(deck_key));
    p.insert(
        "blind_states".into(),
        json!([
            blind_state_name(g.blind_states[0]),
            blind_state_name(g.blind_states[1]),
            blind_state_name(g.blind_states[2]),
        ]),
    );
    p.insert("hands_left".into(), json!(g.hands_left));
    p.insert("discards_left".into(), json!(g.discards_left));
    p.insert("money".into(), json!(g.dollars));
    p.insert("bankrupt_at".into(), json!(g.bankrupt_at));
    p.insert("interest_cap".into(), json!(g.interest_cap));
    p.insert("interest_amount".into(), json!(g.interest_amount));
    p.insert("reroll_cost".into(), json!(g.reroll_cost));
    p.insert("free_rerolls".into(), json!(g.free_rerolls));
    p.insert("hand_limit".into(), json!(g.hand_size));
    p.insert("joker_limit".into(), json!(g.joker_slots));
    p.insert("consumable_limit".into(), json!(g.consumable_slots));
    p.insert("hands_played_total".into(), json!(g.hands_played_total));
    p.insert("unused_discards".into(), json!(g.unused_discards));
    p.insert("skips".into(), json!(g.skips));
    p.insert("temp_handsize".into(), json!(g.temp_handsize));
    p.insert("ecto_minus".into(), json!(g.ecto_minus));
    p.insert("prob_normal".into(), json!(g.prob_normal));
    p.insert("tarot_used".into(), json!(g.tarot_used_total));
    p.insert("planets_used".into(), json!(g.planets_used.len() as u32));
    p.insert("spectral_used".into(), json!(0));
    if let Some(lh) = g.last_hand_played {
        p.insert("last_hand_played".into(), json!(hand_type_name(lh)));
    }
    p.insert("most_played".into(), json!(hand_type_name(g.most_played)));
    if let Some(ref ltp) = g.last_tarot_planet {
        p.insert("last_tarot_planet".into(), json!(ltp));
    }
    p.insert("boss_rerolled".into(), json!(g.boss_rerolled));
    if let Some((id, s)) = g.idol_card {
        p.insert("idol_card".into(), json!({"rank": rank_name(id), "suit": suit_name(s)}));
    }
    if let Some(mr) = g.mail_rank_id {
        p.insert("mail_rank".into(), json!(rank_name(mr)));
    }
    if let Some(asuit) = g.ancient_suit {
        p.insert("ancient_suit".into(), json!(suit_name(asuit)));
    }
    if let Some(csuit) = g.castle_suit {
        p.insert("castle_suit".into(), json!(suit_name(csuit)));
    }
    p.insert("deck_count".into(), json!(deck_cards.len()));
    p.insert("deck_cards".into(), Value::Array(deck_cards));
    p.insert("starting_deck_size".into(), json!(g.starting_deck_size));
    p.insert("joker_count".into(), json!(jokers.len()));
    p.insert("jokers".into(), Value::Array(jokers));
    p.insert("consumables".into(), Value::Array(consumables));
    p.insert("vouchers".into(), json!(vouchers));
    p.insert("tags".into(), json!(tags));
    p.insert("levels".into(), Value::Object(levels));
    p.insert("opening".into(), Value::Object(opening));
    if !g.voucher.is_empty() {
        p.insert("current_voucher".into(), json!(g.voucher));
    }

    let visible_hands = g.levels.visible_hands_pairs_order();

    match g.state {
        State::SelectingHand => {
            let bl = g.blind.as_ref().expect("active blind in SelectingHand");
            p.insert("chips".into(), json!(g.chips));
            p.insert("requirement".into(), json!(bl.chips));
            p.insert("blind_dollars".into(), json!(bl.dollars));
            p.insert("blind".into(), json!(bl.key));
            p.insert("hands_played".into(), json!(g.hands_played_this_round));
            p.insert("discards_used".into(), json!(g.discards_used));
            if let Some(ref boss) = bl.boss {
                p.insert("blind_triggered".into(), json!(boss.triggered));
                p.insert("blind_disabled".into(), json!(boss.disabled));
                let eye: Vec<&str> = ALL_HANDS
                    .iter()
                    .filter(|ht| boss.eye_hands[ht.index()])
                    .map(|ht| hand_type_name(*ht))
                    .collect();
                if !eye.is_empty() {
                    p.insert("eye_hands".into(), json!(eye));
                }
                if let Some(mo) = boss.mouth_only {
                    p.insert("mouth_only".into(), json!(hand_type_name(mo)));
                }
            }
            let cards: Vec<Value> = g.hand.iter().map(|c| card_to_public(c, true)).collect();
            let discarded: Vec<Value> = g
                .discard_pile
                .iter()
                .map(|c| {
                    if c.face_down {
                        json!({"hidden": true, "visible": false})
                    } else {
                        let mut v = card_to_public(c, false);
                        if let Some(o) = v.as_object_mut() {
                            o.insert("hidden".into(), json!(false));
                        }
                        v
                    }
                })
                .collect();
            p.insert("cards".into(), Value::Array(cards));
            p.insert("discarded".into(), Value::Array(discarded));
        }
        State::Shop => {
            if let Some(ref shop) = g.shop {
                let sc: Vec<Value> = shop
                    .jokers
                    .iter()
                    .map(|c| shop_card_to_public(c, &visible_hands))
                    .collect();
                let mut sv = Vec::new();
                if let Some(ref v) = shop.voucher {
                    sv.push(json!({"key": v.center_key, "cost": v.cost}));
                }
                for v in &shop.extra_vouchers {
                    sv.push(json!({"key": v.center_key, "cost": v.cost}));
                }
                let sb: Vec<Value> = shop
                    .boosters
                    .iter()
                    .map(|b| json!({"key": b.center_key, "cost": b.cost, "couponed": b.couponed}))
                    .collect();
                p.insert("shop_cards".into(), Value::Array(sc));
                p.insert("shop_vouchers".into(), Value::Array(sv));
                p.insert("shop_boosters".into(), Value::Array(sb));
            }
        }
        State::PackOpen => {
            if let Some(ref pack) = g.pack {
                p.insert("pack_key".into(), json!(pack.key));
                p.insert("pack_choices_left".into(), json!(pack.choices_left));
                let in_shop = pack.interrupt == State::Shop;
                p.insert("in_shop".into(), json!(in_shop));
                let pc: Vec<Value> = pack
                    .cards
                    .iter()
                    .map(|item| {
                        let mut v = shop_card_to_public(&item.card, &visible_hands);
                        if let Some(o) = v.as_object_mut() {
                            o.remove("cost");
                            o.remove("couponed");
                            if let Some(s) = seal_key(item.seal) {
                                o.insert("seal".into(), json!(s));
                            }
                        }
                        v
                    })
                    .collect();
                p.insert("pack_cards".into(), Value::Array(pc));
                let hand: Vec<Value> = g.hand.iter().map(|c| card_to_public(c, true)).collect();
                p.insert("hand".into(), Value::Array(hand));
                if in_shop {
                    if let Some(ref shop) = g.shop {
                        let sc: Vec<Value> = shop
                            .jokers
                            .iter()
                            .map(|c| shop_card_to_public(c, &visible_hands))
                            .collect();
                        let mut sv = Vec::new();
                        if let Some(ref v) = shop.voucher {
                            sv.push(json!({"key": v.center_key, "cost": v.cost}));
                        }
                        for v in &shop.extra_vouchers {
                            sv.push(json!({"key": v.center_key, "cost": v.cost}));
                        }
                        let sb: Vec<Value> = shop
                            .boosters
                            .iter()
                            .map(|b| json!({"key": b.center_key, "cost": b.cost, "couponed": b.couponed}))
                            .collect();
                        p.insert("shop_cards".into(), Value::Array(sc));
                        p.insert("shop_vouchers".into(), Value::Array(sv));
                        p.insert("shop_boosters".into(), Value::Array(sb));
                    }
                }
            }
        }
        State::BlindSelect | State::RoundEval | State::GameOver => {}
    }

    Value::Object(p)
}

/// Arrange played cards in `g.hand` to match `ordered_positions` (which may be
/// non-ascending when card-order optimization reorders played cards).
fn arrange_play_positions(g: &mut Game, ordered_positions: &[usize]) {
    if ordered_positions.len() <= 1 {
        return;
    }
    let is_sorted = ordered_positions.windows(2).all(|w| w[0] < w[1]);
    if is_sorted {
        return;
    }
    let mut slots = ordered_positions.to_vec();
    slots.sort_unstable();
    let cloned: Vec<Card> = ordered_positions.iter().map(|&idx| g.hand[idx].clone()).collect();
    for (slot, card) in slots.into_iter().zip(cloned.into_iter()) {
        g.hand[slot] = card;
    }
}

fn execute_rec(g: &mut Game, rec: &Recommendation) -> Result<(), String> {
    let ok = match rec.action_type {
        ACTION_SELECT_BLIND => {
            g.select_blind();
            true
        }
        ACTION_SKIP_BLIND => {
            g.skip_blind();
            true
        }
        ACTION_REROLL_BOSS => g.reroll_boss(),
        ACTION_PLAY => {
            if rec.positions.is_empty() {
                return Err("empty play positions".into());
            }
            arrange_play_positions(g, &rec.positions);
            let mut sorted = rec.positions.clone();
            sorted.sort_unstable();
            g.play(sorted);
            true
        }
        ACTION_DISCARD => {
            if rec.positions.is_empty() {
                return Err("empty discard positions".into());
            }
            g.discard(rec.positions.clone());
            true
        }
        ACTION_SELL_JOKER => g.sell_joker(rec.slot.ok_or("missing slot")?),
        ACTION_SELL_CONSUMABLE => g.sell_consumable(rec.slot.ok_or("missing slot")?),
        ACTION_USE_CONSUMABLE => {
            let slot = rec.slot.ok_or("missing slot")?;
            if g.consumables.get(slot).is_some_and(|c| c.key == "c_death") {
                if let [dest, source] = rec.targets.as_slice() {
                    g.arrange_death_targets(*dest, *source);
                }
            }
            g.use_consumable(slot, rec.targets.clone())
        }
        ACTION_BUY_SHOP => {
            let i = rec.slot.ok_or("missing slot")?;
            if i == SHOP_VOUCHER_ROW {
                g.buy_voucher()
            } else if i >= N_SHOP {
                g.buy_voucher_at(1 + (SHOP_VOUCHER_ROW - SHOP_EXTRA_VOUCHER_ROW0) + (i - N_SHOP))
            } else if i >= SHOP_EXTRA_VOUCHER_ROW0
                && i >= g.shop.as_ref().map_or(0, |s| s.jokers.len())
            {
                g.buy_voucher_at(1 + (i - SHOP_EXTRA_VOUCHER_ROW0))
            } else {
                let key = g
                    .shop
                    .as_ref()
                    .and_then(|s| s.jokers.get(i))
                    .ok_or("invalid shop slot")?
                    .center_key
                    .clone();
                match center_set(&key).unwrap_or("Default") {
                    "Joker" => g.buy_joker(i),
                    "Tarot" | "Planet" | "Spectral" => g.buy_consumable(i),
                    _ => g.buy_playing_card(i),
                }
            }
        }
        ACTION_BUY_AND_USE => g.buy_and_use_consumable(rec.slot.ok_or("missing slot")?),
        ACTION_OPEN_PACK => g.buy_pack(rec.slot.ok_or("missing slot")?),
        ACTION_REROLL_SHOP => g.reroll(),
        ACTION_PICK_PACK => {
            let slot = rec.slot.ok_or("missing slot")?;
            if g.pack
                .as_ref()
                .and_then(|p| p.cards.get(slot))
                .is_some_and(|it| it.card.center_key == "c_death")
            {
                if let [dest, source] = rec.targets.as_slice() {
                    g.arrange_death_targets(*dest, *source);
                }
            }
            g.pack_pick(slot, rec.targets.clone())
        }
        ACTION_SKIP_PACK => {
            g.pack_skip();
            true
        }
        ACTION_CASH_OUT => {
            g.cash_out();
            true
        }
        ACTION_NEXT_ROUND => {
            g.end_shop();
            true
        }
        ACTION_MOVE_JOKER => {
            let from = rec.slot.ok_or("missing slot")?;
            let to = rec.move_to.ok_or("missing move_to")?;
            g.move_joker(from, to);
            true
        }
        ACTION_REACH_CODE => {
            let from = rec.slot.ok_or("missing reach slot")?;
            let to = rec.move_to.ok_or("missing reach move_to")?;
            if from < g.hand.len() && to < g.hand.len() && from != to {
                g.hand.swap(from, to);
                true
            } else {
                false
            }
        }
        other => return Err(format!("unsupported action_type {other}")),
    };
    if ok {
        Ok(())
    } else {
        Err(format!("engine rejected action {:?}", rec))
    }
}

#[derive(Debug, Clone, serde::Serialize)]
struct SeedResult {
    seed: u32,
    won: bool,
    ante: u32,
    decisions: usize,
    decision_ms: f64,
    steps: usize,
    abstentions: usize,
    exec_errors: usize,
    step_caps: usize,
    move_joker_actions: usize,
}

#[derive(Debug, Clone, serde::Serialize)]
struct SuiteStats {
    name: &'static str,
    games: usize,
    wins: usize,
    ante_sum: usize,
    decisions: usize,
    decision_ms_sum: f64,
    abstentions: usize,
    exec_errors: usize,
    step_caps: usize,
    move_joker_actions: usize,
    seeds: Vec<SeedResult>,
}

fn run_single_seed(
    policy: &mut OnnxPolicy,
    name: &'static str,
    stake: u8,
    seed_num: u32,
    unlock_mode: UnlockMode,
    opts: AdviseOptions,
) -> SeedResult {
    let seed = format!("{seed_num}");
    let (unlocked_extra, discovered) = unlock_sets_for_seed(&seed, unlock_mode);
    let mut game = Game::new_run_profile_deck(
        &seed,
        None,
        unlocked_extra,
        discovered,
        stake,
        0, // Red Deck
        None,
    );
    game.psychic_steer = false;

    let mut res = SeedResult {
        seed: seed_num,
        won: false,
        ante: 1,
        decisions: 0,
        decision_ms: 0.0,
        steps: 0,
        abstentions: 0,
        exec_errors: 0,
        step_caps: 0,
        move_joker_actions: 0,
    };

    let mut capped = true;
    let mut consec_move_joker = 0usize;
    let mut tracker = JokerMoveTracker::default();
    for step in 1..=MAX_STEPS_PER_GAME {
        if game.won || game.state == State::GameOver {
            capped = false;
            break;
        }
        res.steps = step;
        if game.state == State::RoundEval {
            game.cash_out();
            tracker.reset();
            consec_move_joker = 0;
            continue;
        }

        let payload = game_to_public_v4_json(&game);
        let t0 = Instant::now();
        let joker_moves = tracker.observe(&payload);
        let bundle = match build_from_public_json_with_joker_moves(&payload, joker_moves) {
            Ok(b) => b,
            Err(e) => {
                res.abstentions += 1;
                eprintln!("[{name} seed={seed}] build_from_public_json err: {e}");
                capped = false;
                break;
            }
        };
        let advice = match advise_with_options(policy, &bundle, 3, opts) {
            Ok(a) => a,
            Err(e) => {
                res.abstentions += 1;
                eprintln!("[{name} seed={seed}] advise err: {e}");
                capped = false;
                break;
            }
        };
        let dt_ms = t0.elapsed().as_secs_f64() * 1000.0;
        res.decisions += 1;
        res.decision_ms += dt_ms;

        let Some(rec) = advice.recommendations.first() else {
            res.abstentions += 1;
            capped = false;
            break;
        };
        if rec.action_type == ACTION_MOVE_JOKER {
            res.move_joker_actions += 1;
            consec_move_joker += 1;
            if consec_move_joker >= 8 {
                // Guaranteed deterministic Move Joker infinite loop (move_budget is 3).
                break;
            }
        } else {
            consec_move_joker = 0;
        }
        if let Err(e) = execute_rec(&mut game, rec) {
            res.exec_errors += 1;
            eprintln!(
                "[{name} seed={seed} ante={} state={:?}] exec err: {e}",
                game.ante, game.state
            );
            capped = false;
            break;
        }
    }

    if capped && !game.won && game.state != State::GameOver {
        res.step_caps += 1;
    }
    res.won = game.won;
    res.ante = game.ante.max(1) as u32;
    res
}

fn unlock_sets_for_seed(seed: &str, mode: UnlockMode) -> (HashSet<String>, HashSet<String>) {
    let keys = catalog::unlockable_joker_keys();
    let vkeys = catalog::unlockable_voucher_keys();
    let tcenters = catalog::discoverable_tag_centers();
    let mut groups = select_unlock_groups(seed, mode, 0.25, 0.25, &[keys.len(), vkeys.len(), tcenters.len()]);
    let tag_bits = groups.pop().unwrap();
    let voucher_bits = groups.pop().unwrap();
    let joker_bits = groups.pop().unwrap();
    let mut unlocked_extra: HashSet<String> = keys
        .iter()
        .zip(joker_bits.iter())
        .filter(|(_, &b)| b)
        .map(|(&k, _)| k.to_string())
        .collect();
    unlocked_extra.extend(
        vkeys
            .iter()
            .zip(voucher_bits.iter())
            .filter(|(_, &b)| b)
            .map(|(&k, _)| k.to_string()),
    );
    let discovered: HashSet<String> = tcenters
        .iter()
        .zip(tag_bits.iter())
        .filter(|(_, &b)| b)
        .map(|(&k, _)| k.to_string())
        .collect();
    (unlocked_extra, discovered)
}

fn run_suite(
    policies: &mut [OnnxPolicy],
    name: &'static str,
    stake: u8,
    seeds: std::ops::Range<u32>,
    unlock_mode: UnlockMode,
    opts: AdviseOptions,
) -> SuiteStats {
    let seed_list: Vec<u32> = seeds.collect();
    let total_games = seed_list.len();
    let mut stats = SuiteStats {
        name,
        games: 0,
        wins: 0,
        ante_sum: 0,
        decisions: 0,
        decision_ms_sum: 0.0,
        abstentions: 0,
        exec_errors: 0,
        step_caps: 0,
        move_joker_actions: 0,
        seeds: Vec::with_capacity(total_games),
    };
    if total_games == 0 {
        return stats;
    }

    let n_workers = policies.len().clamp(1, total_games);
    let next_idx = AtomicUsize::new(0);
    let progress = Mutex::new((0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize));
    let mut results: Vec<SeedResult> = Vec::with_capacity(total_games);

    if n_workers == 1 {
        for &seed_num in &seed_list {
            let r = run_single_seed(&mut policies[0], name, stake, seed_num, unlock_mode, opts);
            let mut p = progress.lock().unwrap();
            p.0 += 1;
            if r.won {
                p.1 += 1;
            }
            p.2 += r.ante as usize;
            p.3 += r.decisions;
            p.4 += r.move_joker_actions;
            p.5 += r.step_caps;
            p.6 += r.exec_errors + r.abstentions;
            if p.0 % 16 == 0 || p.0 == total_games {
                eprintln!(
                    "  [{name}] {}/{total_games} done: wins={} ({:.1}%) mean_ante={:.2} decs={} move_joker={} loop_caps={} errs={}",
                    p.0,
                    p.1,
                    100.0 * (p.1 as f64) / (p.0.max(1) as f64),
                    p.2 as f64 / p.0 as f64,
                    p.3,
                    p.4,
                    p.5,
                    p.6,
                );
            }
            results.push(r);
        }
    } else {
        let collected = Mutex::new(Vec::<SeedResult>::with_capacity(total_games));
        std::thread::scope(|s| {
            for policy in policies.iter_mut().take(n_workers) {
                let next_idx = &next_idx;
                let seed_list = &seed_list;
                let progress = &progress;
                let collected = &collected;
                s.spawn(move || {
                    loop {
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        if idx >= total_games {
                            break;
                        }
                        let seed_num = seed_list[idx];
                        let r = run_single_seed(policy, name, stake, seed_num, unlock_mode, opts);
                        {
                            let mut p = progress.lock().unwrap();
                            p.0 += 1;
                            if r.won {
                                p.1 += 1;
                            }
                            p.2 += r.ante as usize;
                            p.3 += r.decisions;
                            p.4 += r.move_joker_actions;
                            p.5 += r.step_caps;
                            p.6 += r.exec_errors + r.abstentions;
                            if p.0 % 32 == 0 || p.0 == total_games {
                                eprintln!(
                                    "  [{name}] {}/{total_games} done: wins={} ({:.1}%) mean_ante={:.2} decs={} move_joker={} loop_caps={} errs={}",
                                    p.0,
                                    p.1,
                                    100.0 * (p.1 as f64) / (p.0.max(1) as f64),
                                    p.2 as f64 / p.0 as f64,
                                    p.3,
                                    p.4,
                                    p.5,
                                    p.6,
                                );
                            }
                        }
                        collected.lock().unwrap().push(r);
                    }
                });
            }
        });
        results = collected.into_inner().unwrap();
        results.sort_by_key(|r| r.seed);
    }

    for r in &results {
        stats.games += 1;
        if r.won {
            stats.wins += 1;
        }
        stats.ante_sum += r.ante as usize;
        stats.decisions += r.decisions;
        stats.decision_ms_sum += r.decision_ms;
        stats.abstentions += r.abstentions;
        stats.exec_errors += r.exec_errors;
        if r.step_caps > 0 && stats.step_caps == 0 {
            eprintln!("[{name} seed={} step={}] unfinished run: step cap", r.seed, r.steps);
        }
        stats.step_caps += r.step_caps;
        stats.move_joker_actions += r.move_joker_actions;
    }
    stats.seeds = results;
    stats
}

#[derive(Debug, Default, Clone, PartialEq)]
struct GateThresholds {
    /// Minimum White Stake win rate in percent (`0.0..=100.0`).
    min_white_wr_pct: Option<f64>,
    /// Minimum Gold Stake win rate in percent (`0.0..=100.0`).
    min_gold_wr_pct: Option<f64>,
    max_exec_errors: Option<usize>,
    max_abstains: Option<usize>,
    max_step_caps: Option<usize>,
}

impl GateThresholds {
    fn is_any_set(&self) -> bool {
        self.min_white_wr_pct.is_some()
            || self.min_gold_wr_pct.is_some()
            || self.max_exec_errors.is_some()
            || self.max_abstains.is_some()
            || self.max_step_caps.is_some()
    }
}

#[derive(Debug, Clone)]
struct CliArgs {
    model_path: Option<PathBuf>,
    n_white: u32,
    n_gold: u32,
    seed_offset: u32,
    workers: usize,
    out_json: Option<PathBuf>,
    unlock_mode: UnlockMode,
    use_solvers: bool,
    use_search: bool,
    use_search_two_hand: bool,
    use_search_tactician: bool,
    use_search_shop_rerank: bool,
    gate: GateThresholds,
}

impl CliArgs {
    fn advise_options(&self) -> AdviseOptions {
        AdviseOptions {
            use_solvers: self.use_solvers,
            use_search: self.use_search,
            use_search_two_hand: self.use_search_two_hand,
            use_search_tactician: self.use_search_tactician,
            use_search_shop_rerank: self.use_search_shop_rerank,
        }
    }

    fn mode_label(&self) -> String {
        let base = if self.use_solvers {
            "with-solvers"
        } else {
            "pure-policy"
        };
        let opts = self.advise_options();
        let s3a = opts.search_two_hand_enabled();
        let s3b = opts.search_tactician_enabled();
        let s3c = opts.search_shop_rerank_enabled();
        match (s3a, s3b, s3c) {
            (false, false, false) => base.to_string(),
            (true, true, true) => format!("{base}+search"),
            _ => {
                let mut parts = Vec::new();
                if s3a {
                    parts.push("3a");
                }
                if s3b {
                    parts.push("3b");
                }
                if s3c {
                    parts.push("3c");
                }
                format!("{base}+{}", parts.join("+"))
            }
        }
    }
}

/// Parse a win-rate threshold as either a fraction (`0.0..=1.0`, e.g. `0.85` -> `85.0%`)
/// or a percentage (`(1.0..=100.0]`, e.g. `85` -> `85.0%`).
fn parse_wr_threshold(raw: &str) -> Result<f64, String> {
    let val: f64 = raw
        .parse()
        .map_err(|e| format!("invalid win-rate threshold '{raw}': {e}"))?;
    if !val.is_finite() || val < 0.0 || val > 100.0 {
        return Err(format!(
            "win-rate threshold '{raw}' out of range (expected 0.0..=1.0 or 0..=100)"
        ));
    }
    if val <= 1.0 {
        Ok(val * 100.0)
    } else {
        Ok(val)
    }
}

fn parse_cli_args<I: IntoIterator<Item = String>>(iter: I) -> Result<CliArgs, String> {
    let defaults = AdviseOptions::default();
    let mut cfg = CliArgs {
        model_path: None,
        n_white: 32,
        n_gold: 32,
        seed_offset: 0,
        workers: 1,
        out_json: None,
        unlock_mode: UnlockMode::Random,
        use_solvers: defaults.use_solvers,
        use_search: defaults.use_search,
        use_search_two_hand: defaults.use_search_two_hand,
        use_search_tactician: defaults.use_search_tactician,
        use_search_shop_rerank: defaults.use_search_shop_rerank,
        gate: GateThresholds::default(),
    };

    let mut args = iter.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model" => {
                let path = args.next().ok_or("--model requires a path")?;
                if path.is_empty() || path.starts_with("--") || cfg.model_path.is_some() {
                    return Err("provide exactly one --model path".into());
                }
                cfg.model_path = Some(PathBuf::from(path));
            }
            "--white" => {
                cfg.n_white = args
                    .next()
                    .ok_or("--white requires a number")?
                    .parse()
                    .map_err(|e| format!("invalid --white: {e}"))?;
            }
            "--gold" => {
                cfg.n_gold = args
                    .next()
                    .ok_or("--gold requires a number")?
                    .parse()
                    .map_err(|e| format!("invalid --gold: {e}"))?;
            }
            "--seed-offset" => {
                cfg.seed_offset = args
                    .next()
                    .ok_or("--seed-offset requires a number")?
                    .parse()
                    .map_err(|e| format!("invalid --seed-offset: {e}"))?;
            }
            "--workers" => {
                let raw = args.next().ok_or("--workers requires a number")?;
                let w: usize = raw
                    .parse()
                    .map_err(|e| format!("invalid --workers '{raw}': {e}"))?;
                if w == 0 || w > 16 {
                    return Err(format!("--workers '{raw}' out of range (expected 1..=16)"));
                }
                cfg.workers = w;
            }
            "--out-json" => {
                cfg.out_json = Some(PathBuf::from(
                    args.next().ok_or("--out-json requires a path")?,
                ));
            }
            "--unlocks" => {
                let val = args.next().ok_or("--unlocks requires fresh|random|full")?;
                cfg.unlock_mode = match val.as_str() {
                    "fresh" => UnlockMode::Fresh,
                    "random" => UnlockMode::Random,
                    "full" => UnlockMode::Full,
                    other => {
                        return Err(format!(
                            "unknown --unlocks mode '{other}' (expected fresh|random|full)"
                        ));
                    }
                };
            }
            "--pure-policy" => {
                cfg.use_solvers = false;
                cfg.use_search = false;
                cfg.use_search_two_hand = false;
                cfg.use_search_tactician = false;
                cfg.use_search_shop_rerank = false;
            }
            "--with-solvers" => cfg.use_solvers = true,
            "--with-search" => cfg.use_search = true,
            "--no-search" => {
                cfg.use_search = false;
                cfg.use_search_two_hand = false;
                cfg.use_search_tactician = false;
                cfg.use_search_shop_rerank = false;
            }
            "--search-3a" => cfg.use_search_two_hand = true,
            "--search-3b" => cfg.use_search_tactician = true,
            "--search-3c" => cfg.use_search_shop_rerank = true,
            "--min-white-wr" => {
                let raw = args.next().ok_or("--min-white-wr requires a value")?;
                cfg.gate.min_white_wr_pct = Some(parse_wr_threshold(&raw)?);
            }
            "--min-gold-wr" => {
                let raw = args.next().ok_or("--min-gold-wr requires a value")?;
                cfg.gate.min_gold_wr_pct = Some(parse_wr_threshold(&raw)?);
            }
            "--max-exec-errors" => {
                let raw = args.next().ok_or("--max-exec-errors requires a count")?;
                cfg.gate.max_exec_errors = Some(
                    raw.parse()
                        .map_err(|e| format!("invalid --max-exec-errors '{raw}': {e}"))?,
                );
            }
            "--max-abstains" => {
                let raw = args.next().ok_or("--max-abstains requires a count")?;
                cfg.gate.max_abstains = Some(
                    raw.parse()
                        .map_err(|e| format!("invalid --max-abstains '{raw}': {e}"))?,
                );
            }
            "--max-step-caps" | "--max-loops" => {
                let raw = args.next().ok_or("--max-step-caps requires a count")?;
                cfg.gate.max_step_caps = Some(
                    raw.parse()
                        .map_err(|e| format!("invalid --max-step-caps '{raw}': {e}"))?,
                );
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(cfg)
}

fn evaluate_gate(
    gate: &GateThresholds,
    white: &SuiteStats,
    gold: &SuiteStats,
) -> Result<(), Vec<String>> {
    let mut failures: Vec<String> = Vec::new();
    if let Some(min_wr) = gate.min_white_wr_pct {
        if white.games == 0 {
            failures.push("--min-white-wr set but --white is 0".into());
        } else {
            let wr = 100.0 * (white.wins as f64) / (white.games as f64);
            if wr + 1e-9 < min_wr {
                failures.push(format!("White WR {wr:.1}% < min {min_wr:.1}%"));
            }
        }
    }
    if let Some(min_wr) = gate.min_gold_wr_pct {
        if gold.games == 0 {
            failures.push("--min-gold-wr set but --gold is 0".into());
        } else {
            let wr = 100.0 * (gold.wins as f64) / (gold.games as f64);
            if wr + 1e-9 < min_wr {
                failures.push(format!("Gold WR {wr:.1}% < min {min_wr:.1}%"));
            }
        }
    }
    let total_exec_errors = white.exec_errors + gold.exec_errors;
    if let Some(max_err) = gate.max_exec_errors {
        if total_exec_errors > max_err {
            failures.push(format!("exec_errors {total_exec_errors} > max {max_err}"));
        }
    }
    let total_abstains = white.abstentions + gold.abstentions;
    if let Some(max_abs) = gate.max_abstains {
        if total_abstains > max_abs {
            failures.push(format!("abstains {total_abstains} > max {max_abs}"));
        }
    }
    let total_step_caps = white.step_caps + gold.step_caps;
    if let Some(max_caps) = gate.max_step_caps {
        if total_step_caps > max_caps {
            failures.push(format!("step_caps {total_step_caps} > max {max_caps}"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures)
    }
}

fn write_json_report(
    path: &Path,
    mode_label: &str,
    unlock_label: &str,
    seed_offset: u32,
    workers: usize,
    wall_secs: f64,
    white: &SuiteStats,
    gold: &SuiteStats,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create directory '{}': {e}", parent.display()))?;
        }
    }
    let payload = json!({
        "mode": mode_label,
        "unlocks": unlock_label,
        "seed_offset": seed_offset,
        "workers": workers,
        "wall_secs": wall_secs,
        "white": white,
        "gold": gold,
    });
    let text = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("failed to serialize benchmark JSON: {e}"))?;
    fs::write(path, text)
        .map_err(|e| format!("failed to write '{}': {e}", path.display()))
}

fn main() {
    let cfg = match parse_cli_args(std::env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("argument error: {e}");
            std::process::exit(2);
        }
    };

    let Some(model) = cfg.model_path.clone().or_else(|| {
        std::env::var_os("BALATRO_COACH_MODEL").map(PathBuf::from)
    }) else {
        eprintln!("argument error: provide --model or set BALATRO_COACH_MODEL");
        std::process::exit(2);
    };
    if !model.is_file() {
        eprintln!("argument error: model not found: {}", model.display());
        std::process::exit(2);
    }
    let mode_label = cfg.mode_label();
    let unlock_label = match cfg.unlock_mode {
        UnlockMode::Fresh => "fresh",
        UnlockMode::Random => "random",
        UnlockMode::Full => "full",
    };
    let opts = cfg.advise_options();

    let max_suite_games = cfg.n_white.max(cfg.n_gold) as usize;
    let n_policies = cfg.workers.min(max_suite_games.max(1));
    let mut policies: Vec<OnnxPolicy> = (0..n_policies)
        .map(|_| OnnxPolicy::load(&model).expect("load ONNX model"))
        .collect();
    let t_all = Instant::now();

    let white_start = 1000 + cfg.seed_offset;
    let gold_start = 2000 + cfg.seed_offset;
    let white = run_suite(
        &mut policies,
        "White",
        1,
        white_start..white_start + cfg.n_white,
        cfg.unlock_mode,
        opts,
    );
    let gold = run_suite(
        &mut policies,
        "Gold",
        8,
        gold_start..gold_start + cfg.n_gold,
        cfg.unlock_mode,
        opts,
    );
    let wall_secs = t_all.elapsed().as_secs_f64();

    println!(
        "=== Paired Fixed-Seed Benchmark [{mode_label}, unlocks={unlock_label}, offset={}, workers={}] ({:.1}s) ===",
        cfg.seed_offset,
        n_policies,
        wall_secs
    );
    if gold.games > 0 && cfg.gate.min_gold_wr_pct.is_none() {
        println!("Gold WR is observational (no --min-gold-wr floor).");
    }
    for s in [&white, &gold] {
        if s.games == 0 {
            continue;
        }
        let wr = 100.0 * (s.wins as f64) / (s.games as f64);
        let mean_ante = (s.ante_sum as f64) / (s.games as f64);
        let mean_ms = s.decision_ms_sum / (s.decisions.max(1) as f64);
        println!(
            "{:<5} | WR: {:3}/{} ({:5.1}%) | mean ante: {:.2} | mean ms/dec: {:.2} | decs: {} | move_joker: {} | abstains: {} | exec_errs: {} | step_caps: {}",
            s.name,
            s.wins,
            s.games,
            wr,
            mean_ante,
            mean_ms,
            s.decisions,
            s.move_joker_actions,
            s.abstentions,
            s.exec_errors,
            s.step_caps,
        );
    }

    if let Some(ref out_path) = cfg.out_json {
        if let Err(e) = write_json_report(
            out_path,
            &mode_label,
            unlock_label,
            cfg.seed_offset,
            n_policies,
            wall_secs,
            &white,
            &gold,
        ) {
            eprintln!("error writing JSON report: {e}");
            std::process::exit(2);
        }
    }

    if cfg.gate.is_any_set() {
        match evaluate_gate(&cfg.gate, &white, &gold) {
            Ok(()) => {
                println!("GATE PASS: all regression thresholds satisfied");
            }
            Err(failures) => {
                for f in &failures {
                    eprintln!("GATE FAIL: {f}");
                }
                std::process::exit(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_stats(name: &'static str, games: usize, wins: usize) -> SuiteStats {
        SuiteStats {
            name,
            games,
            wins,
            ante_sum: games * 8,
            decisions: games * 100,
            decision_ms_sum: games as f64 * 100.0,
            abstentions: 0,
            exec_errors: 0,
            step_caps: 0,
            move_joker_actions: 0,
            seeds: Vec::new(),
        }
    }

    #[test]
    fn parses_wr_thresholds_as_fraction_or_percent() {
        assert!((parse_wr_threshold("0.85").unwrap() - 85.0).abs() < 1e-9);
        assert!((parse_wr_threshold("1.0").unwrap() - 100.0).abs() < 1e-9);
        assert!((parse_wr_threshold("0.0").unwrap() - 0.0).abs() < 1e-9);
        assert!((parse_wr_threshold("85").unwrap() - 85.0).abs() < 1e-9);
        assert!((parse_wr_threshold("22.5").unwrap() - 22.5).abs() < 1e-9);
        assert!(parse_wr_threshold("-0.1").is_err());
        assert!(parse_wr_threshold("101").is_err());
        assert!(parse_wr_threshold("NaN").is_err());
    }

    #[test]
    fn rejects_extra_arguments_and_ambiguous_model_paths() {
        assert!(parse_cli_args(["--ignored".into()]).is_err());
        assert!(parse_cli_args(["--model".into(), "--with-solvers".into()]).is_err());
        assert!(parse_cli_args(["--model".into(), "a.onnx".into(), "b.onnx".into()]).is_err());
    }

    #[test]
    fn parses_gate_and_search_cli_flags() {
        let args: Vec<String> = [
            "--white",
            "32",
            "--gold",
            "64",
            "--unlocks",
            "random",
            "--with-solvers",
            "--with-search",
            "--min-white-wr",
            "0.85",
            "--min-gold-wr",
            "20",
            "--max-exec-errors",
            "0",
            "--max-abstains",
            "0",
            "--max-step-caps",
            "0",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let cfg = parse_cli_args(args).expect("parse cli args");
        assert_eq!(cfg.n_white, 32);
        assert_eq!(cfg.n_gold, 64);
        assert!(cfg.use_solvers);
        assert!(cfg.use_search);
        assert_eq!(cfg.gate.min_white_wr_pct, Some(85.0));
        assert_eq!(cfg.gate.min_gold_wr_pct, Some(20.0));
        assert_eq!(cfg.gate.max_exec_errors, Some(0));
        assert_eq!(cfg.gate.max_abstains, Some(0));
        assert_eq!(cfg.gate.max_step_caps, Some(0));
    }

    #[test]
    fn release_gate_rejects_a_single_cap_without_imposing_a_gold_floor() {
        let mut gate = GateThresholds {
            min_white_wr_pct: Some(85.0),
            max_exec_errors: Some(0),
            max_abstains: Some(0),
            max_step_caps: Some(0),
            ..Default::default()
        };
        let white = dummy_stats("White", 32, 28);
        let mut gold = dummy_stats("Gold", 64, 0);
        assert_eq!(evaluate_gate(&gate, &white, &gold), Ok(()));
        gold.step_caps = 1;
        assert_eq!(evaluate_gate(&gate, &white, &gold).unwrap_err(), ["step_caps 1 > max 0"]);
        gold.step_caps = 0;
        gate.min_gold_wr_pct = Some(1.0);
        assert!(evaluate_gate(&gate, &white, &gold).is_err());
    }

    #[test]
    fn evaluate_gate_passes_and_fails_with_clear_messages() {
        let gate = GateThresholds {
            min_white_wr_pct: Some(85.0),
            min_gold_wr_pct: Some(20.0),
            max_exec_errors: Some(0),
            max_abstains: Some(0),
            max_step_caps: Some(0),
        };
        let white_ok = dummy_stats("White", 32, 30); // 93.75%
        let gold_ok = dummy_stats("Gold", 64, 16); // 25.0%
        assert!(evaluate_gate(&gate, &white_ok, &gold_ok).is_ok());

        let mut white_bad = dummy_stats("White", 32, 24); // 75.0%
        white_bad.exec_errors = 1;
        let mut gold_bad = dummy_stats("Gold", 64, 10); // 15.6%
        gold_bad.abstentions = 2;
        gold_bad.step_caps = 1;
        let errs = evaluate_gate(&gate, &white_bad, &gold_bad).unwrap_err();
        assert_eq!(errs.len(), 5);
        assert!(errs[0].contains("White WR"));
        assert!(errs[1].contains("Gold WR"));
        assert!(errs[2].contains("exec_errors"));
        assert_eq!(errs[3], "abstains 2 > max 0");
        assert_eq!(errs[4], "step_caps 1 > max 0");
    }

    #[test]
    fn parses_granular_search_and_parallel_cli_flags() {
        let args: Vec<String> = [
            "--white",
            "0",
            "--gold",
            "512",
            "--seed-offset",
            "128",
            "--workers",
            "4",
            "--with-solvers",
            "--search-3a",
            "--search-3b",
            "--out-json",
            "/tmp/bench.json",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let cfg = parse_cli_args(args).expect("parse granular args");
        assert_eq!(cfg.n_white, 0);
        assert_eq!(cfg.n_gold, 512);
        assert_eq!(cfg.seed_offset, 128);
        assert_eq!(cfg.workers, 4);
        assert_eq!(cfg.out_json, Some(PathBuf::from("/tmp/bench.json")));
        assert!(cfg.use_solvers);
        assert!(!cfg.use_search);
        assert!(cfg.use_search_two_hand);
        assert!(cfg.use_search_tactician);
        assert!(!cfg.use_search_shop_rerank);
        assert_eq!(cfg.mode_label(), "with-solvers+3a+3b");

        let cleared: Vec<String> = ["--search-3a", "--search-3c", "--no-search"]
            .into_iter()
            .map(String::from)
            .collect();
        let cfg_cleared = parse_cli_args(cleared).expect("parse cleared args");
        assert_eq!(cfg_cleared.mode_label(), "with-solvers");
        assert!(!cfg_cleared.advise_options().search_two_hand_enabled());
        assert!(!cfg_cleared.advise_options().search_shop_rerank_enabled());

        assert!(parse_cli_args(["--workers".into(), "0".into()]).is_err());
        assert!(parse_cli_args(["--workers".into(), "17".into()]).is_err());
    }
}
