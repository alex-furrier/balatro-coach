-- Public snapshot only: no game saves, seed, deck order, hidden card identity, or RNG.
local M = {}

local ALL_HANDS = {
  "High Card", "Pair", "Two Pair", "Three of a Kind", "Straight", "Flush",
  "Full House", "Four of a Kind", "Straight Flush",
  "Five of a Kind", "Flush House", "Flush Five",
}

local function edition_key(ed)
  if not ed then return nil end
  if type(ed) == "string" then return ed end
  if ed.key then return ed.key end
  if ed.foil then return "e_foil" end
  if ed.holo then return "e_holo" end
  if ed.polychrome then return "e_polychrome" end
  if ed.negative then return "e_negative" end
  if ed.type then return "e_" .. tostring(ed.type) end
  return "e_unknown"
end

local function enhancement_key(c)
  local center = c.config and c.config.center
  if not center or not center.key or center.key == "c_base" then return nil end
  return center.key
end

local function is_plain(c)
  local center = c.config and c.config.center
  return center and center.key == "c_base"
    and not c.edition and not c.seal and not c.debuff
    and (not c.ability or ((not c.ability.bonus or c.ability.bonus == 0)
    and (not c.ability.perma_bonus or c.ability.perma_bonus == 0))) or false
end

local function public_card_fields(c, include_forced)
  local base = c.base or {}
  local ab = c.ability or {}
  local entry = {
    visible = true,
    rank = base.value,
    suit = base.suit,
    enhancement = enhancement_key(c),
    edition = edition_key(c.edition),
    seal = c.seal,
    perma_bonus = ab.perma_bonus or 0,
    plain = is_plain(c),
    debuffed = not not c.debuff,
    played_this_ante = not not ab.played_this_ante,
  }
  if include_forced then
    entry.forced_selection = not not ab.forced_selection
  end
  return entry
end

local function hand_card(c)
  if c.facing ~= "front" or (c.ability and c.ability.wheel_flipped) then
    return {
      visible = false,
      forced_selection = not not (c.ability and c.ability.forced_selection),
    }
  end
  return public_card_fields(c, true)
end

local function discard_card(c)
  -- Cards in G.discard are visually face-down in the pile, but were publicly
  -- seen when played/discarded unless dealt face-down (ability.wheel_flipped).
  if c.ability and c.ability.wheel_flipped then
    return {hidden = true, visible = false}
  end
  local entry = public_card_fields(c, false)
  entry.hidden = false
  return entry
end

local function deck_sort_key(c)
  return table.concat({
    tostring(c.rank or ""),
    tostring(c.suit or ""),
    tostring(c.enhancement or ""),
    tostring(c.edition or ""),
    tostring(c.seal or ""),
    string.format("%012.2f", c.perma_bonus or 0),
    c.debuffed and "1" or "0",
    c.played_this_ante and "1" or "0",
  }, "|")
end

local function joker_entry(c, dollars)
  local center = c.config and c.config.center
  local key = center and center.key or "j_unknown"
  local ab = c.ability or {}
  local chips = nil
  if key == "j_rocket" then
    chips = type(ab.extra) == "table" and type(ab.extra.dollars) == "number" and ab.extra.dollars or nil
  elseif key == "j_egg" then
    chips = type(ab.extra_value) == "number" and ab.extra_value or 0
  elseif key == "j_yorick" then
    chips = type(ab.yorick_discards) == "number" and ab.yorick_discards or nil
  elseif key == "j_bootstraps" then
    chips = dollars
  elseif type(ab.extra) == "table" and type(ab.extra.chips) == "number" then
    chips = ab.extra.chips
  end
  local extra = nil
  if key == "j_turtle_bean" then
    extra = type(ab.extra) == "table" and type(ab.extra.h_size) == "number" and ab.extra.h_size or nil
  elseif type(ab.extra) == "number" then
    extra = ab.extra
  end
  local x_mult = type(ab.x_mult) == "number" and ab.x_mult or nil
  if key == "j_caino" and type(ab.caino_xmult) == "number" then
    x_mult = ab.caino_xmult
  end
  return {
    key = key,
    edition = edition_key(c.edition),
    eternal = not not ab.eternal,
    perishable = not not ab.perishable,
    rental = not not ab.rental,
    perish_tally = type(ab.perish_tally) == "number" and math.max(0, math.floor(ab.perish_tally)) or 0,
    debuffed = not not c.debuff,
    sell_value = type(c.sell_cost) == "number" and c.sell_cost or nil,
    pinned = not not c.pinned,
    mult = type(ab.mult) == "number" and ab.mult or nil,
    t_mult = type(ab.t_mult) == "number" and ab.t_mult or nil,
    t_chips = type(ab.t_chips) == "number" and ab.t_chips or nil,
    x_mult = x_mult,
    chips = chips,
    extra = extra,
    hands_played_at_create = type(ab.hands_played_at_create) == "number" and ab.hands_played_at_create or nil,
    invis_rounds = type(ab.invis_rounds) == "number" and ab.invis_rounds or nil,
    to_do_hand = type(ab.to_do_poker_hand) == "string" and ab.to_do_poker_hand or nil,
  }
