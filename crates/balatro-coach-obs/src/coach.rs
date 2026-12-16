//! Public-only constructor for supported Ante 1 Red/White hands.
//! No live save, seed, or draw-pile order is accepted. A canonical arbitrary
//! world is used only to reuse the native observation encoder. Draw order and
//! synthetic RNG never leave it.
use std::collections::HashSet;

use balatro_engine::{
    card::{Card, Edition, Enhancement, Seal, Suit},
    content,
    deck::{rank_letter, Deck},
    game::{BlindKind, BlindState, Game, JokerMeta, OwnedConsumable, PackItem, PackState, State, Tag},
    hand_eval::HandType,
    item_gen::{self, card_cost, center_cost, center_set, GenCard, ShopState, BOOSTERS},
    jokers::Joker,
};

use crate::{
    catalog,
    core::{EnvConfig, EnvCore},
};

pub const CERTIFIED_DECKS: &[&str] = &[
    "b_red",
    "b_blue",
    "b_yellow",
    "b_green",
    "b_black",
    "b_painted",
    "b_plasma",
    "b_abandoned",
    "b_checkered",
    "b_magic",
    "b_nebula",
    "b_ghost",
    "b_zodiac",
    "b_anaglyph",
    "b_erratic",
];

pub const SUPPORTED_ANTE1_BLINDS: &[&str] = &[
    "bl_small",
    "bl_big",
    "bl_hook",
    "bl_psychic",
    "bl_manacle",
];

#[derive(Debug)]
pub struct PublicOpening {
    pub hand: Vec<(i32, String)>,
    pub boss: String,
    pub small_tag: String,
    pub big_tag: String,
    pub unlocked: Vec<String>,
    pub discovered: Vec<String>,
}

#[derive(Debug)]
pub struct PublicAnte1 {
    pub hand: Vec<(i32, String, bool)>,
    pub discarded: Vec<(i32, String)>,
    pub deck_count: usize,
    pub round: u32,
    pub blind: String,
    pub blind_states: [String; 3],
    pub chips: f64,
    pub requirement: f64,
    pub hands_left: u32,
    pub discards_left: u32,
    pub hands_played: u32,
    pub discards_used: u32,
    pub money: f64,
    pub hands_played_total: u32,
    pub unused_discards: u32,
    pub skips: u32,
    pub last_hand_played: Option<String>,
    pub hand_counts: Vec<(String, u32, u32)>,
    pub blind_triggered: bool,
    pub boss: String,
    pub small_tag: String,
    pub big_tag: String,
    pub unlocked: Vec<String>,
    pub discovered: Vec<String>,
}

fn parse_suit(s: &str) -> Result<Suit, String> {
    match s {
        "Spades" => Ok(Suit::Spades),
        "Hearts" => Ok(Suit::Hearts),
        "Clubs" => Ok(Suit::Clubs),
        "Diamonds" => Ok(Suit::Diamonds),
        _ => Err("unknown card suit".into()),
    }
}

fn parse_blind_state(s: &str) -> Result<BlindState, String> {
    match s {
        "Select" => Ok(BlindState::Select),
        "Upcoming" => Ok(BlindState::Upcoming),
        "Current" => Ok(BlindState::Current),
        "Defeated" => Ok(BlindState::Defeated),
        "Skipped" => Ok(BlindState::Skipped),
        "Hide" => Ok(BlindState::Hide),
        _ => Err(format!("unknown blind state: {s}")),
    }
}

fn parse_base_hand_type(s: &str) -> Result<HandType, String> {
    match s {
        "High Card" => Ok(HandType::HighCard),
        "Pair" => Ok(HandType::Pair),
        "Two Pair" => Ok(HandType::TwoPair),
        "Three of a Kind" => Ok(HandType::ThreeOfAKind),
        "Straight" => Ok(HandType::Straight),
        "Flush" => Ok(HandType::Flush),
        "Full House" => Ok(HandType::FullHouse),
        "Four of a Kind" => Ok(HandType::FourOfAKind),
        "Straight Flush" => Ok(HandType::StraightFlush),
        _ => Err(format!("unsupported hand type: {s}")),
    }
}

pub fn opening_observation(p: PublicOpening, config: EnvConfig) -> Result<EnvCore, String> {
    if p.hand.len() != 8 {
        return Err("opening hand must contain exactly eight cards".into());
    }
    ante1_observation(
        PublicAnte1 {
            hand: p.hand.into_iter().map(|(id, s)| (id, s, false)).collect(),
            discarded: Vec::new(),
            deck_count: 44,
            round: 1,
            blind: "bl_small".into(),
            blind_states: ["Current".into(), "Upcoming".into(), "Upcoming".into()],
            chips: 0.0,
            requirement: 300.0,
            hands_left: 4,
            discards_left: 4,
            hands_played: 0,
            discards_used: 0,
            money: 4.0,
            hands_played_total: 0,
            unused_discards: 0,
            skips: 0,
            last_hand_played: None,
            hand_counts: Vec::new(),
            blind_triggered: false,
            boss: p.boss,
            small_tag: p.small_tag,
            big_tag: p.big_tag,
            unlocked: p.unlocked,
            discovered: p.discovered,
        },
        config,
    )
}

