//! Headless multi-game simulation stress test.
//!
//! Plays through 40+ seeded games across multiple decks, stakes, blinds, shops,
//! booster packs, vouchers, jokers, consumables, boss blinds, and Orbital Tags,
//! serializing every decision step into the exact `public-state/v4` wire format
//! emitted by `mod/BalatroCoach/public.lua` and feeding it through
//! `build_from_public_json` (and `format_cash_out` on RoundEval).
//!
//! Verifies zero unexpected abstentions or errors on valid public states.

use std::collections::HashSet;

use balatro_coach::hint::{format_cash_out, is_round_eval};
use balatro_coach_obs::core::{Action, EnvConfig, EnvCore};
use balatro_coach_obs::json_input::{build_from_public_json, CoachPhase};
use balatro_coach_obs::subsets;
use balatro_coach_obs::tensors::CoachMasks;
use balatro_engine::card::{Card, Edition, Enhancement, Seal, Suit};
use balatro_engine::content;
use balatro_engine::game::{BlindState, Game, State};
use balatro_engine::hand_eval::HandType;
use balatro_engine::item_gen::{self, GenCard};
use serde_json::{json, Map, Value};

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

/// Mirror `mod/BalatroCoach/public.lua` serialization for a live `Game`.
/// Crucially, when `!game.orbital_drawn()` (e.g., post-boss Shop before
/// BlindSelect UI is built), `orbital_small` and `orbital_big` are omitted,
/// matching vanilla Balatro's exact runtime behavior!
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

    // Mirror vanilla Balatro: G.GAME.orbital_choices[ante] is only populated once
    // BlindSelect UI has been built (g.orbital_drawn()).
    let mut opening = Map::new();
    opening.insert("boss".into(), json!(g.boss));
    opening.insert("small_tag".into(), json!(g.tag_small));
    opening.insert("big_tag".into(), json!(g.tag_big));
    if g.orbital_drawn() {
        opening.insert("orbital_small".into(), json!(hand_type_name(g.orbital_choices[0])));
        opening.insert("orbital_big".into(), json!(hand_type_name(g.orbital_choices[1])));
    }
    opening.insert("unlocked".into(), json!([]));
    opening.insert("discovered".into(), json!([]));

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

