//! Paired fixed-seed strength benchmark for the real `balatro-coach` decision path:
//! `public-state/v4` JSON -> `build_from_public_json` -> `advisor::advise` -> `balatro_engine::Game`.
//!
//! Evaluates:
//! - 32 White Stake seeds (Red Deck, seeds 1000..1032)
//! - 32 Gold Stake seeds  (Red Deck, seeds 2000..2032)

use std::collections::HashSet;
use std::path::PathBuf;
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

const DEFAULT_MODEL_PATH: &str =
    "/Users/alexfurrier/Library/Application Support/Balatro/Mods/BalatroCoach/native/balatro-coach-SP320M.onnx";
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
    policy: &mut OnnxPolicy,
    name: &'static str,
    stake: u8,
    seeds: std::ops::Range<u32>,
    unlock_mode: UnlockMode,
    opts: AdviseOptions,
) -> SuiteStats {
    let total_games = seeds.len();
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
    };

    for seed_num in seeds {
        stats.games += 1;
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

        let mut capped = true;
        let mut consec_move_joker = 0usize;
        let mut tracker = JokerMoveTracker::default();
        for _step in 0..MAX_STEPS_PER_GAME {
            if game.won || game.state == State::GameOver {
                capped = false;
                break;
            }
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
                    stats.abstentions += 1;
                    if stats.abstentions <= 5 {
                        eprintln!("[{name} seed={seed}] build_from_public_json err: {e}");
                    }
                    capped = false;
                    break;
                }
            };
            let advice = match advise_with_options(policy, &bundle, 3, opts) {
                Ok(a) => a,
                Err(e) => {
                    stats.abstentions += 1;
                    if stats.abstentions <= 5 {
                        eprintln!("[{name} seed={seed}] advise err: {e}");
                    }
                    capped = false;
                    break;
                }
            };
            let dt_ms = t0.elapsed().as_secs_f64() * 1000.0;
            stats.decisions += 1;
            stats.decision_ms_sum += dt_ms;

            let Some(rec) = advice.recommendations.first() else {
                stats.abstentions += 1;
                capped = false;
                break;
            };
            if rec.action_type == ACTION_MOVE_JOKER {
                stats.move_joker_actions += 1;
                consec_move_joker += 1;
                if consec_move_joker >= 8 {
                    // Guaranteed deterministic Move Joker infinite loop (move_budget is 3).
                    break;
                }
            } else {
                consec_move_joker = 0;
            }
            if let Err(e) = execute_rec(&mut game, rec) {
                stats.exec_errors += 1;
                if stats.exec_errors <= 5 {
                    eprintln!(
                        "[{name} seed={seed} ante={} state={:?}] exec err: {e}",
                        game.ante, game.state
                    );
                }
                capped = false;
                break;
            }
        }

        if capped && !game.won && game.state != State::GameOver {
            stats.step_caps += 1;
        }
        if game.won {
            stats.wins += 1;
        }
        stats.ante_sum += game.ante.max(1) as usize;
        if stats.games % 16 == 0 || stats.games == total_games {
            eprintln!(
                "  [{name}] {}/{total_games} done: wins={} ({:.1}%) mean_ante={:.2} decs={} move_joker={} loop_caps={} errs={}",
                stats.games,
                stats.wins,
                100.0 * (stats.wins as f64) / (stats.games.max(1) as f64),
                stats.ante_sum as f64 / stats.games as f64,
                stats.decisions,
                stats.move_joker_actions,
                stats.step_caps,
                stats.exec_errors + stats.abstentions,
            );
        }
    }

    stats
}