pub fn ante1_observation(p: PublicAnte1, config: EnvConfig) -> Result<EnvCore, String> {
    if !SUPPORTED_ANTE1_BLINDS.contains(&p.blind.as_str()) {
        return Err(format!("unsupported Ante 1 blind: {}", p.blind));
    }
    if !catalog::blind_keys().contains(&p.boss.as_str())
        || p.boss == "bl_small"
        || p.boss == "bl_big"
    {
        return Err("invalid visible boss".into());
    }
    let (blind_kind, expected_req, max_hand) = match p.blind.as_str() {
        "bl_small" => (BlindKind::Small, 300.0, 8usize),
        "bl_big" => (BlindKind::Big, 450.0, 8usize),
        "bl_manacle" => (BlindKind::Boss, 600.0, 7usize),
        _ => (BlindKind::Boss, 600.0, 8usize),
    };
    if blind_kind == BlindKind::Boss && p.boss != p.blind {
        return Err("active boss blind must match visible Ante 1 boss".into());
    }
    if blind_kind != BlindKind::Boss && p.blind_triggered {
        return Err("non-boss blind cannot be triggered".into());
    }
    if !p.requirement.is_finite() || (p.requirement - expected_req).abs() > 1e-6 {
        return Err(format!(
            "blind requirement {} does not match Ante 1 {} ({})",
            p.requirement, p.blind, expected_req
        ));
    }
    if !p.chips.is_finite() || p.chips < 0.0 || p.chips >= p.requirement {
        return Err("invalid chips for active hand selection".into());
    }
    if p.hands_played == 0 && p.chips != 0.0 {
        return Err("nonzero chips with zero hands played".into());
    }
    if !p.money.is_finite() || p.money < 0.0 {
        return Err("invalid money".into());
    }
    if p.hands_left == 0 || p.hands_left > 4 || p.hands_left + p.hands_played != 4 {
        return Err("invalid Red/White hands_left / hands_played".into());
    }
    if p.discards_left > 4 || p.discards_left + p.discards_used != 4 {
        return Err("invalid Red/White discards_left / discards_used".into());
    }

    let bs = [
        parse_blind_state(&p.blind_states[0])?,
        parse_blind_state(&p.blind_states[1])?,
        parse_blind_state(&p.blind_states[2])?,
    ];
    let prior_ok = |s: BlindState| matches!(s, BlindState::Defeated | BlindState::Skipped);
    let states_valid = match blind_kind {
        BlindKind::Small => {
            bs == [BlindState::Current, BlindState::Upcoming, BlindState::Upcoming]
        }
        BlindKind::Big => {
            prior_ok(bs[0]) && bs[1] == BlindState::Current && bs[2] == BlindState::Upcoming
        }
        BlindKind::Boss => prior_ok(bs[0]) && prior_ok(bs[1]) && bs[2] == BlindState::Current,
    };
    if !states_valid {
        return Err("blind_states inconsistent with active blind".into());
    }
    let defeated = bs.iter().filter(|&&s| s == BlindState::Defeated).count() as u32;
    let skipped = bs.iter().filter(|&&s| s == BlindState::Skipped).count() as u32;
    if p.round != 1 + defeated {
        return Err("round inconsistent with defeated blinds".into());
    }
    if p.skips != skipped {
        return Err("skips inconsistent with skipped blinds".into());
    }
    if defeated == 0 && (p.unused_discards != 0 || p.hands_played_total != p.hands_played) {
        return Err("round 1 counters inconsistent with prior play".into());
    }
    if p.hands_played_total < p.hands_played {
        return Err("hands_played_total cannot be less than hands_played".into());
    }

    for t in [&p.small_tag, &p.big_tag] {
        if t == "tag_orbital" {
            return Err("Orbital tags not supported until their public hand is captured".into());
        }
        if !catalog::tag_keys().contains(&t.as_str()) {
            return Err("invalid visible tag".into());
        }
    }

    if p.hand.is_empty() || p.hand.len() > max_hand {
        return Err(format!(
            "hand size {} out of range 1..={max_hand}",
            p.hand.len()
        ));
    }
    if p.hand.len() + p.discarded.len() + p.deck_count != 52 {
        return Err("deck count does not reconcile with 52-card standard deck".into());
    }

    let (mut deck, _) = Deck::standard(0);
    let mut hand = Vec::with_capacity(p.hand.len());
    for (id, suit, played_this_ante) in p.hand {
        let suit = parse_suit(&suit)?;
        let pos = deck
            .cards
            .iter()
            .position(|c| c.id == id && c.suit == suit)
            .ok_or("hand card not a unique standard deck card")?;
        let mut card = deck.cards.remove(pos);
        card.played_this_ante = played_this_ante;
        hand.push(card);
    }
    let mut discarded = Vec::with_capacity(p.discarded.len());
    for (id, suit) in p.discarded {
        let suit = parse_suit(&suit)?;
        let pos = deck
            .cards
            .iter()
            .position(|c| c.id == id && c.suit == suit)
            .ok_or("discarded card duplicates hand/discard or not standard")?;
        discarded.push(deck.cards.remove(pos));
    }
    if deck.cards.len() != p.deck_count {
        return Err("remaining deck count mismatch".into());
    }

    let mut seen_ht = HashSet::new();
    let mut sum_played = 0u32;
    let mut sum_round = 0u32;
    let mut parsed_counts = Vec::with_capacity(p.hand_counts.len());
    for (name, played, played_round) in p.hand_counts {
        let ht = parse_base_hand_type(&name)?;
        if !seen_ht.insert(ht) {
            return Err("duplicate hand type in hand_counts".into());
        }
        if played < played_round {
            return Err("played cannot be less than played_this_round".into());
        }
        sum_played += played;
        sum_round += played_round;
        parsed_counts.push((ht, played, played_round));
    }
    if sum_played != p.hands_played_total || sum_round != p.hands_played {
        return Err("hand_counts do not reconcile with hands_played / hands_played_total".into());
    }
    let last_hand = match (&p.last_hand_played, p.hands_played_total) {
        (None, 0) => None,
        (Some(name), n) if n > 0 => Some(parse_base_hand_type(name)?),
        _ => return Err("last_hand_played inconsistent with hands_played_total".into()),
    };

    let keys = catalog::unlockable_joker_keys();
    let vkeys = catalog::unlockable_voucher_keys();
    let tkeys = catalog::discoverable_tag_centers();
    let unlocked: HashSet<String> = p.unlocked.into_iter().collect();
    let discovered: HashSet<String> = p.discovered.into_iter().collect();

    let mut core = EnvCore::new(config);
    core.unlock_bits = keys.iter().map(|&k| unlocked.contains(k)).collect();
    core.voucher_unlock_bits = vkeys.iter().map(|&k| unlocked.contains(k)).collect();
    core.tag_discovered_bits = tkeys.iter().map(|&k| discovered.contains(k)).collect();
    let extra = keys
        .iter()
        .chain(vkeys.iter())
        .filter(|&&k| unlocked.contains(k))
        .map(|&k| k.to_owned())
        .collect();
    let disc = tkeys
        .iter()
        .filter(|&&k| discovered.contains(k))
        .map(|&k| k.to_owned())
        .collect();

    core.game = Game::new_run_profile_deck(
        "COACH-PUBLIC",
        Some(&p.boss),
        extra,
        disc,
        1,
        0,
        None,
    );
    core.game.psychic_steer = false;
    core.game.boss = p.boss;
    core.game.tag_small = p.small_tag;
    core.game.tag_big = p.big_tag;
    core.game.blind_on_deck = blind_kind;
    let mut pre_bs = bs;
    pre_bs[blind_kind as usize] = BlindState::Select;
    core.game.blind_states = pre_bs;
    core.game.select_blind();

    core.game.blind_states = bs;
    core.game.round = p.round as i32;
    core.game.chips = p.chips;
    core.game.dollars = p.money;
    core.game.hands_left = p.hands_left;
    core.game.hands_played_this_round = p.hands_played;
    core.game.discards_left = p.discards_left;
    core.game.discards_used = p.discards_used;
    core.game.hands_played_total = p.hands_played_total;
    core.game.unused_discards = p.unused_discards;
    core.game.skips = p.skips;
    core.game.last_hand_played = last_hand;
    for (ht, played, played_round) in parsed_counts {
        core.game.levels.set_played(ht, played);
        core.game.levels.set_played_this_round(ht, played_round);
    }
    if let Some(b) = core.game.blind.as_mut().and_then(|bl| bl.boss.as_mut()) {
        b.triggered = p.blind_triggered;
    }
    core.game.hand = hand;
    core.game.discard_pile = discarded;
    core.game.deck = deck;
    core.steps = 1;
    Ok(core)
}

// ---------------------------------------------------------------------------
// Generalized Playing Phase (public-state/v4): Ante 1-8+, all vanilla Boss
// Blinds, Jokers, card modifiers, dynamic deck sizes, hand levels, money,
// vouchers, tags, consumables, decks & stakes. Strictly public & fail-closed.
// ---------------------------------------------------------------------------