end

local function consumable_entry(c)
  local center = c.config and c.config.center
  return {
    key = center and center.key or "c_unknown",
    edition = edition_key(c.edition),
    sell_value = type(c.sell_cost) == "number" and c.sell_cost or nil,
  }
end

local function shop_card_entry(c)
  local center = c.config and c.config.center
  local key = center and center.key or "unknown"
  local ab = c.ability or {}
  local entry = {
    key = key,
    cost = type(c.cost) == "number" and c.cost or 0,
    edition = edition_key(c.edition),
    eternal = not not ab.eternal,
    perishable = not not ab.perishable,
    rental = not not ab.rental,
    couponed = not not ab.couponed,
  }
  if key == "c_base" or (center and center.set == "Enhanced") then
    local base = c.base or {}
    entry.rank = base.value
    entry.suit = base.suit
    if type(base.id) == "number" then entry.id = base.id end
    if type(c.seal) == "string" and #c.seal > 0 then entry.seal = c.seal end
  end
  if key == "j_todo_list" and type(ab.to_do_poker_hand) == "string" then
    entry.to_do_hand = ab.to_do_poker_hand
  end
  return entry
end

local function shop_voucher_entry(c)
  local center = c.config and c.config.center
  return {
    key = center and center.key or "v_unknown",
    cost = type(c.cost) == "number" and c.cost or 0,
  }
end

local function shop_booster_entry(c)
  local center = c.config and c.config.center
  local ab = c.ability or {}
  return {
    key = center and center.key or "p_unknown",
    cost = type(c.cost) == "number" and c.cost or 0,
    couponed = not not ab.couponed,
  }
end

local function pack_card_entry(c)
  local center = c.config and c.config.center
  local key = center and center.key or "unknown"
  local ab = c.ability or {}
  local entry = {
    key = key,
    edition = edition_key(c.edition),
    seal = c.seal,
    eternal = not not ab.eternal,
    perishable = not not ab.perishable,
    rental = not not ab.rental,
  }
  if key == "c_base" or (center and center.set == "Enhanced") then
    local base = c.base or {}
    entry.rank = base.value
    entry.suit = base.suit
    if type(base.id) == "number" then entry.id = base.id end
    if type(c.seal) == "string" and #c.seal > 0 then entry.seal = c.seal end
  end
  if key == "j_todo_list" and type(ab.to_do_poker_hand) == "string" then
    entry.to_do_hand = ab.to_do_poker_hand
  end
  return entry
end

local function is_pack_state(g)
  if not g or not g.STATES then return false end
  local s = g.STATE
  local st = g.STATES
  return s == st.TAROT_PACK
    or s == st.PLANET_PACK
    or s == st.SPECTRAL_PACK
    or s == st.STANDARD_PACK
    or s == st.BUFFOON_PACK
    or (st.SMODS_BOOSTER_OPENED ~= nil and s == st.SMODS_BOOSTER_OPENED)
end