/// Deterministic auto-player policy that explores all 4 phases (Playing, Shop,
/// BlindSelect including Skip for Orbital/other tags, Booster Packs, Vouchers,
/// Jokers, Consumables) using the exact legal masks produced by `EnvCore`.
fn pick_auto_action(env: &EnvCore, step_idx: usize) -> Option<Action> {
    let m = CoachMasks::from(&env.masks());
    let tm = m.effective_type_mask();
    let perm = env.hand_perm();
    let table = subsets::table();

    match env.game.state {
        State::RoundEval => Some(Action::CashOut),
        State::BlindSelect => {
            // Skip occasionally (especially on Orbital Tag or every 5th blind) to exercise tags.
            let is_orbital_on_deck = match env.game.blind_on_deck {
                balatro_engine::game::BlindKind::Small => env.game.tag_small == "tag_orbital",
                balatro_engine::game::BlindKind::Big => env.game.tag_big == "tag_orbital",
                balatro_engine::game::BlindKind::Boss => false,
            };
            if tm[1] && (is_orbital_on_deck || step_idx.is_multiple_of(7)) {
                return Some(Action::SkipBlind);
            }
            if tm[0] {
                return Some(Action::SelectBlind);
            }
            None
        }
        State::SelectingHand => {
            // Play highest-scoring legal subset if available; occasionally discard first.
            if tm[4] && env.game.hands_played_this_round == 0 && step_idx.is_multiple_of(4) {
                if let Some((idx, _)) = m.discard_mask.iter().enumerate().find(|(_, &ok)| ok) {
                    let sub = &table[idx];
                    let mut pos: Vec<usize> = sub.idx[..sub.len as usize]
                        .iter()
                        .map(|&s| perm.map(s as usize))
                        .collect();
                    pos.sort_unstable();
                    return Some(Action::Discard(pos));
                }
            }
            if tm[3] {
                // Pick the highest-scoring legal play via eval::score_play so games reach higher Antes!
                let mut best: Option<(f64, Vec<usize>)> = None;
                for (idx, &ok) in m.play_mask.iter().enumerate() {
                    if !ok {
                        continue;
                    }
                    let sub = &table[idx];
                    let mut pos: Vec<usize> = sub.idx[..sub.len as usize]
                        .iter()
                        .map(|&s| perm.map(s as usize))
                        .collect();
                    pos.sort_unstable();
                    let score = balatro_coach_obs::eval::score_play(env, &pos)
                        .map(|pv| pv.score)
                        .unwrap_or(0.0);
                    if best.as_ref().is_none_or(|(bs, _)| score > *bs) {
                        best = Some((score, pos));
                    }
                }
                if let Some((_, pos)) = best {
                    return Some(Action::Play(pos));
                }
            }
            None
        }
        State::Shop => {
            // Buy vouchers / jokers / open booster packs to exercise Shop & Pack phases richly.
            if tm[10] {
                if let Some((slot, _)) = m.pack_open_mask.iter().enumerate().find(|(_, &ok)| ok) {
                    return Some(Action::OpenPack(slot));
                }
            }
            if tm[8] {
                if let Some((slot, _)) = m.shop_mask.iter().enumerate().find(|(_, &ok)| ok) {
                    return Some(Action::Buy(slot));
                }
            }
            if tm[15] {
                return Some(Action::EndShop);
            }
            None
        }
        State::PackOpen => {
            if tm[12] {
                for (slot, &ok) in m.pack_mask.iter().enumerate() {
                    if !ok {
                        continue;
                    }
                    let bounds = env
                        .game
                        .pack
                        .as_ref()
                        .and_then(|pk| pk.cards.get(slot))
                        .and_then(|it| balatro_engine::consumables::highlight_limits(&it.card.center_key))
                        .unwrap_or((0, 0));
                    let mut targets = Vec::new();
                    for (h, &hok) in m.card_mask.iter().enumerate() {
                        if hok && targets.len() < bounds.0 {
                            targets.push(perm.map(h));
                        }
                    }
                    if targets.len() >= bounds.0 {
                        targets.sort_unstable();
                        return Some(Action::PickPackCard(slot, targets));
                    }
                }
            }
            if tm[13] {
                return Some(Action::SkipPack);
            }
            None
        }
        State::GameOver => None,
    }
}