fn main() {
    let mut model_path = PathBuf::from(DEFAULT_MODEL_PATH);
    let mut n_white: u32 = 32;
    let mut n_gold: u32 = 32;
    let mut unlock_mode = UnlockMode::Random;
    let mut use_solvers = true;
    let mut min_white_wr: Option<f64> = None;
    let mut min_gold_wr: Option<f64> = None;
    let mut max_exec_errors: Option<usize> = None;
    let mut max_abstains: Option<usize> = None;
    let mut max_loops: Option<usize> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model" => {
                model_path = PathBuf::from(args.next().expect("--model requires a path"));
            }
            "--white" => {
                n_white = args.next().expect("--white requires a number").parse().expect("valid u32");
            }
            "--gold" => {
                n_gold = args.next().expect("--gold requires a number").parse().expect("valid u32");
            }
            "--unlocks" => {
                let val = args.next().expect("--unlocks requires fresh|random|full");
                unlock_mode = match val.as_str() {
                    "fresh" => UnlockMode::Fresh,
                    "random" => UnlockMode::Random,
                    "full" => UnlockMode::Full,
                    other => panic!("unknown --unlocks mode '{other}' (expected fresh|random|full)"),
                };
            }
            "--pure-policy" => use_solvers = false,
            "--with-solvers" => use_solvers = true,
            "--min-white-wr" => {
                min_white_wr = Some(
                    args.next()
                        .expect("--min-white-wr requires a percentage")
                        .parse()
                        .expect("valid f64"),
                );
            }
            "--min-gold-wr" => {
                min_gold_wr = Some(
                    args.next()
                        .expect("--min-gold-wr requires a percentage")
                        .parse()
                        .expect("valid f64"),
                );
            }
            "--max-exec-errors" => {
                max_exec_errors = Some(
                    args.next()
                        .expect("--max-exec-errors requires a count")
                        .parse()
                        .expect("valid usize"),
                );
            }
            "--max-abstains" => {
                max_abstains = Some(
                    args.next()
                        .expect("--max-abstains requires a count")
                        .parse()
                        .expect("valid usize"),
                );
            }
            "--max-loops" => {
                max_loops = Some(
                    args.next()
                        .expect("--max-loops requires a count")
                        .parse()
                        .expect("valid usize"),
                );
            }
            other if !other.starts_with("--") => {
                model_path = PathBuf::from(other);
            }
            other => panic!("unknown argument: {other}"),
        }
    }

    let mode_label = if use_solvers { "with-solvers" } else { "pure-policy" };
    let unlock_label = match unlock_mode {
        UnlockMode::Fresh => "fresh",
        UnlockMode::Random => "random",
        UnlockMode::Full => "full",
    };
    let opts = AdviseOptions { use_solvers };

    let mut policy = OnnxPolicy::load(&model_path).expect("load ONNX model");
    let t_all = Instant::now();

    let white = run_suite(&mut policy, "White", 1, 1000..1000 + n_white, unlock_mode, opts);
    let gold = run_suite(&mut policy, "Gold", 8, 2000..2000 + n_gold, unlock_mode, opts);

    println!(
        "=== Paired Fixed-Seed Benchmark [{mode_label}, unlocks={unlock_label}] ({:.1}s) ===",
        t_all.elapsed().as_secs_f64()
    );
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

    let any_gate = min_white_wr.is_some()
        || min_gold_wr.is_some()
        || max_exec_errors.is_some()
        || max_abstains.is_some()
        || max_loops.is_some();

    if any_gate {
        let mut failures: Vec<String> = Vec::new();
        if let Some(min_wr) = min_white_wr {
            if white.games == 0 {
                failures.push("--min-white-wr set but --white is 0".into());
            } else {
                let wr = 100.0 * (white.wins as f64) / (white.games as f64);
                if wr + 1e-9 < min_wr {
                    failures.push(format!("White WR {wr:.1}% < min {min_wr:.1}%"));
                }
            }
        }
        if let Some(min_wr) = min_gold_wr {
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
        if let Some(max_err) = max_exec_errors {
            if total_exec_errors > max_err {
                failures.push(format!("exec_errors {total_exec_errors} > max {max_err}"));
            }
        }
        let total_abstains = white.abstentions + gold.abstentions;
        if let Some(max_abs) = max_abstains {
            if total_abstains > max_abs {
                failures.push(format!("abstains {total_abstains} > max {max_abs}"));
            }
        }
        let total_loops = white.step_caps + gold.step_caps;
        if let Some(max_l) = max_loops {
            if total_loops > max_l {
                failures.push(format!("loop/step_caps {total_loops} > max {max_l}"));
            }
        }
        if !failures.is_empty() {
            for f in &failures {
                eprintln!("GATE FAIL: {f}");
            }
            std::process::exit(1);
        }
        println!("GATE PASS: all regression thresholds satisfied");
    }
}