local function infer_pack_key(g, card_count, choices_left)
  local ob = g.opened_booster or (SMODS and SMODS.OPENED_BOOSTER)
  if ob and ob.config and ob.config.center and type(ob.config.center.key) == "string" then
    return ob.config.center.key
  end
  if g.GAME and type(g.GAME.pack_key) == "string" and #g.GAME.pack_key > 0 then
    return g.GAME.pack_key
  end
  local s, st = g.STATE, g.STATES
  local mega = choices_left >= 2
  if s == st.TAROT_PACK then
    return mega and "p_arcana_mega_1" or (card_count >= 5 and "p_arcana_jumbo_1" or "p_arcana_normal_1")
  elseif s == st.PLANET_PACK then
    return mega and "p_celestial_mega_1" or (card_count >= 5 and "p_celestial_jumbo_1" or "p_celestial_normal_1")
  elseif s == st.SPECTRAL_PACK then
    return mega and "p_spectral_mega_1" or (card_count >= 4 and "p_spectral_jumbo_1" or "p_spectral_normal_1")
  elseif s == st.STANDARD_PACK then
    return mega and "p_standard_mega_1" or (card_count >= 5 and "p_standard_jumbo_1" or "p_standard_normal_1")
  elseif s == st.BUFFOON_PACK then
    return mega and "p_buffoon_mega_1" or (card_count >= 4 and "p_buffoon_jumbo_1" or "p_buffoon_normal_1")
  end
  return nil
end