#[test]
fn headless_multi_game_simulation_stress_test() {
    let config = EnvConfig {
        obs_version: 5,
        ..EnvConfig::default()
    };

    let mut total_games = 0usize;
    let mut total_steps = 0usize;
    let mut playing_steps = 0usize;
    let mut shop_steps = 0usize;
    let mut blind_select_steps = 0usize;
    let mut pack_steps = 0usize;
    let mut round_eval_steps = 0usize;
    let mut orbital_tag_steps = 0usize;
    let mut post_boss_orbital_steps = 0usize;
    let mut expected_facedown_abstentions = 0usize;

    let decks: [u8; 6] = [0, 1, 2, 3, 4, 6]; // Red, Blue, Yellow, Green, Black, Plasma
    for game_idx in 0..50usize {
        total_games += 1;
        let deck_id = decks[game_idx % decks.len()];
        let stake = ((game_idx % 4) + 1) as u8;
        let seed = format!("STRESS-SIM-{game_idx:03}");

        let mut env = EnvCore::new(config.clone());
        env.game = Game::new_run_profile_deck(
            &seed,
            None,
            HashSet::new(),
            HashSet::new(),
            stake,
            deck_id,
            None,
        );
        env.game.psychic_steer = false;

        // Force Orbital Tags onto Ante 2+ in some games so we guarantee heavy Orbital coverage
        // (including post-boss Shop where orbital_drawn() is false!).
        let force_orbital = game_idx.is_multiple_of(3);

        for step_idx in 0..160usize {
            if env.game.state == State::GameOver {
                break;
            }
            if force_orbital && env.game.ante >= 2 {
                if game_idx.is_multiple_of(2) {
                    env.game.tag_big = "tag_orbital".into();
                } else {
                    env.game.tag_small = "tag_orbital".into();
                }
            }

            let payload = game_to_public_v4_json(&env.game);
            total_steps += 1;

            if env.game.state == State::RoundEval {
                round_eval_steps += 1;
                assert!(is_round_eval(&payload), "ROUND_EVAL payload must be detected");
                let raw = serde_json::to_string(&payload).unwrap();
                let hint = format_cash_out(&raw, &payload);
                assert_eq!(hint["status"], "ok");
                assert_eq!(hint["top_move"]["kind"], "cash_out");
            } else {
                let has_orbital =
                    env.game.tag_small == "tag_orbital" || env.game.tag_big == "tag_orbital";
                if has_orbital {
                    orbital_tag_steps += 1;
                    if !env.game.orbital_drawn() {
                        post_boss_orbital_steps += 1;
                    }
                }

                let any_hand_facedown = env.game.hand.iter().any(|c| c.face_down);
                let res = build_from_public_json(&payload);

                if any_hand_facedown {
                    // Face-down cards in hand (The Wheel / House / Fish / Mark) are modeled
                    // natively via `card.face_down = true` with zero identity leak.
                    let bundle = res.unwrap_or_else(|e| {
                        panic!(
                            "game {game_idx} step {step_idx}: face-down hand card should build leak-free obs: {e}"
                        )
                    });
                    assert!(
                        bundle.env.game.hand.iter().any(|c| c.face_down),
                        "game {game_idx} step {step_idx}: expected face_down flag preserved"
                    );
                    expected_facedown_abstentions += 1;
                } else {
                    let bundle = res.unwrap_or_else(|e| {
                        panic!(
                            "UNEXPECTED ABSTENTION in game {game_idx} (seed={seed}, deck={deck_id}, stake={stake}) \
                             step {step_idx} state={:?} ante={} orbital_drawn={} small_tag={} big_tag={}: {e}\npayload={}",
                            env.game.state,
                            env.game.ante,
                            env.game.orbital_drawn(),
                            env.game.tag_small,
                            env.game.tag_big,
                            payload
                        )
                    });

                    match bundle.phase {
                        CoachPhase::Playing => playing_steps += 1,
                        CoachPhase::Shop => shop_steps += 1,
                        CoachPhase::BlindSelect => blind_select_steps += 1,
                        CoachPhase::Pack => pack_steps += 1,
                    }

                    bundle
                        .tensors
                        .validate_finite()
                        .expect("all 25 ONNX tensors must be finite");
                    assert!(
                        bundle.masks.effective_type_mask().iter().any(|&v| v),
                        "game {game_idx} step {step_idx}: effective_type_mask must have >= 1 legal action"
                    );
                }
            }

            let Some(action) = pick_auto_action(&env, step_idx) else {
                break;
            };
            env.step(&action).unwrap_or_else(|e| {
                panic!("env.step({action:?}) failed in game {game_idx} step {step_idx}: {e}")
            });
        }
    }

    eprintln!(
        "SIM STRESS PASS: games={total_games} total_steps={total_steps} \
         (Playing={playing_steps}, Shop={shop_steps}, BlindSelect={blind_select_steps}, \
         Pack={pack_steps}, RoundEval={round_eval_steps}) \
         orbital_steps={orbital_tag_steps} post_boss_orbital_steps={post_boss_orbital_steps} \
         expected_facedown_abstentions={expected_facedown_abstentions} unexpected_abstentions=0"
    );

    assert!(total_games >= 50);
    assert!(total_steps >= 1000, "expected >= 1000 simulated steps, got {total_steps}");
    assert!(playing_steps >= 300);
    assert!(shop_steps >= 150);
    assert!(blind_select_steps >= 150);
    assert!(pack_steps >= 50, "expected >= 50 Pack steps, got {pack_steps}");
    assert!(round_eval_steps >= 60);
    assert!(orbital_tag_steps >= 50, "expected >= 50 Orbital Tag steps, got {orbital_tag_steps}");
    assert!(
        post_boss_orbital_steps >= 10,
        "expected >= 10 post-boss Orbital Tag steps (orbital_drawn=false), got {post_boss_orbital_steps}"
    );
}