fn deserialize_rank_id<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum RankInput {
        Int(i32),
        Str(String),
    }

    match <RankInput as serde::Deserialize>::deserialize(deserializer)? {
        RankInput::Int(n) if (2..=14).contains(&n) => Ok(n),
        RankInput::Int(n) => Err(serde::de::Error::custom(format!("invalid rank id: {n}"))),
        RankInput::Str(s) => match s.trim().to_ascii_lowercase().as_str() {
            "ace" | "a" | "14" => Ok(14),
            "king" | "k" | "13" => Ok(13),
            "queen" | "q" | "12" => Ok(12),
            "jack" | "j" | "11" => Ok(11),
            "10" => Ok(10),
            "9" => Ok(9),
            "8" => Ok(8),
            "7" => Ok(7),
            "6" => Ok(6),
            "5" => Ok(5),
            "4" => Ok(4),
            "3" => Ok(3),
            "2" => Ok(2),
            other => Err(serde::de::Error::custom(format!("invalid rank string: {other}"))),
        },
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
pub struct PublicCard {
    #[serde(alias = "rank", deserialize_with = "deserialize_rank_id")]
    pub id: i32,
    pub suit: String,
    pub enhancement: Option<String>,
    pub edition: Option<String>,
    pub seal: Option<String>,
    pub perma_bonus: f64,
    pub debuffed: bool,
    pub played_this_ante: bool,
    pub forced_selection: bool,
    pub visible: bool,
}

impl Default for PublicCard {
    fn default() -> Self {
        Self {
            id: 2,
            suit: "Spades".into(),
            enhancement: None,
            edition: None,
            seal: None,
            perma_bonus: 0.0,
            debuffed: false,
            played_this_ante: false,
            forced_selection: false,
            visible: true,
        }
    }
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct PublicJoker {
    pub key: String,
    pub edition: Option<String>,
    pub eternal: bool,
    pub perishable: bool,
    pub rental: bool,
    pub perish_tally: u32,
    pub debuffed: bool,
    pub sell_value: Option<f64>,
    pub pinned: bool,
    pub mult: Option<f64>,
    pub t_mult: Option<f64>,
    pub t_chips: Option<f64>,
    pub x_mult: Option<f64>,
    pub chips: Option<f64>,
    pub extra: Option<f64>,
    pub hands_played_at_create: Option<u32>,
    pub invis_rounds: Option<u32>,
    pub to_do_hand: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct PublicConsumable {
    pub key: String,
    pub edition: Option<String>,
    pub sell_value: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
pub struct PublicHandLevel {
    pub name: String,
    pub level: u32,
    pub chips: f64,
    pub mult: f64,
    pub played: u32,
    pub played_this_round: u32,
    pub visible: bool,
}

impl Default for PublicHandLevel {
    fn default() -> Self {
        Self {
            name: String::new(),
            level: 1,
            chips: 0.0,
            mult: 0.0,
            played: 0,
            played_this_round: 0,
            visible: true,
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
pub struct PublicPlaying {
    pub ante: i32,
    pub round: u32,
    pub deck: String,
    pub stake: u8,
    pub blind: String,
    pub blind_states: [String; 3],
    pub chips: f64,
    pub requirement: f64,
    pub blind_dollars: Option<f64>,
    pub blind_triggered: bool,
    pub blind_disabled: bool,
    pub eye_hands: Vec<String>,
    pub mouth_only: Option<String>,
    pub hands_left: u32,
    pub discards_left: u32,
    pub hands_played: u32,
    pub discards_used: u32,
    pub hand_limit: i64,
    pub joker_limit: i64,
    pub consumable_limit: usize,
    pub money: f64,
    pub bankrupt_at: f64,
    pub interest_cap: f64,
    pub interest_amount: f64,
    pub reroll_cost: f64,
    pub free_rerolls: i64,
    pub hands_played_total: u32,
    pub unused_discards: u32,
    pub skips: u32,
    pub temp_handsize: usize,
    pub ecto_minus: u32,
    pub prob_normal: f64,
    pub tarot_used: u32,
    pub planets_used: u32,
    pub spectral_used: u32,
    pub last_hand_played: Option<String>,
    pub most_played: Option<String>,
    pub last_tarot_planet: Option<String>,
    pub boss_rerolled: bool,
    pub idol_card: Option<(i32, String)>,
    pub mail_rank: Option<i32>,
    pub ancient_suit: Option<String>,
    pub castle_suit: Option<String>,
    pub hand: Vec<PublicCard>,
    pub discarded: Vec<PublicCard>,
    pub deck_count: usize,
    pub deck_cards: Option<Vec<PublicCard>>,
    pub starting_deck_size: Option<usize>,
    pub jokers: Vec<PublicJoker>,
    pub consumables: Vec<PublicConsumable>,
    pub vouchers: Vec<String>,
    pub tags: Vec<String>,
    pub hand_levels: Vec<PublicHandLevel>,
    pub boss: String,
    pub small_tag: String,
    pub big_tag: String,
    pub orbital_small: Option<String>,
    pub orbital_big: Option<String>,
    pub unlocked: Vec<String>,
    pub discovered: Vec<String>,
}

impl Default for PublicPlaying {
    fn default() -> Self {
        Self {
            ante: 1,
            round: 1,
            deck: "b_red".into(),
            stake: 1,
            blind: "bl_small".into(),
            blind_states: ["Current".into(), "Upcoming".into(), "Upcoming".into()],
            chips: 0.0,
            requirement: 300.0,
            blind_dollars: None,
            blind_triggered: false,
            blind_disabled: false,
            eye_hands: Vec::new(),
            mouth_only: None,
            hands_left: 4,
            discards_left: 3,
            hands_played: 0,
            discards_used: 0,
            hand_limit: 8,
            joker_limit: 5,
            consumable_limit: 2,
            money: 4.0,
            bankrupt_at: 0.0,
            interest_cap: 25.0,
            interest_amount: 1.0,
            reroll_cost: 5.0,
            free_rerolls: 0,
            hands_played_total: 0,
            unused_discards: 0,
            skips: 0,
            temp_handsize: 0,
            ecto_minus: 0,
            prob_normal: 1.0,
            tarot_used: 0,
            planets_used: 0,
            spectral_used: 0,
            last_hand_played: None,
            most_played: None,
            last_tarot_planet: None,
            boss_rerolled: false,
            idol_card: None,
            mail_rank: None,
            ancient_suit: None,
            castle_suit: None,
            hand: Vec::new(),
            discarded: Vec::new(),
            deck_count: 0,
            deck_cards: None,
            starting_deck_size: None,
            jokers: Vec::new(),
            consumables: Vec::new(),
            vouchers: Vec::new(),
            tags: Vec::new(),
            hand_levels: Vec::new(),
            boss: "bl_hook".into(),
            small_tag: "tag_uncommon".into(),
            big_tag: "tag_rare".into(),
            orbital_small: None,
            orbital_big: None,
            unlocked: Vec::new(),
            discovered: Vec::new(),
        }
    }
}

fn parse_any_hand_type(s: &str) -> Result<HandType, String> {
    match s {
        "High Card" => Ok(HandType::HighCard),
        "Pair" => Ok(HandType::Pair),
        "Two Pair" => Ok(HandType::TwoPair),
        "Three of a Kind" => Ok(HandType::ThreeOfAKind),
        "Straight" => Ok(HandType::Straight),
        "Flush" => Ok(HandType::Flush),
        "Full House" => Ok(HandType::FullHouse),
        "Four of a Kind" => Ok(HandType::FourOfAKind),
        "Straight Flush" => Ok(HandType::StraightFlush),
        "Five of a Kind" => Ok(HandType::FiveOfAKind),
        "Flush House" => Ok(HandType::FlushHouse),
        "Flush Five" => Ok(HandType::FlushFive),
        _ => Err(format!("unknown hand type: {s}")),
    }
}

fn parse_optional_hand_type(opt: Option<&str>) -> Result<Option<HandType>, String> {
    match opt {
        None | Some("") => Ok(None),
        Some(s) => Ok(Some(parse_any_hand_type(s)?)),
    }
}

fn parse_enhancement(s: Option<&str>) -> Result<Enhancement, String> {
    match s {
        None | Some("") | Some("c_base") => Ok(Enhancement::None),
        Some("m_bonus") => Ok(Enhancement::Bonus),
        Some("m_mult") => Ok(Enhancement::Mult),
        Some("m_wild") => Ok(Enhancement::Wild),
        Some("m_glass") => Ok(Enhancement::Glass),
        Some("m_steel") => Ok(Enhancement::Steel),
        Some("m_stone") => Ok(Enhancement::Stone),
        Some("m_gold") => Ok(Enhancement::Gold),
        Some("m_lucky") => Ok(Enhancement::Lucky),
        Some(other) => Err(format!("unknown card enhancement: {other}")),
    }
}

fn parse_edition(s: Option<&str>) -> Result<Option<Edition>, String> {
    match s {
        None | Some("") => Ok(None),
        Some("e_foil") | Some("foil") => Ok(Some(Edition::Foil)),
        Some("e_holo") | Some("holo") => Ok(Some(Edition::Holo)),
        Some("e_polychrome") | Some("polychrome") => Ok(Some(Edition::Polychrome)),
        Some("e_negative") | Some("negative") => Ok(Some(Edition::Negative)),
        Some(other) => Err(format!("unknown edition: {other}")),
    }
}

fn to_gen_edition(e: Option<Edition>) -> Option<item_gen::Edition> {
    e.map(|ed| match ed {
        Edition::Foil => item_gen::Edition::Foil,
        Edition::Holo => item_gen::Edition::Holo,
        Edition::Polychrome => item_gen::Edition::Polychrome,
        Edition::Negative => item_gen::Edition::Negative,
    })
}

fn parse_seal(s: Option<&str>) -> Result<Option<Seal>, String> {
    match s {
        None | Some("") => Ok(None),
        Some("Gold") | Some("gold") => Ok(Some(Seal::Gold)),
        Some("Red") | Some("red") => Ok(Some(Seal::Red)),
        Some("Blue") | Some("blue") => Ok(Some(Seal::Blue)),
        Some("Purple") | Some("purple") => Ok(Some(Seal::Purple)),
        Some(other) => Err(format!("unknown card seal: {other}")),
    }
}

fn parse_public_hand_card(c: &PublicCard, zone: &str, allow_face_down: bool) -> Result<Card, String> {
    if !c.visible {
        if !allow_face_down {
            return Err(format!("face-down or hidden card in {zone}"));
        }
        let mut card = Card::new(2, Suit::Spades);
        card.face_down = true;
        card.forced_selection = c.forced_selection;
        return Ok(card);
    }
    parse_public_card(c, zone)
}

fn parse_public_card(c: &PublicCard, zone: &str) -> Result<Card, String> {
    if !c.visible {
        return Err(format!("face-down or hidden card in {zone}"));
    }
    let enh = parse_enhancement(c.enhancement.as_deref())?;
    let suit = if enh == Enhancement::Stone && c.suit.is_empty() {
        Suit::Spades
    } else {
        parse_suit(&c.suit)?
    };
    if enh != Enhancement::Stone && !(2..=14).contains(&c.id) {
        return Err(format!("invalid card rank id {} in {zone}", c.id));
    }
    let ed = parse_edition(c.edition.as_deref())?;
    let seal = parse_seal(c.seal.as_deref())?;
    if !c.perma_bonus.is_finite() || c.perma_bonus < 0.0 {
        return Err(format!("invalid perma_bonus in {zone}"));
    }
    let mut card = Card::new(c.id, suit);
    card.enhancement = enh;
    card.edition = ed;
    card.seal = seal;
    card.perma_bonus = c.perma_bonus;
    card.debuff = c.debuffed;
    card.played_this_ante = c.played_this_ante;
    card.forced_selection = c.forced_selection;
    card.face_down = false;
    Ok(card)
}

fn populate_jokers(game: &mut Game, jokers: &[PublicJoker], money: f64) -> Result<(), String> {
    for pj in jokers {
        let mut j = Joker::by_key(&pj.key)
            .ok_or_else(|| format!("unknown joker: {}", pj.key))?;
        let ed = parse_edition(pj.edition.as_deref())?;
        j.edition = ed;
        j.eternal = pj.eternal;
        j.perishable = pj.perishable;
        j.rental = pj.rental;
        j.perish_tally = pj.perish_tally;
        j.debuff = pj.debuffed;
        j.pinned = pj.pinned;
        if let Some(v) = pj.mult {
            if !v.is_finite() { return Err("non-finite joker mult".into()); }
            j.mult = v;
        }
        if let Some(v) = pj.t_mult {
            if !v.is_finite() { return Err("non-finite joker t_mult".into()); }
            j.t_mult = v;
        }
        if let Some(v) = pj.t_chips {
            if !v.is_finite() { return Err("non-finite joker t_chips".into()); }
            j.t_chips = v;
        }
        if let Some(v) = pj.x_mult {
            if !v.is_finite() { return Err("non-finite joker x_mult".into()); }
            j.x_mult = v;
        }
        if let Some(v) = pj.chips {
            if !v.is_finite() { return Err("non-finite joker chips".into()); }
            j.chips = v;
        } else if pj.key == "j_bootstraps" {
            j.chips = money;
        }
        // Only Seltzer and Turtle Bean have mutable scalar `extra` in the engine;
        // other jokers keep their static init() `extra` for exact obs-v5 parity.
        if let Some(v) = pj.extra {
            if !v.is_finite() { return Err("non-finite joker extra".into()); }
            if pj.key == "j_selzer" || pj.key == "j_turtle_bean" {
                j.extra = v;
            }
        }
        if let Some(v) = pj.hands_played_at_create {
            j.hands_played_at_create = v;
        }
        if let Some(v) = pj.invis_rounds {
            j.invis_rounds = v;
        }
        if let Some(ref ht_name) = pj.to_do_hand {
            j.to_do_hand = Some(parse_any_hand_type(ht_name)?);
        }

        let base_cost = center_cost(&pj.key);
        let gen_ed = to_gen_edition(ed);
        let cost = if j.rental {
            1
        } else {
            card_cost(&game.item_ctx, base_cost, gen_ed)
        };
        let base_sell = (cost as f64 / 2.0).floor().max(1.0);
        let egg_chips = if pj.key == "j_egg" { j.chips } else { 0.0 };
        let extra_value = match pj.sell_value {
            Some(sv) => {
                if !sv.is_finite() { return Err("non-finite joker sell_value".into()); }
                sv - base_sell - egg_chips
            }
            None => 0.0,
        };
        game.jokers.push(j);
        game.joker_meta.push(JokerMeta {
            key: pj.key.clone(),
            base_cost,
            edition: gen_ed,
            extra_value,
            placeholder: false,
        });
    }
    Ok(())
}

fn populate_consumables(game: &mut Game, consumables: &[PublicConsumable]) -> Result<(), String> {
    let has_astronomer = game.jokers.iter().any(|j| j.kind.key() == "j_astronomer" && !j.debuff);
    for pc in consumables {
        let cset = center_set(&pc.key)
            .filter(|s| matches!(*s, "Tarot" | "Planet" | "Spectral"))
            .ok_or_else(|| format!("unknown consumable: {}", pc.key))?;
        let ed = parse_edition(pc.edition.as_deref())?;
        let negative = match ed {
            None => false,
            Some(Edition::Negative) => true,
            Some(_) => return Err(format!("unsupported consumable edition on {}", pc.key)),
        };
        let gen_ed = negative.then_some(item_gen::Edition::Negative);
        let mut cost = card_cost(&game.item_ctx, center_cost(&pc.key), gen_ed);
        if has_astronomer && cset == "Planet" {
            cost = 0;
        }
        let base_sell = (cost as f64 / 2.0).floor().max(1.0);
        let extra_value = match pc.sell_value {
            Some(sv) => {
                if !sv.is_finite() { return Err("non-finite consumable sell_value".into()); }
                sv - base_sell
            }
            None => 0.0,
        };
        game.consumables.push(OwnedConsumable {
            key: pc.key.clone(),
            negative,
            extra_value,
            sort_id: 0,
        });
    }
    Ok(())
}

fn suit_letter(s: Suit) -> char {
    match s {
        Suit::Spades => 'S',
        Suit::Hearts => 'H',
        Suit::Clubs => 'C',
        Suit::Diamonds => 'D',
    }
}

fn parse_deck_id(deck: &str) -> Result<u8, String> {
    if !CERTIFIED_DECKS.contains(&deck) {
        return Err(format!("unsupported deck: {deck}"));
    }
    content::BACKS
        .iter()
        .position(|b| b.key == deck)
        .filter(|&i| i < 15)
        .map(|i| i as u8)
        .ok_or_else(|| format!("unknown deck: {deck}"))
}

pub fn playing_observation(p: PublicPlaying, config: EnvConfig) -> Result<EnvCore, String> {
    if p.ante < 0 {
        return Err(format!("invalid ante: {}", p.ante));
    }
    if !(1..=8).contains(&p.stake) {
        return Err(format!("invalid stake: {}", p.stake));
    }
    let deck_id = parse_deck_id(&p.deck)?;

    if !catalog::blind_keys().contains(&p.blind.as_str()) {
        return Err(format!("unknown blind: {}", p.blind));
    }
    if !catalog::blind_keys().contains(&p.boss.as_str())
        || p.boss == "bl_small"
        || p.boss == "bl_big"
    {
        return Err(format!("invalid visible boss: {}", p.boss));
    }
    let blind_kind = match p.blind.as_str() {
        "bl_small" => BlindKind::Small,
        "bl_big" => BlindKind::Big,
        _ => BlindKind::Boss,
    };
    if blind_kind == BlindKind::Boss && p.boss != p.blind {
        return Err("active boss blind must match visible ante boss".into());
    }
    if blind_kind != BlindKind::Boss && p.blind_triggered {
        return Err("non-boss blind cannot be triggered".into());
    }

    if !p.requirement.is_finite() || p.requirement <= 0.0 {
        return Err("invalid blind requirement".into());
    }
    if !p.chips.is_finite() || p.chips < 0.0 || p.chips >= p.requirement {
        return Err("invalid chips for active hand selection".into());
    }
    if !p.money.is_finite() {
        return Err("invalid money".into());
    }
    if p.hands_left == 0 {
        return Err("no hands left in active hand selection".into());
    }
    if !p.bankrupt_at.is_finite()
        || !p.interest_cap.is_finite()
        || p.interest_cap < 0.0
        || !p.interest_amount.is_finite()
        || p.interest_amount < 0.0
        || !p.reroll_cost.is_finite()
        || !p.prob_normal.is_finite()
        || p.prob_normal <= 0.0
    {
        return Err("invalid global scalar field".into());
    }

    let bs = [
        parse_blind_state(&p.blind_states[0])?,
        parse_blind_state(&p.blind_states[1])?,
        parse_blind_state(&p.blind_states[2])?,
    ];
    let prior_ok = |s: BlindState| matches!(s, BlindState::Defeated | BlindState::Skipped);
    let states_valid = match blind_kind {
        BlindKind::Small => {
            bs == [BlindState::Current, BlindState::Upcoming, BlindState::Upcoming]
        }
        BlindKind::Big => {
            prior_ok(bs[0]) && bs[1] == BlindState::Current && bs[2] == BlindState::Upcoming
        }
        BlindKind::Boss => prior_ok(bs[0]) && prior_ok(bs[1]) && bs[2] == BlindState::Current,
    };
    if !states_valid {
        return Err("blind_states inconsistent with active blind".into());
    }

    // Validate visible skip tags & optional Orbital hands.
    // Note: in vanilla Balatro's post-boss Shop, the next ante's blind_tags are
    // rolled before G.GAME.orbital_choices[ante] is populated (which happens on
    // BlindSelect / Run Info UI creation). Accept missing orbital_small /
    // orbital_big gracefully while still failing closed on invalid hand names.
    for t in [&p.small_tag, &p.big_tag] {
        if !catalog::tag_keys().contains(&t.as_str()) {
            return Err(format!("invalid visible tag: {t}"));
        }
    }
    let orb_small = if p.small_tag == "tag_orbital" {
        parse_optional_hand_type(p.orbital_small.as_deref())?
    } else {
        None
    };
    let orb_big = if p.big_tag == "tag_orbital" {
        parse_optional_hand_type(p.orbital_big.as_deref())?
    } else {
        None
    };

    // Parse hand & discarded cards.
    // Face-down hand cards (The Wheel / House / Fish / Mark) are modeled natively with
    // `card.face_down = true` (zero identity leaked) whenever `deck_cards` is provided.
    // Cards dealt face-down (wheel_flipped) and discarded unseen are excluded from the known
    // discard pile distribution (matching obs_r5.rs) rather than causing round-long abstention.
    if p.hand.is_empty() {
        return Err("hand cannot be empty".into());
    }
    let allow_face_down_hand = p.deck_cards.is_some();
    let mut hand = Vec::with_capacity(p.hand.len());
    for c in &p.hand {
        hand.push(parse_public_hand_card(c, "hand", allow_face_down_hand)?);
    }
    let mut discarded = Vec::with_capacity(p.discarded.len());
    for c in &p.discarded {
        if !c.visible {
            continue;
        }
        discarded.push(parse_public_card(c, "discard")?);
    }

    // Build remaining deck from canonically sorted public deck_cards when provided,
    // or reconcile against standard 52-card deck when deck_cards is omitted.
    let deck = if let Some(ref dc) = p.deck_cards {
        if dc.len() != p.deck_count {
            return Err(format!(
                "deck_cards length ({}) does not match deck_count ({})",
                dc.len(),
                p.deck_count
            ));
        }
        let mut cards = Vec::with_capacity(dc.len());
        for c in dc {
            cards.push(parse_public_card(c, "deck")?);
        }
        Deck { cards }
    } else {
        let (mut std_deck, _) = Deck::standard(0);
        for c in hand.iter().chain(discarded.iter()) {
            if let Some(pos) = std_deck
                .cards
                .iter()
                .position(|d| d.id == c.id && d.suit == c.suit)
            {
                std_deck.cards.remove(pos);
            } else {
                return Err("deck_cards required to reconcile non-standard deck".into());
            }
        }
        if std_deck.cards.len() != p.deck_count {
            return Err("deck_cards required to reconcile non-52 deck".into());
        }
        std_deck
    };

    // Validate vouchers
    let mut used_vouchers = HashSet::new();
    for v in &p.vouchers {
        if catalog::voucher_index(v).is_none() {
            return Err(format!("unknown voucher: {v}"));
        }
        used_vouchers.insert(v.clone());
    }

    // Validate owned tags
    let mut owned_tags = Vec::with_capacity(p.tags.len());
    for t in &p.tags {
        if catalog::tag_index(t).is_none() {
            return Err(format!("unknown tag: {t}"));
        }
        owned_tags.push(Tag {
            key: t.clone(),
            triggered: false,
            orbital_hand: None,
        });
    }

    // Validate hand levels
    let mut seen_ht = HashSet::new();
    let mut parsed_levels = Vec::with_capacity(p.hand_levels.len());
    for hl in &p.hand_levels {
        let ht = parse_any_hand_type(&hl.name)?;
        if !seen_ht.insert(ht) {
            return Err(format!("duplicate hand level entry: {}", hl.name));
        }
        if hl.level == 0 || !hl.chips.is_finite() || !hl.mult.is_finite() || hl.played < hl.played_this_round {
            return Err(format!("invalid hand level values for {}", hl.name));
        }
        parsed_levels.push((ht, hl));
    }

    let last_hand = parse_optional_hand_type(p.last_hand_played.as_deref())?;
    let most_played = parse_optional_hand_type(p.most_played.as_deref())?
        .unwrap_or(HandType::HighCard);
    let mut eye_mask = [false; 12];
    for name in &p.eye_hands {
        let ht = parse_any_hand_type(name)?;
        eye_mask[ht.index()] = true;
    }
    let mouth_only = parse_optional_hand_type(p.mouth_only.as_deref())?;
    let idol_card = match &p.idol_card {
        None => None,
        Some((id, suit)) => Some((*id, parse_suit(suit)?)),
    };
    let ancient_suit = match &p.ancient_suit {
        None => None,
        Some(s) => Some(parse_suit(s)?),
    };
    let castle_suit = match &p.castle_suit {
        None => None,
        Some(s) => Some(parse_suit(s)?),
    };

    // Profile unlock / discovery bitmasks
    let keys = catalog::unlockable_joker_keys();
    let vkeys = catalog::unlockable_voucher_keys();
    let tkeys = catalog::discoverable_tag_centers();
    let unlocked: HashSet<String> = p.unlocked.into_iter().collect();
    let discovered: HashSet<String> = p.discovered.into_iter().collect();

    let mut core = EnvCore::new(config);
    core.unlock_bits = keys.iter().map(|&k| unlocked.contains(k)).collect();
    core.voucher_unlock_bits = vkeys.iter().map(|&k| unlocked.contains(k)).collect();
    core.tag_discovered_bits = tkeys.iter().map(|&k| discovered.contains(k)).collect();
    let extra = keys
        .iter()
        .chain(vkeys.iter())
        .filter(|&&k| unlocked.contains(k))
        .map(|&k| k.to_owned())
        .collect();
    let disc = tkeys
        .iter()
        .filter(|&&k| discovered.contains(k))
        .map(|&k| k.to_owned())
        .collect();

    core.game = Game::new_run_profile_deck(
        "COACH-PUBLIC",
        Some(&p.boss),
        extra,
        disc,
        p.stake,
        deck_id,
        None,
    );
    core.game.psychic_steer = false;
    core.game.ante = p.ante;
    core.game.boss = p.boss;
    core.game.tag_small = p.small_tag;
    core.game.tag_big = p.big_tag;
    core.game.blind_on_deck = blind_kind;
    let mut pre_bs = bs;
    pre_bs[blind_kind as usize] = BlindState::Select;
    core.game.blind_states = pre_bs;
    core.game.select_blind();

    // Clear any deck-default starting inventory before setting the exact public state
    core.game.item_ctx.used_vouchers = used_vouchers;
    core.game.item_ctx.discount_percent = if core.game.item_ctx.used_vouchers.contains("v_liquidation") {
        50.0
    } else if core.game.item_ctx.used_vouchers.contains("v_clearance_sale") {
        25.0
    } else {
        0.0
    };
    core.game.jokers.clear();
    core.game.joker_meta.clear();
    core.game.consumables.clear();
    core.game.tags = owned_tags;

    // Populate owned jokers & consumables (fail closed on any unknown/modded key)
    populate_jokers(&mut core.game, &p.jokers, p.money)?;
    populate_consumables(&mut core.game, &p.consumables)?;

    // Apply all global / round / blind / hand-level state
    core.game.blind_states = bs;
    core.game.round = p.round as i32;
    core.game.chips = p.chips;
    core.game.dollars = p.money;
    core.game.bankrupt_at = p.bankrupt_at;
    core.game.interest_cap = p.interest_cap;
    core.game.interest_amount = p.interest_amount;
    core.game.reroll_cost = p.reroll_cost;
    core.game.free_rerolls = p.free_rerolls;
    core.game.hands_left = p.hands_left;
    core.game.hands_played_this_round = p.hands_played;
    core.game.discards_left = p.discards_left;
    core.game.discards_used = p.discards_used;
    core.game.hands_played_total = p.hands_played_total;
    core.game.unused_discards = p.unused_discards;
    core.game.skips = p.skips;
    core.game.hand_size = p.hand_limit;
    core.game.joker_slots = p.joker_limit;
    core.game.consumable_slots = p.consumable_limit;
    core.game.temp_handsize = p.temp_handsize;
    core.game.ecto_minus = p.ecto_minus;
    core.game.prob_normal = p.prob_normal;
    core.game.tarot_used_total = p.tarot_used;
    core.game.planets_used.clear();
    for i in 0..p.planets_used {
        core.game.planets_used.insert(format!("planet_{i}"));
    }
    core.game.last_hand_played = last_hand;
    core.game.most_played = most_played;
    core.game.last_tarot_planet = p.last_tarot_planet;
    core.game.boss_rerolled = p.boss_rerolled;
    core.game.idol_card = idol_card;
    core.game.mail_rank_id = p.mail_rank;
    core.game.ancient_suit = ancient_suit;
    core.game.castle_suit = castle_suit;
    core.game.round_eval_dollars = 0.0;

    if orb_small.is_some() || orb_big.is_some() {
        let fallback = core.game.orbital_choices_shown();
        core.game.pin_orbital_choices([
            orb_small.unwrap_or(fallback[0]),
            orb_big.unwrap_or(fallback[1]),
            fallback[2],
        ]);
    }

    for (ht, hl) in parsed_levels {
        core.game.levels.set_level_state(
            ht,
            hl.level,
            hl.chips,
            hl.mult,
            hl.played,
            hl.played_this_round,
            hl.visible,
        );
    }

    if let Some(bl) = core.game.blind.as_mut() {
        bl.chips = p.requirement;
        if let Some(d) = p.blind_dollars {
            bl.dollars = d;
        }
        if let Some(b) = bl.boss.as_mut() {
            b.triggered = p.blind_triggered;
            b.disabled = p.blind_disabled;
            b.eye_hands = eye_mask;
            b.mouth_only = mouth_only;
        }
    }

    if let Some(sds) = p.starting_deck_size {
        core.game.starting_deck_size = sds;
    }
    core.game.hand = hand;
    core.game.discard_pile = discarded;
    core.game.deck = deck;
    core.steps = 1;
    Ok(core)
}

// ---------------------------------------------------------------------------
// Shop Phase (public-state/v4, phase = "Shop"): Ante 1-8+, shop cards
// (Jokers, Consumables, Playing Cards), vouchers (+ Voucher Tag extras),
// booster packs, reroll cost, free rerolls, owned inventory & deck.
// Strictly public & fail-closed on unknown/modded items.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct PublicShopCard {
    pub key: String,
    pub cost: i64,
    pub edition: Option<String>,
    pub seal: Option<String>,
    pub eternal: bool,
    pub perishable: bool,
    pub rental: bool,
    pub couponed: bool,
    pub id: Option<i32>,
    pub suit: Option<String>,
    pub to_do_hand: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct PublicShopVoucher {
    pub key: String,
    pub cost: i64,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct PublicShopBooster {
    pub key: String,
    pub cost: i64,
    pub couponed: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
pub struct PublicShop {
    pub ante: i32,
    pub round: u32,
    pub deck: String,
    pub stake: u8,
    pub blind_states: [String; 3],
    pub hands_left: u32,
    pub discards_left: u32,
    pub hand_limit: i64,
    pub joker_limit: i64,
    pub consumable_limit: usize,
    pub money: f64,
    pub bankrupt_at: f64,
    pub interest_cap: f64,
    pub interest_amount: f64,
    pub reroll_cost: f64,
    pub free_rerolls: i64,
    pub hands_played_total: u32,
    pub unused_discards: u32,
    pub skips: u32,
    pub temp_handsize: usize,
    pub ecto_minus: u32,
    pub prob_normal: f64,
    pub tarot_used: u32,
    pub planets_used: u32,
    pub spectral_used: u32,
    pub last_hand_played: Option<String>,
    pub most_played: Option<String>,
    pub last_tarot_planet: Option<String>,
    pub boss_rerolled: bool,
    pub idol_card: Option<(i32, String)>,
    pub mail_rank: Option<i32>,
    pub ancient_suit: Option<String>,
    pub castle_suit: Option<String>,
    pub deck_count: usize,
    pub deck_cards: Option<Vec<PublicCard>>,
    pub starting_deck_size: Option<usize>,
    pub jokers: Vec<PublicJoker>,
    pub consumables: Vec<PublicConsumable>,
    pub vouchers: Vec<String>,
    pub tags: Vec<String>,
    pub hand_levels: Vec<PublicHandLevel>,
    pub boss: String,
    pub small_tag: String,
    pub big_tag: String,
    pub orbital_small: Option<String>,
    pub orbital_big: Option<String>,
    pub unlocked: Vec<String>,
    pub discovered: Vec<String>,
    pub shop_cards: Vec<PublicShopCard>,
    pub shop_vouchers: Vec<PublicShopVoucher>,
    pub shop_boosters: Vec<PublicShopBooster>,
    pub current_voucher: Option<String>,
}

impl Default for PublicShop {
    fn default() -> Self {
        Self {
            ante: 1,
            round: 1,
            deck: "b_red".into(),
            stake: 1,
            blind_states: ["Current".into(), "Upcoming".into(), "Upcoming".into()],
            hands_left: 4,
            discards_left: 3,
            hand_limit: 8,
            joker_limit: 5,
            consumable_limit: 2,
            money: 4.0,
            bankrupt_at: 0.0,
            interest_cap: 25.0,
            interest_amount: 1.0,
            reroll_cost: 5.0,
            free_rerolls: 0,
            hands_played_total: 0,
            unused_discards: 0,
            skips: 0,
            temp_handsize: 0,
            ecto_minus: 0,
            prob_normal: 1.0,
            tarot_used: 0,
            planets_used: 0,
            spectral_used: 0,
            last_hand_played: None,
            most_played: None,
            last_tarot_planet: None,
            boss_rerolled: false,
            idol_card: None,
            mail_rank: None,
            ancient_suit: None,
            castle_suit: None,
            deck_count: 0,
            deck_cards: None,
            starting_deck_size: None,
            jokers: Vec::new(),
            consumables: Vec::new(),
            vouchers: Vec::new(),
            tags: Vec::new(),
            hand_levels: Vec::new(),
            boss: "bl_hook".into(),
            small_tag: "tag_uncommon".into(),
            big_tag: "tag_rare".into(),
            orbital_small: None,
            orbital_big: None,
            unlocked: Vec::new(),
            discovered: Vec::new(),
            shop_cards: Vec::new(),
            shop_vouchers: Vec::new(),
            shop_boosters: Vec::new(),
            current_voucher: None,
        }
    }
}

pub fn shop_observation(p: PublicShop, config: EnvConfig) -> Result<EnvCore, String> {
    if p.ante < 0 {
        return Err(format!("invalid ante: {}", p.ante));
    }
    if !(1..=8).contains(&p.stake) {
        return Err(format!("invalid stake: {}", p.stake));
    }
    let deck_id = parse_deck_id(&p.deck)?;

    if !catalog::blind_keys().contains(&p.boss.as_str())
        || p.boss == "bl_small"
        || p.boss == "bl_big"
    {
        return Err(format!("invalid visible boss: {}", p.boss));
    }
    if !p.money.is_finite()
        || !p.bankrupt_at.is_finite()
        || !p.interest_cap.is_finite()
        || p.interest_cap < 0.0
        || !p.interest_amount.is_finite()
        || p.interest_amount < 0.0
        || !p.reroll_cost.is_finite()
        || p.reroll_cost < 0.0
        || p.free_rerolls < 0
        || !p.prob_normal.is_finite()
        || p.prob_normal <= 0.0
    {
        return Err("invalid global scalar field".into());
    }

    let bs = [
        parse_blind_state(&p.blind_states[0])?,
        parse_blind_state(&p.blind_states[1])?,
        parse_blind_state(&p.blind_states[2])?,
    ];
    if bs.iter().any(|&s| s == BlindState::Current) {
        return Err("blind_states cannot contain Current during Shop".into());
    }

    for t in [&p.small_tag, &p.big_tag] {
        if !catalog::tag_keys().contains(&t.as_str()) {
            return Err(format!("invalid visible tag: {t}"));
        }
    }
    let orb_small = if p.small_tag == "tag_orbital" {
        parse_optional_hand_type(p.orbital_small.as_deref())?
    } else {
        None
    };
    let orb_big = if p.big_tag == "tag_orbital" {
        parse_optional_hand_type(p.orbital_big.as_deref())?
    } else {
        None
    };

    // Build full deck from canonically sorted deck_cards when provided, or standard 52-card deck.
    let deck = if let Some(ref dc) = p.deck_cards {
        if dc.len() != p.deck_count {
            return Err(format!(
                "deck_cards length ({}) does not match deck_count ({})",
                dc.len(),
                p.deck_count
            ));
        }
        let mut cards = Vec::with_capacity(dc.len());
        for c in dc {
            cards.push(parse_public_card(c, "deck")?);
        }
        Deck { cards }
    } else {
        let (std_deck, _) = Deck::standard(0);
        if std_deck.cards.len() != p.deck_count {
            return Err("deck_cards required to reconcile non-52 deck".into());
        }
        std_deck
    };

    let mut used_vouchers = HashSet::new();
    for v in &p.vouchers {
        if catalog::voucher_index(v).is_none() {
            return Err(format!("unknown voucher: {v}"));
        }
        used_vouchers.insert(v.clone());
    }

    let mut owned_tags = Vec::with_capacity(p.tags.len());
    for t in &p.tags {
        if catalog::tag_index(t).is_none() {
            return Err(format!("unknown tag: {t}"));
        }
        owned_tags.push(Tag {
            key: t.clone(),
            triggered: false,
            orbital_hand: None,
        });
    }

    let mut seen_ht = HashSet::new();
    let mut parsed_levels = Vec::with_capacity(p.hand_levels.len());
    for hl in &p.hand_levels {
        let ht = parse_any_hand_type(&hl.name)?;
        if !seen_ht.insert(ht) {
            return Err(format!("duplicate hand level entry: {}", hl.name));
        }
        if hl.level == 0 || !hl.chips.is_finite() || !hl.mult.is_finite() || hl.played < hl.played_this_round {
            return Err(format!("invalid hand level values for {}", hl.name));
        }
        parsed_levels.push((ht, hl));
    }

    let last_hand = parse_optional_hand_type(p.last_hand_played.as_deref())?;
    let most_played = parse_optional_hand_type(p.most_played.as_deref())?
        .unwrap_or(HandType::HighCard);
    let idol_card = match &p.idol_card {
        None => None,
        Some((id, suit)) => Some((*id, parse_suit(suit)?)),
    };
    let ancient_suit = match &p.ancient_suit {
        None => None,
        Some(s) => Some(parse_suit(s)?),
    };
    let castle_suit = match &p.castle_suit {
        None => None,
        Some(s) => Some(parse_suit(s)?),
    };

    let current_voucher = match p.current_voucher.as_deref() {
        None | Some("") => String::new(),
        Some(v) => {
            if catalog::voucher_index(v).is_none() {
                return Err(format!("unknown current_voucher: {v}"));
            }
            v.to_owned()
        }
    };

    // Profile unlock / discovery bitmasks
    let keys = catalog::unlockable_joker_keys();
    let vkeys = catalog::unlockable_voucher_keys();
    let tkeys = catalog::discoverable_tag_centers();
    let unlocked: HashSet<String> = p.unlocked.into_iter().collect();
    let discovered: HashSet<String> = p.discovered.into_iter().collect();

    let mut core = EnvCore::new(config);
    core.unlock_bits = keys.iter().map(|&k| unlocked.contains(k)).collect();
    core.voucher_unlock_bits = vkeys.iter().map(|&k| unlocked.contains(k)).collect();
    core.tag_discovered_bits = tkeys.iter().map(|&k| discovered.contains(k)).collect();
    let extra = keys
        .iter()
        .chain(vkeys.iter())
        .filter(|&&k| unlocked.contains(k))
        .map(|&k| k.to_owned())
        .collect();
    let disc = tkeys
        .iter()
        .filter(|&&k| discovered.contains(k))
        .map(|&k| k.to_owned())
        .collect();

    core.game = Game::new_run_profile_deck(
        "COACH-PUBLIC",
        Some(&p.boss),
        extra,
        disc,
        p.stake,
        deck_id,
        None,
    );
    core.game.psychic_steer = false;
    core.game.ante = p.ante;
    core.game.round = p.round as i32;
    core.game.boss = p.boss;
    core.game.tag_small = p.small_tag;
    core.game.tag_big = p.big_tag;
    core.game.blind_states = bs;
    core.game.blind_on_deck = core.blind_on_deck();
    core.game.blind = None;
    core.game.pack = None;
    core.game.state = State::Shop;
    core.game.chips = 0.0;
    core.game.round_eval_dollars = 0.0;
    core.game.voucher = current_voucher;

    core.game.item_ctx.used_vouchers = used_vouchers;
    core.game.item_ctx.discount_percent = if core.game.item_ctx.used_vouchers.contains("v_liquidation") {
        50.0
    } else if core.game.item_ctx.used_vouchers.contains("v_clearance_sale") {
        25.0
    } else {
        0.0
    };
    core.game.jokers.clear();
    core.game.joker_meta.clear();
    core.game.consumables.clear();
    core.game.tags = owned_tags;

    populate_jokers(&mut core.game, &p.jokers, p.money)?;
    populate_consumables(&mut core.game, &p.consumables)?;

    core.game.dollars = p.money;
    core.game.bankrupt_at = p.bankrupt_at;
    core.game.interest_cap = p.interest_cap;
    core.game.interest_amount = p.interest_amount;
    core.game.reroll_cost = p.reroll_cost;
    core.game.free_rerolls = p.free_rerolls;
    core.game.hands_left = p.hands_left;
    core.game.hands_played_this_round = 0;
    core.game.discards_left = p.discards_left;
    core.game.discards_used = 0;
    core.game.hands_played_total = p.hands_played_total;
    core.game.unused_discards = p.unused_discards;
    core.game.skips = p.skips;
    core.game.hand_size = p.hand_limit;
    core.game.joker_slots = p.joker_limit;
    core.game.consumable_slots = p.consumable_limit;
    core.game.temp_handsize = p.temp_handsize;
    core.game.ecto_minus = p.ecto_minus;
    core.game.prob_normal = p.prob_normal;
    core.game.tarot_used_total = p.tarot_used;
    core.game.planets_used.clear();
    for i in 0..p.planets_used {
        core.game.planets_used.insert(format!("planet_{i}"));
    }
    core.game.last_hand_played = last_hand;
    core.game.most_played = most_played;
    core.game.last_tarot_planet = p.last_tarot_planet;
    core.game.boss_rerolled = p.boss_rerolled;
    core.game.idol_card = idol_card;
    core.game.mail_rank_id = p.mail_rank;
    core.game.ancient_suit = ancient_suit;
    core.game.castle_suit = castle_suit;

    if orb_small.is_some() || orb_big.is_some() {
        let fallback = core.game.orbital_choices_shown();
        core.game.pin_orbital_choices([
            orb_small.unwrap_or(fallback[0]),
            orb_big.unwrap_or(fallback[1]),
            fallback[2],
        ]);
    }

    for (ht, hl) in parsed_levels {
        core.game.levels.set_level_state(
            ht,
            hl.level,
            hl.chips,
            hl.mult,
            hl.played,
            hl.played_this_round,
            hl.visible,
        );
    }

    // Build ShopState (fail closed on any unknown/modded item key)
    let visible_hands = core.game.levels.visible_hands_pairs_order();
    core.game.shop = Some(build_shop_state(
        &p.shop_cards,
        &p.shop_vouchers,
        &p.shop_boosters,
        &visible_hands,
    )?);

    if let Some(sds) = p.starting_deck_size {
        core.game.starting_deck_size = sds;
    }
    core.game.hand.clear();
    core.game.discard_pile.clear();
    core.game.deck = deck;
    core.steps = 1;
    Ok(core)
}

fn build_shop_state(
    shop_cards: &[PublicShopCard],
    shop_vouchers: &[PublicShopVoucher],
    shop_boosters: &[PublicShopBooster],
    visible_hands: &[HandType],
) -> Result<ShopState, String> {
    let mut shop_jokers = Vec::with_capacity(shop_cards.len());
    for sc in shop_cards {
        if sc.cost < 0 {
            return Err(format!("negative shop card cost for {}", sc.key));
        }
        let ed = to_gen_edition(parse_edition(sc.edition.as_deref())?);
        let _seal = parse_seal(sc.seal.as_deref())?;
        let cset = center_set(&sc.key);
        let is_playing = sc.key == "c_base" || cset == Some("Enhanced");
        let is_joker = cset == Some("Joker") && Joker::by_key(&sc.key).is_some();
        let is_cons = matches!(cset, Some("Tarot" | "Planet" | "Spectral"));
        if !is_joker && !is_cons && !is_playing {
            return Err(format!("unknown shop card: {}", sc.key));
        }
        let front_key = if is_playing {
            match (sc.id, sc.suit.as_deref()) {
                (Some(id), Some(suit_s)) => {
                    if !(2..=14).contains(&id) {
                        return Err(format!("invalid shop playing card rank id: {id}"));
                    }
                    let suit = parse_suit(suit_s)?;
                    Some(format!("{}_{}", suit_letter(suit), rank_letter(id)))
                }
                _ => return Err(format!("shop playing card {} missing rank/suit", sc.key)),
            }
        } else {
            None
        };
        let todo_pick = if sc.key == "j_todo_list" {
            match sc.to_do_hand.as_deref() {
                Some(name) => {
                    let ht = parse_any_hand_type(name)?;
                    visible_hands
                        .iter()
                        .position(|&h| h == ht)
                        .map(|i| i + 1)
                }
                None => None,
            }
        } else {
            None
        };
        shop_jokers.push(GenCard {
            center_key: sc.key.clone(),
            front_key,
            edition: ed,
            cost: sc.cost,
            todo_pick,
            eternal: sc.eternal,
            perishable: sc.perishable,
            rental: sc.rental,
            seq: 0,
            couponed: sc.couponed,
        });
    }

    let mut voucher_cards = Vec::with_capacity(shop_vouchers.len());
    for sv in shop_vouchers {
        if sv.cost < 0 {
            return Err(format!("negative shop voucher cost for {}", sv.key));
        }
        if catalog::voucher_index(&sv.key).is_none() {
            return Err(format!("unknown shop voucher: {}", sv.key));
        }
        voucher_cards.push(GenCard {
            center_key: sv.key.clone(),
            front_key: None,
            edition: None,
            cost: sv.cost,
            todo_pick: None,
            eternal: false,
            perishable: false,
            rental: false,
            seq: 0,
            couponed: false,
        });
    }
    let mut vit = voucher_cards.into_iter();
    let shop_voucher = vit.next();
    let shop_extra_vouchers: Vec<GenCard> = vit.collect();

    let mut boosters = Vec::with_capacity(shop_boosters.len());
    for sb in shop_boosters {
        if sb.cost < 0 {
            return Err(format!("negative shop booster cost for {}", sb.key));
        }
        if !BOOSTERS.iter().any(|b| b.key == sb.key) {
            return Err(format!("unknown shop booster: {}", sb.key));
        }
        boosters.push(GenCard {
            center_key: sb.key.clone(),
            front_key: None,
            edition: None,
            cost: sb.cost,
            todo_pick: None,
            eternal: false,
            perishable: false,
            rental: false,
            seq: 0,
            couponed: sb.couponed,
        });
    }

    Ok(ShopState {
        jokers: shop_jokers,
        voucher: shop_voucher,
        extra_vouchers: shop_extra_vouchers,
        boosters,
    })
}

// ---------------------------------------------------------------------------
// Blind Select Phase (public-state/v4, phase = "BlindSelect"):
// Select Blind vs. Skip Blind (for Tag) vs. Reroll Boss (Director's Cut /
// Retcon), plus Sell Joker / Sell Consumable / Use Consumable if legal.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct PublicBlindSelect {
    #[serde(flatten)]
    pub shop_base: PublicShop,
}

pub fn blind_select_observation(p: PublicBlindSelect, config: EnvConfig) -> Result<EnvCore, String> {
    let mut base = p.shop_base;
    // BlindSelect has no active shop.
    base.shop_cards.clear();
    base.shop_vouchers.clear();
    base.shop_boosters.clear();
    let mut core = shop_observation(base, config)?;
    if !core
        .game
        .blind_states
        .iter()
        .any(|&s| s == BlindState::Select)
    {
        return Err("blind_states must contain Select during BlindSelect".into());
    }
    core.game.shop = None;
    core.game.pack = None;
    core.game.blind = None;
    core.game.state = State::BlindSelect;
    core.game.blind_on_deck = core.blind_on_deck();
    Ok(core)
}

// ---------------------------------------------------------------------------
// Booster Pack Phase (public-state/v4, phase = "Pack"):
// Arcana, Celestial, Spectral, Standard, Buffoon packs (from Shop or Tag).
// Strictly public & fail-closed on unknown/modded pack or card keys.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct PublicPackCard {
    pub key: String,
    pub edition: Option<String>,
    pub seal: Option<String>,
    pub eternal: bool,
    pub perishable: bool,
    pub rental: bool,
    pub id: Option<i32>,
    pub suit: Option<String>,
    pub to_do_hand: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct PublicPack {
    #[serde(flatten)]
    pub shop_base: PublicShop,
    pub pack_key: String,
    pub pack_choices_left: u32,
    pub pack_cards: Vec<PublicPackCard>,
    pub hand: Vec<PublicCard>,
    pub in_shop: bool,
}

pub fn pack_observation(p: PublicPack, config: EnvConfig) -> Result<EnvCore, String> {
    let Some(proto) = BOOSTERS.iter().find(|b| b.key == p.pack_key) else {
        return Err(format!("unknown booster pack key: {}", p.pack_key));
    };
    if p.pack_choices_left == 0 {
        return Err("pack_choices_left must be >= 1 during Pack phase".into());
    }
    if p.pack_cards.is_empty() {
        return Err("pack_cards cannot be empty during Pack phase".into());
    }

    // Parse dealt hand (Arcana / Spectral packs deal hand cards from the deck).
    let allow_fd_pack = p.shop_base.deck_cards.is_some();
    let mut hand = Vec::with_capacity(p.hand.len());
    for c in &p.hand {
        hand.push(parse_public_hand_card(c, "hand", allow_fd_pack)?);
    }

    // Reconcile deck: if deck_cards is None and hand is non-empty, remove hand from std deck.
    let mut base = p.shop_base;
    let deck_override = if base.deck_cards.is_none() && !hand.is_empty() {
        let (mut std_deck, _) = Deck::standard(0);
        for c in &hand {
            if let Some(pos) = std_deck
                .cards
                .iter()
                .position(|d| d.id == c.id && d.suit == c.suit)
            {
                std_deck.cards.remove(pos);
            } else {
                return Err("deck_cards required to reconcile non-standard deck".into());
            }
        }
        if std_deck.cards.len() != base.deck_count {
            return Err("deck_cards required to reconcile non-52 deck".into());
        }
        // Temporarily satisfy shop_observation's deck check; we'll set deck_override below.
        base.deck_count = 52;
        Some(std_deck)
    } else {
        None
    };

    let mut core = shop_observation(base, config)?;
    if let Some(d) = deck_override {
        core.game.deck = d;
    }

    // Build PackItem list (fail closed on unknown keys or invalid modifiers)
    let visible_hands = core.game.levels.visible_hands_pairs_order();
    let mut items = Vec::with_capacity(p.pack_cards.len());
    for pc in &p.pack_cards {
        let ed = to_gen_edition(parse_edition(pc.edition.as_deref())?);
        let seal = parse_seal(pc.seal.as_deref())?;
        let cset = center_set(&pc.key);
        let is_playing = pc.key == "c_base" || cset == Some("Enhanced");
        let is_joker = cset == Some("Joker") && Joker::by_key(&pc.key).is_some();
        let is_cons = matches!(cset, Some("Tarot" | "Planet" | "Spectral"));
        if !is_joker && !is_cons && !is_playing {
            return Err(format!("unknown pack card: {}", pc.key));
        }
        let front_key = if is_playing {
            match (pc.id, pc.suit.as_deref()) {
                (Some(id), Some(suit_s)) => {
                    if !(2..=14).contains(&id) {
                        return Err(format!("invalid pack playing card rank id: {id}"));
                    }
                    let suit = parse_suit(suit_s)?;
                    Some(format!("{}_{}", suit_letter(suit), rank_letter(id)))
                }
                _ => return Err(format!("pack playing card {} missing rank/suit", pc.key)),
            }
        } else {
            None
        };
        let todo_pick = if pc.key == "j_todo_list" {
            match pc.to_do_hand.as_deref() {
                Some(name) => {
                    let ht = parse_any_hand_type(name)?;
                    visible_hands
                        .iter()
                        .position(|&h| h == ht)
                        .map(|i| i + 1)
                }
                None => None,
            }
        } else {
            None
        };
        items.push(PackItem {
            card: GenCard {
                center_key: pc.key.clone(),
                front_key,
                edition: ed,
                cost: 0,
                todo_pick,
                eternal: pc.eternal,
                perishable: pc.perishable,
                rental: pc.rental,
                seq: 0,
                couponed: false,
            },
            seal,
        });
    }

    let hand_dealt = matches!(proto.kind, "Arcana" | "Spectral");
    core.game.hand = hand;
    if !p.in_shop {
        core.game.shop = None;
    }
    core.game.pack = Some(PackState {
        key: p.pack_key,
        kind: proto.kind,
        choices_left: p.pack_choices_left,
        cards: items,
        hand_dealt,
        interrupt: if p.in_shop {
            State::Shop
        } else {
            State::BlindSelect
        },
    });
    core.game.state = State::PackOpen;
    core.game.blind = None;
    core.game.blind_on_deck = core.blind_on_deck();
    Ok(core)
}