local function populate_shared(g, p)
  local game, r = g.GAME, g.GAME.current_round
  local rr = game.round_resets or {}
  local ante = rr.ante or 1

  -- Remaining deck composition (canonically sorted multiset, identical to the
  -- public "View Deck -> Remaining" screen; zero draw-order information).
  p.deck_count = g.deck and g.deck.cards and #g.deck.cards or 0
  if g.deck and g.deck.cards then
    local dc = {}
    for i, c in ipairs(g.deck.cards) do
      dc[i] = public_card_fields(c, false)
    end
    table.sort(dc, function(a, b) return deck_sort_key(a) < deck_sort_key(b) end)
    p.deck_cards = dc
  end
  p.starting_deck_size = game.starting_deck_size

  for i, c in ipairs(g.jokers.cards) do
    p.jokers[i] = joker_entry(c, game.dollars)
  end

  p.consumable_count = g.consumeables and g.consumeables.cards and #g.consumeables.cards or 0
  if g.consumeables and g.consumeables.cards then
    for i, c in ipairs(g.consumeables.cards) do
      p.consumables[i] = consumable_entry(c)
    end
  end

  for _, name in ipairs(ALL_HANDS) do
    local h = game.hands and game.hands[name]
    if h then
      p.levels[name] = {
        level = h.level or 1,
        chips = h.chips,
        mult = h.mult,
        played = h.played or 0,
        played_this_round = h.played_this_round or 0,
        visible = h.visible ~= false,
      }
    end
  end

  p.hand_limit = (g.hand and g.hand.config and g.hand.config.card_limit) or 8
  p.joker_limit = g.jokers.config and g.jokers.config.card_limit
  p.consumable_limit = g.consumeables and g.consumeables.config and g.consumeables.config.card_limit or 2
  p.hands_played_total = game.hands_played or 0
  p.unused_discards = game.unused_discards or 0
  p.skips = game.skips or 0
  p.temp_handsize = type(rr.temp_handsize) == "number" and math.max(0, math.floor(rr.temp_handsize)) or 0
  p.ecto_minus = game.ecto_minus or 0
  p.prob_normal = game.probabilities and game.probabilities.normal or 1
  p.last_hand_played = game.last_hand_played
  if r.most_played_poker_hand then
    p.most_played = r.most_played_poker_hand
  else
    local best_name, best_played = "High Card", -1
    for _, name in ipairs(ALL_HANDS) do
      local h = game.hands and game.hands[name]
      if h and (h.played or 0) > best_played then
        best_played = h.played or 0
        best_name = name
      end
    end
    p.most_played = best_name
  end
  p.last_tarot_planet = game.last_tarot_planet
  p.boss_rerolled = not not rr.boss_rerolled

  if r.idol_card and r.idol_card.rank and r.idol_card.suit then
    p.idol_card = {rank = r.idol_card.rank, suit = r.idol_card.suit}
  end
  if r.mail_card and r.mail_card.rank then
    p.mail_rank = r.mail_card.rank
  end
  if r.ancient_card and r.ancient_card.suit then
    p.ancient_suit = r.ancient_card.suit
  end
  if r.castle_card and r.castle_card.suit then
    p.castle_suit = r.castle_card.suit
  end

  local cu = game.consumeable_usage_total
  p.tarot_used = cu and cu.tarot or 0
  p.spectral_used = cu and cu.spectral or 0
  -- Distinct Planet keys ever used (matches Game::planets_used.len() for Satellite & obs-v5).
  if game.consumeable_usage and type(game.consumeable_usage) == "table" then
    local distinct_planets = 0
    for _, entry in pairs(game.consumeable_usage) do
      if type(entry) == "table" and entry.set == "Planet" and (entry.count or 0) > 0 then
        distinct_planets = distinct_planets + 1
      end
    end
    p.planets_used = distinct_planets
  else
    p.planets_used = cu and cu.planet or 0
  end

  p.voucher_count = 0
  if game.used_vouchers then
    for k, v in pairs(game.used_vouchers) do
      if v then
        p.vouchers[#p.vouchers + 1] = k
        p.voucher_count = p.voucher_count + 1
      end
    end
    table.sort(p.vouchers)
  else
    p.voucher_count = nil
  end

  p.tag_count = game.tags and #game.tags or 0
  if game.tags then
    for _, t in ipairs(game.tags) do
      local tk = type(t) == "string" and t or (type(t) == "table" and (t.key or (t.config and t.config.key)))
      if tk then p.tags[#p.tags + 1] = tk end
    end
  end

  if rr.blind_states then
    p.blind_states = {rr.blind_states.Small, rr.blind_states.Big, rr.blind_states.Boss}
  end
  local function key_of(x)
    if type(x) == "string" then return x elseif type(x) == "table" then return x.key end
  end
  local function orbital_hand_for(slot)
    local orb = game.orbital_choices and game.orbital_choices[ante]
    if type(orb) == "table" and type(orb[slot]) == "string" and #orb[slot] > 0 then
      return orb[slot]
    end
    local raw_tag = rr.blind_tags and rr.blind_tags[slot]
    if type(raw_tag) == "table" and type(raw_tag.ability) == "table"
        and type(raw_tag.ability.orbital_hand) == "string" and #raw_tag.ability.orbital_hand > 0 then
      return raw_tag.ability.orbital_hand
    end
    local bs_key = slot == "Small" and "small" or (slot == "Big" and "big" or nil)
    local opt = bs_key and g.blind_select_opts and g.blind_select_opts[bs_key]
    if type(opt) == "table" then
      local tag_obj = opt.tag or (opt.config and opt.config.tag)
      if type(tag_obj) == "table" and type(tag_obj.ability) == "table"
          and type(tag_obj.ability.orbital_hand) == "string" and #tag_obj.ability.orbital_hand > 0 then
        return tag_obj.ability.orbital_hand
      end
    end
    return nil
  end
  if rr.blind_choices and rr.blind_tags and g.P_CENTERS then
    local o = {
      boss = key_of(rr.blind_choices.Boss),
      small_tag = key_of(rr.blind_tags.Small),
      big_tag = key_of(rr.blind_tags.Big),
      orbital_small = orbital_hand_for("Small"),
      orbital_big = orbital_hand_for("Big"),
      unlocked = {},
      discovered = {},
    }
    for k, c in pairs(g.P_CENTERS) do
      if (c.set == "Joker" or c.set == "Voucher") and c.unlocked ~= false then
        o.unlocked[#o.unlocked + 1] = k
      end
      if (k == "j_blueprint" or k == "e_negative" or k == "e_foil" or k == "e_holo" or k == "e_polychrome") and c.discovered then
        o.discovered[#o.discovered + 1] = k
      end
    end
    table.sort(o.unlocked)
    table.sort(o.discovered)
    p.opening = o
  end
end

function M.snapshot(g)
  if not g or not g.GAME or not g.STATES then return nil end
  local game, r = g.GAME, g.GAME.current_round
  if not r or not g.jokers then return nil end
  local rr = game.round_resets or {}
  local ante = rr.ante or 1

  if g.STATE == g.STATES.SELECTING_HAND then
    if not game.blind or not g.hand then return nil end
    local p = {
      schema = "public-state/v4",
      phase = "Playing",
      ante = ante,
      round = game.round,
      stake = game.stake,
      chips = game.chips,
      requirement = game.blind.chips,
      blind_dollars = game.blind.dollars,
      blind = game.blind.config and game.blind.config.blind and game.blind.config.blind.key,
      hands_left = r.hands_left,
      discards_left = r.discards_left,
      hands_played = r.hands_played,
      discards_used = r.discards_used,
      money = game.dollars,
      bankrupt_at = game.bankrupt_at or 0,
      interest_cap = game.interest_cap or 25,
      interest_amount = game.interest_amount or 1,
      reroll_cost = r.reroll_cost or 5,
      free_rerolls = r.free_rerolls or 0,
      joker_count = #g.jokers.cards,
      deck = game.selected_back and game.selected_back.effect and game.selected_back.effect.center and game.selected_back.effect.center.key,
      cards = {},
      discarded = {},
      jokers = {},
      consumables = {},
      vouchers = {},
      tags = {},
      levels = {},
    }
    for i, c in ipairs(g.hand.cards) do p.cards[i] = hand_card(c) end
    if g.discard and g.discard.cards then
      for i, c in ipairs(g.discard.cards) do p.discarded[i] = discard_card(c) end
    end
    p.blind_triggered = not not game.blind.triggered
    p.blind_disabled = not not game.blind.disabled
    if game.blind.hands and type(game.blind.hands) == "table" then
      local eye = {}
      for name, used in pairs(game.blind.hands) do
        if used then eye[#eye + 1] = name end
      end
      table.sort(eye)
      if #eye > 0 then p.eye_hands = eye end
    end
    if type(game.blind.only_hand) == "string" then
      p.mouth_only = game.blind.only_hand
    end
    populate_shared(g, p)
    return p
  end

  if g.STATE == g.STATES.SHOP then
    if not g.shop_jokers or not g.shop_vouchers or not g.shop_booster then return nil end
    local p = {
      schema = "public-state/v4",
      phase = "Shop",
      ante = ante,
      round = game.round,
      stake = game.stake,
      hands_left = r.hands_left or 0,
      discards_left = r.discards_left or 0,
      money = game.dollars,
      bankrupt_at = game.bankrupt_at or 0,
      interest_cap = game.interest_cap or 25,
      interest_amount = game.interest_amount or 1,
      reroll_cost = r.reroll_cost or 5,
      free_rerolls = r.free_rerolls or 0,
      joker_count = #g.jokers.cards,
      deck = game.selected_back and game.selected_back.effect and game.selected_back.effect.center and game.selected_back.effect.center.key,
      jokers = {},
      consumables = {},
      vouchers = {},
      tags = {},
      levels = {},
      shop_cards = {},
      shop_vouchers = {},
      shop_boosters = {},
      current_voucher = type(r.voucher) == "string" and r.voucher or nil,
    }
    if g.shop_jokers.cards then
      for i, c in ipairs(g.shop_jokers.cards) do
        p.shop_cards[i] = shop_card_entry(c)
      end
    end
    if g.shop_vouchers.cards then
      for i, c in ipairs(g.shop_vouchers.cards) do
        p.shop_vouchers[i] = shop_voucher_entry(c)
      end
    end
    if g.shop_booster.cards then
      for i, c in ipairs(g.shop_booster.cards) do
        p.shop_boosters[i] = shop_booster_entry(c)
      end
    end
    populate_shared(g, p)
    return p
  end

  if g.STATE == g.STATES.BLIND_SELECT then
    -- Skip transient animation frames before/after BlindSelect when blind_states
    -- has already transitioned to Current or hasn't yet marked a blind Select.
    local bs = rr.blind_states
    if not bs then return nil end
    local has_select = (bs.Small == "Select" or bs.Big == "Select" or bs.Boss == "Select")
    local has_current = (bs.Small == "Current" or bs.Big == "Current" or bs.Boss == "Current")
    if not has_select or has_current then return nil end
    local p = {
      schema = "public-state/v4",
      phase = "BlindSelect",
      ante = ante,
      round = game.round,
      stake = game.stake,
      hands_left = r.hands_left or 0,
      discards_left = r.discards_left or 0,
      money = game.dollars,
      bankrupt_at = game.bankrupt_at or 0,
      interest_cap = game.interest_cap or 25,
      interest_amount = game.interest_amount or 1,
      reroll_cost = r.reroll_cost or 5,
      free_rerolls = r.free_rerolls or 0,
      joker_count = #g.jokers.cards,
      deck = game.selected_back and game.selected_back.effect and game.selected_back.effect.center and game.selected_back.effect.center.key,
      jokers = {},
      consumables = {},
      vouchers = {},
      tags = {},
      levels = {},
      current_voucher = type(r.voucher) == "string" and r.voucher or nil,
    }
    populate_shared(g, p)
    return p
  end

  if is_pack_state(g) then
    if not g.pack_cards or not g.pack_cards.cards or #g.pack_cards.cards == 0 then
      return nil
    end
    local choices_left = game.pack_choices
    if type(choices_left) ~= "number" or choices_left < 1 then
      return nil
    end
    local pack_key = infer_pack_key(g, #g.pack_cards.cards, choices_left)
    if not pack_key then return nil end
    local needs_hand = g.STATE == g.STATES.TAROT_PACK or g.STATE == g.STATES.SPECTRAL_PACK
    local hand_cards = g.hand and g.hand.cards or {}
    local deck_cards_len = g.deck and g.deck.cards and #g.deck.cards or 0
    local hand_limit = (g.hand and g.hand.config and g.hand.config.card_limit) or 8
    -- Wait for dealt hand animation on Arcana/Spectral packs when deck is non-empty.
    if needs_hand and #hand_cards == 0 and deck_cards_len > 0 and hand_limit > 0 then
      return nil
    end
    local in_shop = (game.PACK_INTERRUPT == g.STATES.SHOP)
      or (g.shop_jokers ~= nil and g.shop_vouchers ~= nil and g.shop_booster ~= nil)
    local p = {
      schema = "public-state/v4",
      phase = "Pack",
      ante = ante,
      round = game.round,
      stake = game.stake,
      hands_left = r.hands_left or 0,
      discards_left = r.discards_left or 0,
      money = game.dollars,
      bankrupt_at = game.bankrupt_at or 0,
      interest_cap = game.interest_cap or 25,
      interest_amount = game.interest_amount or 1,
      reroll_cost = r.reroll_cost or 5,
      free_rerolls = r.free_rerolls or 0,
      joker_count = #g.jokers.cards,
      deck = game.selected_back and game.selected_back.effect and game.selected_back.effect.center and game.selected_back.effect.center.key,
      jokers = {},
      consumables = {},
      vouchers = {},
      tags = {},
      levels = {},
      pack_key = pack_key,
      pack_choices_left = choices_left,
      pack_cards = {},
      hand = {},
      in_shop = in_shop,
      current_voucher = type(r.voucher) == "string" and r.voucher or nil,
    }
    for i, c in ipairs(g.pack_cards.cards) do
      p.pack_cards[i] = pack_card_entry(c)
    end
    if needs_hand or #hand_cards > 0 then
      for i, c in ipairs(hand_cards) do
        p.hand[i] = hand_card(c)
      end
    end
    if in_shop then
      p.shop_cards = {}
      p.shop_vouchers = {}
      p.shop_boosters = {}
      if g.shop_jokers and g.shop_jokers.cards then
        for i, c in ipairs(g.shop_jokers.cards) do
          p.shop_cards[i] = shop_card_entry(c)
        end
      end
      if g.shop_vouchers and g.shop_vouchers.cards then
        for i, c in ipairs(g.shop_vouchers.cards) do
          p.shop_vouchers[i] = shop_voucher_entry(c)
        end
      end
      if g.shop_booster and g.shop_booster.cards then
        for i, c in ipairs(g.shop_booster.cards) do
          p.shop_boosters[i] = shop_booster_entry(c)
        end
      end
    end
    populate_shared(g, p)
    return p
  end

  return nil
end

M.is_pack_state = is_pack_state
return M
