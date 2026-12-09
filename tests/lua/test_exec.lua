local E = dofile("mod/BalatroCoach/exec.lua")

local STATES = {
  SELECTING_HAND = 1,
  SHOP = 5,
  BLIND_SELECT = 7,
  ROUND_EVAL = 8,
  TAROT_PACK = 999,
  PLANET_PACK = 998,
  SPECTRAL_PACK = 997,
  STANDARD_PACK = 996,
  BUFFOON_PACK = 995,
  SMODS_BOOSTER_OPENED = 994,
  MENU = 11,
}

local function card(id, key, opts)
  opts = opts or {}
  return {
    id = id,
    facing = opts.facing or "front",
    pinned = opts.pinned or false,
    T = opts.x and { x = opts.x } or nil,
    VT = opts.x and { x = opts.x } or nil,
    config = key and { center = { key = key } } or {},
    ability = opts.ability or {},
  }
end

local function make_G(state)
  local log = {}
  local function rec(name)
    return function(arg)
      log[#log + 1] = { fn = name, arg = arg }
    end
  end
  local hand = {
    cards = {
      card("h1", "c_base"),
      card("h2", "c_base"),
      card("h3", "c_base"),
      card("h4", "c_base", { facing = "back" }),
      card("h5", "c_base", { ability = { wheel_flipped = true } }),
    },
    highlighted = {},
  }
  function hand:unhighlight_all()
    self.highlighted = {}
    log[#log + 1] = { fn = "unhighlight_all" }
  end
  function hand:add_to_highlighted(c, silent)
    self.highlighted[#self.highlighted + 1] = c
    log[#log + 1] = { fn = "add_to_highlighted", card = c, silent = silent }
  end

  local select_btn = { id = "ui_select_btn" }
  local skip_btn = { id = "ui_skip_btn" }
  local tag_container_btn = { id = "ui_tag_container" }

  local G = {
    STATE = state,
    STATES = STATES,
    CONTROLLER = { locked = false },
    GAME = {
      blind_on_deck = "Small",
      current_round = { discards_left = 2 },
      round_resets = {
        blind_choices = { Small = "bl_small", Big = "bl_big", Boss = "bl_hook" },
        blind_tags = { Small = { key = "tag_double" }, Big = { key = "tag_foil" } },
      },
    },
    P_BLINDS = {
      bl_small = { key = "bl_small" },
      bl_big = { key = "bl_big" },
      bl_hook = { key = "bl_hook" },
    },
    blind_select_opts = {
      small = {
        get_UIE_by_ID = function(_, id)
          if id == "select_blind_button" then return select_btn end
          if id == "tag_Small" then return { children = { {}, skip_btn } } end
          return nil
        end,
      },
      big = {
        get_UIE_by_ID = function(_, id)
          if id == "tag_container" then return tag_container_btn end
          return nil
        end,
      },
    },
    hand = hand,
    jokers = {
      cards = {
        card("j1", "j_joker", { x = 10 }),
        card("j2", "j_blueprint", { x = 20, ability = { eternal = true } }),
        card("j3", "j_brainstorm", { x = 30 }),
      },
      set_ranks = function(self)
        log[#log + 1] = { fn = "jokers_set_ranks", count = #self.cards }
      end,
      align_cards = function(self)
        log[#log + 1] = { fn = "jokers_align_cards", count = #self.cards }
      end,
    },
    consumeables = {
      cards = {
        card("c1", "c_death"),
        card("c2", "c_hermit", { facing = "back" }),
      },
    },
    shop_jokers = {
      cards = {
        card("s1", "j_hanging_chad"),
        card("s2", "c_mercury"),
        card("s3", nil), -- no center key
      },
    },
    shop_vouchers = { cards = { card("v1", "v_grabber") } },
    shop_booster = { cards = { card("b1", "p_arcana_normal_1") } },
    pack_cards = {
      cards = {
        card("p1", "c_chariot"),
        card("p2", "c_empress", { facing = "back" }),
      },
    },
    FUNCS = {
      play_cards_from_highlighted = rec("play"),
      discard_cards_from_highlighted = rec("discard"),
      use_card = rec("use_card"),
      sell_card = rec("sell_card"),
      buy_from_shop = rec("buy_from_shop"),
      reroll_shop = rec("reroll_shop"),
      toggle_shop = rec("toggle_shop"),
      select_blind = rec("select_blind"),
      skip_blind = rec("skip_blind"),
      reroll_boss = rec("reroll_boss"),
      skip_booster = rec("skip_booster"),
      cash_out = rec("cash_out"),
    },
  }
  return G, log, { select_btn = select_btn, skip_btn = skip_btn, tag_container_btn = tag_container_btn }
end

local function assert_ok(G, choice, phase)
  local ok, err = E.can_exec(G, choice, phase)
  assert(ok, "expected can_exec ok, got: " .. tostring(err))
  local eok, eerr = E.execute(G, choice, phase)
  assert(eok, "expected execute ok, got: " .. tostring(eerr))
end

local function assert_fail(G, log, choice, phase, pattern)
  local before = #log
  local ok, err = E.can_exec(G, choice, phase)
  assert(not ok, "expected can_exec fail for " .. tostring(choice and choice.action))
  if pattern then assert(tostring(err):find(pattern, 1, true), "err '" .. tostring(err) .. "' missing '" .. pattern .. "'") end
  local eok, eerr = E.execute(G, choice, phase)
  assert(not eok and eerr == err, "execute must fail identically to can_exec")
  assert(#log == before, "failed execute must not invoke any G.FUNCS or highlight")
end

-- 1. Playing phase: Play, Discard, Use Consumable (with targets & without), Sell Joker/Consumable
do
  local G, log = make_G(STATES.SELECTING_HAND)
  assert_ok(G, { action = "Play", slots = { 3, 1 } }, "Playing")
  assert(log[1].fn == "unhighlight_all")
  assert(log[2].fn == "add_to_highlighted" and log[2].card.id == "h3" and log[2].silent == true)
  assert(log[3].fn == "add_to_highlighted" and log[3].card.id == "h1" and log[3].silent == true)
  assert(log[4].fn == "play" and log[4].arg == nil)

  G, log = make_G(STATES.SELECTING_HAND)
  assert_ok(G, { action = "Discard", slots = { 2 } }, "Playing")
  assert(log[2].card.id == "h2" and log[3].fn == "discard" and log[3].arg == nil)

  G, log = make_G(STATES.SELECTING_HAND)
  assert_ok(G, { action = "Use Consumable", slot = 1, item_key = "c_death", target_slots = { 2, 1 } }, "Playing")
  assert(log[1].fn == "unhighlight_all")
  assert(log[2].card.id == "h2" and log[3].card.id == "h1")
  assert(log[4].fn == "use_card" and log[4].arg.config.ref_table.id == "c1")

  G, log = make_G(STATES.SELECTING_HAND)
  assert_ok(G, { action = "Use Consumable", slot = 1 }, "Playing")
  assert(#log == 1 and log[1].fn == "use_card" and log[1].arg.config.ref_table.id == "c1")

  G, log = make_G(STATES.SELECTING_HAND)
  assert_ok(G, { action = "Sell Joker", slot = 1, item_key = "j_joker" }, "Playing")
  assert(#log == 1 and log[1].fn == "sell_card" and log[1].arg.config.ref_table.id == "j1")

  G, log = make_G(STATES.SELECTING_HAND)
  assert_ok(G, { action = "Sell Consumable", slot = 1, item_key = "c_death" }, "Playing")
  assert(#log == 1 and log[1].fn == "sell_card" and log[1].arg.config.ref_table.id == "c1")
end

-- 2. Shop phase: Buy, Buy & Use, Buy Voucher, Open Pack, Reroll, Next Round, Sell/Use
do
  local G, log = make_G(STATES.SHOP)
  assert_ok(G, { action = "Buy", slot = 1, item_key = "j_hanging_chad" }, "Shop")
  assert(log[1].fn == "buy_from_shop" and log[1].arg.config.ref_table.id == "s1" and log[1].arg.config.id == nil)

  G, log = make_G(STATES.SHOP)
  assert_ok(G, { action = "Buy & Use", slot = 2, item_key = "c_mercury" }, "Shop")
  assert(log[1].fn == "buy_from_shop" and log[1].arg.config.ref_table.id == "s2" and log[1].arg.config.id == "buy_and_use")

  -- item_key allowed when card.config.center.key is absent
  G, log = make_G(STATES.SHOP)
  assert_ok(G, { action = "Buy", slot = 3, item_key = "j_any" }, "Shop")
  assert(log[1].fn == "buy_from_shop" and log[1].arg.config.ref_table.id == "s3")

  G, log = make_G(STATES.SHOP)
  assert_ok(G, { action = "Buy Voucher", slot = 1, item_key = "v_grabber" }, "Shop")
  assert(log[1].fn == "use_card" and log[1].arg.config.ref_table.id == "v1")

  G, log = make_G(STATES.SHOP)
  assert_ok(G, { action = "Open Pack", slot = 1, item_key = "p_arcana_normal_1" }, "Shop")
  assert(log[1].fn == "use_card" and log[1].arg.config.ref_table.id == "b1")

  G, log = make_G(STATES.SHOP)
  assert_ok(G, { action = "Reroll" }, "Shop")
  assert(log[1].fn == "reroll_shop" and log[1].arg == nil)

  G, log = make_G(STATES.SHOP)
  assert_ok(G, { action = "Next Round" }, "Shop")
  assert(log[1].fn == "toggle_shop" and log[1].arg == nil)

  G, log = make_G(STATES.SHOP)
  assert_ok(G, { action = "Sell Joker", slot = 1 }, "Shop")
  assert_ok(G, { action = "Use Consumable", slot = 1 }, "Shop")
  assert(#log == 2 and log[1].fn == "sell_card" and log[2].fn == "use_card")
end

-- 3. BlindSelect phase: Select Blind (UI + fallback), Skip Blind (tag_<deck>, tag_container, fallback), Reroll Boss
do
  local G, log, ui = make_G(STATES.BLIND_SELECT)
  assert_ok(G, { action = "Select Blind" }, "BlindSelect")
  assert(log[1].fn == "select_blind" and log[1].arg == ui.select_btn)

  -- Fallback when blind_select_opts is absent
  G, log = make_G(STATES.BLIND_SELECT)
  G.blind_select_opts = nil
  assert_ok(G, { action = "Select Blind" }, "BlindSelect")
  assert(log[1].fn == "select_blind" and log[1].arg.config.ref_table.key == "bl_small")

  -- Skip via tag_Small.children[2]
  G, log, ui = make_G(STATES.BLIND_SELECT)
  assert_ok(G, { action = "Skip Blind" }, "BlindSelect")
  assert(log[1].fn == "skip_blind" and log[1].arg == ui.skip_btn)

  -- Skip via tag_container
  G, log, ui = make_G(STATES.BLIND_SELECT)
  G.GAME.blind_on_deck = "Big"
  assert_ok(G, { action = "Skip Blind" }, "BlindSelect")
  assert(log[1].fn == "skip_blind" and log[1].arg == ui.tag_container_btn)

  -- Skip via fallback
  G, log = make_G(STATES.BLIND_SELECT)
  G.blind_select_opts = nil
  assert_ok(G, { action = "Skip Blind" }, "BlindSelect")
  assert(log[1].fn == "skip_blind" and log[1].arg.config.ref_table.key == "tag_double")

  -- Reroll Boss
  G, log = make_G(STATES.BLIND_SELECT)
  assert_ok(G, { action = "Reroll Boss" }, "BlindSelect")
  assert(log[1].fn == "reroll_boss" and log[1].arg == nil)
end

-- 4. Pack phase: Pick Pack (with & without target_slots), Skip Pack, across booster states
do
  local G, log = make_G(STATES.TAROT_PACK)
  assert_ok(G, { action = "Pick Pack", slot = 1, item_key = "c_chariot", target_slots = { 3, 2 } }, "Pack")
  assert(log[1].fn == "unhighlight_all")
  assert(log[2].card.id == "h3" and log[3].card.id == "h2")
  assert(log[4].fn == "use_card" and log[4].arg.config.ref_table.id == "p1")

  G, log = make_G(STATES.BUFFOON_PACK)
  assert_ok(G, { action = "Pick Pack", slot = 1 }, "Pack")
  assert(#log == 1 and log[1].fn == "use_card" and log[1].arg.config.ref_table.id == "p1")

  G, log = make_G(STATES.SMODS_BOOSTER_OPENED)
  assert_ok(G, { action = "Skip Pack" }, "Pack")
  assert(#log == 1 and log[1].fn == "skip_booster" and log[1].arg == nil)
end

-- 5. Fail-closed guards
do
  -- nil G / nil choice
  local ok1 = E.can_exec(nil, { action = "Play", slots = { 1 } }, "Playing")
  assert(not ok1)
  local G, log = make_G(STATES.SELECTING_HAND)
  assert_fail(G, log, nil, "Playing", "missing choice")

  -- Locked controller
  G.CONTROLLER.locked = true
  assert_fail(G, log, { action = "Play", slots = { 1 } }, "Playing", "locked")
  G.CONTROLLER.locked = false

  -- Wrong expected_phase & unsupported state
  assert_fail(G, log, { action = "Play", slots = { 1 } }, "Shop", "phase mismatch")
  G.STATE = STATES.MENU
  assert_fail(G, log, { action = "Play", slots = { 1 } }, "Playing", "unsupported game state")
  G.STATE = STATES.SELECTING_HAND

  -- Face-down hand cards (The Wheel / House / Fish / Mark) are legally playable/discardable,
  -- while face-down consumables and pack cards still fail closed.
  assert_ok(G, { action = "Play", slots = { 4 } }, "Playing")
  assert_ok(G, { action = "Play", slots = { 5 } }, "Playing")
  assert_fail(G, log, { action = "Use Consumable", slot = 2 }, "Playing", "face-down")

  -- Out-of-range, invalid, empty, duplicate slots
  assert_fail(G, log, { action = "Play", slots = {} }, "Playing", "empty")
  assert_fail(G, log, { action = "Play", slots = { 0 } }, "Playing", "invalid")
  assert_fail(G, log, { action = "Play", slots = { 99 } }, "Playing", "out of range")
  assert_fail(G, log, { action = "Play", slots = { 1.5 } }, "Playing", "invalid")
  assert_fail(G, log, { action = "Play", slots = { 1, 1 } }, "Playing", "duplicate")
  assert_fail(G, log, { action = "Sell Joker", slot = 9 }, "Playing", "out of range")

  -- Mismatched item_key
  assert_fail(G, log, { action = "Sell Joker", slot = 1, item_key = "j_wrong" }, "Playing", "item_key mismatch")

  -- Eternal joker & 0 discards & Boss skip
  assert_fail(G, log, { action = "Sell Joker", slot = 2 }, "Playing", "eternal")
  G.GAME.current_round.discards_left = 0
  assert_fail(G, log, { action = "Discard", slots = { 1 } }, "Playing", "no discards")

  G, log = make_G(STATES.BLIND_SELECT)
  G.GAME.blind_on_deck = "Boss"
  assert_fail(G, log, { action = "Skip Blind" }, "BlindSelect", "boss")

  -- Face-down pack card & item_key mismatch in pack
  G, log = make_G(STATES.TAROT_PACK)
  assert_fail(G, log, { action = "Pick Pack", slot = 2 }, "Pack", "face-down")
  assert_fail(G, log, { action = "Pick Pack", slot = 1, item_key = "c_wrong" }, "Pack", "item_key mismatch")
end

-- 6. RoundEval / Cash Out + fail-closed checks
do
  local G, log = make_G(STATES.ROUND_EVAL)
  G.STATE_COMPLETE = true
  local co_btn = { id = "cash_out_button", config = { button = "cash_out" } }
  G.round_eval = { get_UIE_by_ID = function(_, id) return id == "cash_out_button" and co_btn or nil end }
  assert(E.current_phase(G) == "RoundEval", "expected RoundEval phase")
  assert_ok(G, { action = "Cash Out" }, "RoundEval")
  assert(#log == 1 and log[1].fn == "cash_out" and log[1].arg == co_btn and co_btn.config.button == nil)
  -- Second Cash Out while still transitioning must fail closed (prevents double cash-out & watchdog trip)
  assert_fail(G, log, { action = "Cash Out" }, "RoundEval", "already triggered")

  -- Cash Out fails closed while round_eval is still tallying rewards (no cash_out_button yet)
  G, log = make_G(STATES.ROUND_EVAL)
  G.STATE_COMPLETE = true
  G.round_eval = { get_UIE_by_ID = function() return nil end }
  assert_fail(G, log, { action = "Cash Out" }, "RoundEval", "cash_out_button not ready")
  G.round_eval = nil
  assert_fail(G, log, { action = "Cash Out" }, "RoundEval", "round_eval not ready")
  G.STATE_COMPLETE = false
  assert_fail(G, log, { action = "Cash Out" }, "RoundEval", "still animating")

  -- Cash Out also succeeds when cash_out_button lives in G.I.UIBOX (skipping stale disabled button from prior round)
  G, log = make_G(STATES.ROUND_EVAL)
  G.STATE_COMPLETE = true
  G.round_eval = { get_UIE_by_ID = function() return nil end }
  local stale_co = { id = "cash_out_button", config = { button = nil } }
  local fresh_co = { id = "cash_out_button", config = { button = "cash_out" } }
  G.I = {
    UIBOX = {
      { get_UIE_by_ID = function(_, id) return id == "cash_out_button" and stale_co or nil end },
      { get_UIE_by_ID = function(_, id) return id == "cash_out_button" and fresh_co or nil end },
    },
  }
  assert_ok(G, { action = "Cash Out" }, "RoundEval")
  assert(log[1].arg == fresh_co and fresh_co.config.button == nil)

  -- Locked controller fails closed
  G, log = make_G(STATES.ROUND_EVAL)
  G.STATE_COMPLETE = true
  G.round_eval = { get_UIE_by_ID = function(_, id) return id == "cash_out_button" and { id = "cash_out_button" } or nil end }
  G.CONTROLLER.locked = true
  assert_fail(G, log, { action = "Cash Out" }, "RoundEval", "locked")
  G.CONTROLLER.locked = false

  -- Missing G.FUNCS.cash_out fails closed
  G.FUNCS.cash_out = nil
  assert_fail(G, log, { action = "Cash Out" }, "RoundEval", "cash_out unavailable")

  -- Phase mismatch fails closed
  G, log = make_G(STATES.ROUND_EVAL)
  assert_fail(G, log, { action = "Cash Out" }, "Shop", "phase mismatch")
  G, log = make_G(STATES.SELECTING_HAND)
  assert_fail(G, log, { action = "Cash Out" }, "Playing", "requires RoundEval")
end

-- 7. Move Joker reordering, T.x sync, align_cards/set_ranks, cross-phase inventory actions, & fail-closed guards
do
  -- Move Joker forward (1 -> 3)
  local G, log = make_G(STATES.SELECTING_HAND)
  assert_ok(G, { action = "Move Joker", from_index = 1, to_index = 3, item_key = "j_joker" }, "Playing")
  assert(G.jokers.cards[1].id == "j2" and G.jokers.cards[2].id == "j3" and G.jokers.cards[3].id == "j1",
    "Move Joker 1->3 must reorder G.jokers.cards")
  assert(G.jokers.cards[1].T.x == 10 and G.jokers.cards[2].T.x == 20 and G.jokers.cards[3].T.x == 30,
    "Move Joker must reassign T.x in slot order so CardArea sort preserves new order")
  assert(G.jokers.cards[3].VT.x == 30, "Move Joker must update VT.x when present")
  assert(log[1].fn == "jokers_set_ranks" and log[2].fn == "jokers_align_cards")

  -- Move Joker backward (3 -> 1) via slot fallback
  G, log = make_G(STATES.SHOP)
  assert_ok(G, { action = "Move Joker", slot = 3, to_index = 1, item_key = "j_brainstorm" }, "Shop")
  assert(G.jokers.cards[1].id == "j3" and G.jokers.cards[2].id == "j1" and G.jokers.cards[3].id == "j2")

  -- Cross-phase Move Joker, Sell Joker, Sell Consumable, Use Consumable in BlindSelect & Pack
  for _, st_phase in ipairs({ { STATES.BLIND_SELECT, "BlindSelect" }, { STATES.TAROT_PACK, "Pack" } }) do
    G, log = make_G(st_phase[1])
    assert_ok(G, { action = "Move Joker", from_index = 2, to_index = 1 }, st_phase[2])
    assert_ok(G, { action = "Sell Joker", slot = 2 }, st_phase[2])
    assert_ok(G, { action = "Sell Consumable", slot = 1 }, st_phase[2])
    assert_ok(G, { action = "Use Consumable", slot = 1 }, st_phase[2])
  end

  -- Move Joker fail-closed guards
  G, log = make_G(STATES.SELECTING_HAND)
  assert_fail(G, log, { action = "Move Joker", from_index = 1 }, "Playing", "invalid Move Joker to_index")
  assert_fail(G, log, { action = "Move Joker", from_index = 0, to_index = 2 }, "Playing", "invalid Move Joker from_index")
  assert_fail(G, log, { action = "Move Joker", from_index = 1, to_index = 9 }, "Playing", "to_index out of range")
  assert_fail(G, log, { action = "Move Joker", from_index = 9, to_index = 1 }, "Playing", "from_index out of range")
  assert_fail(G, log, { action = "Move Joker", from_index = 2, to_index = 2 }, "Playing", "equals to_index")
  assert_fail(G, log, { action = "Move Joker", from_index = 1, to_index = 2, item_key = "j_wrong" }, "Playing", "item_key mismatch")
  G.jokers.cards[1].pinned = true
  assert_fail(G, log, { action = "Move Joker", from_index = 1, to_index = 2 }, "Playing", "pinned")
  assert_fail(G, log, { action = "Move Joker", from_index = 2, to_index = 1 }, "Playing", "cannot move onto pinned joker")
  G.jokers.cards[1].pinned = false
  G.jokers = nil
  assert_fail(G, log, { action = "Move Joker", from_index = 1, to_index = 2 }, "Playing", "G.jokers unavailable")

  G, log = make_G(STATES.ROUND_EVAL)
  assert_fail(G, log, { action = "Move Joker", from_index = 1, to_index = 2 }, "RoundEval", "Move Joker invalid in RoundEval")
end

-- 8. Exhaustive contract test: 100% of Rust policy-emittable action kinds execute cleanly
do
  local cases = {
    { action = "Play", state = STATES.SELECTING_HAND, phase = "Playing", choice = { action = "Play", slots = { 1, 2 } } },
    { action = "Discard", state = STATES.SELECTING_HAND, phase = "Playing", choice = { action = "Discard", slots = { 1 } } },
    { action = "Use Consumable", state = STATES.SELECTING_HAND, phase = "Playing", choice = { action = "Use Consumable", slot = 1 } },
    { action = "Sell Joker", state = STATES.SELECTING_HAND, phase = "Playing", choice = { action = "Sell Joker", slot = 1 } },
    { action = "Sell Consumable", state = STATES.SELECTING_HAND, phase = "Playing", choice = { action = "Sell Consumable", slot = 1 } },
    { action = "Move Joker", state = STATES.SELECTING_HAND, phase = "Playing", choice = { action = "Move Joker", from_index = 1, to_index = 3 } },
    { action = "Reach", state = STATES.SELECTING_HAND, phase = "Playing", choice = { action = "Reach", from_index = 3, to_index = 1 } },
    { action = "Buy", state = STATES.SHOP, phase = "Shop", choice = { action = "Buy", slot = 1 } },
    { action = "Buy & Use", state = STATES.SHOP, phase = "Shop", choice = { action = "Buy & Use", slot = 2 } },
    { action = "Buy Voucher", state = STATES.SHOP, phase = "Shop", choice = { action = "Buy Voucher", slot = 1 } },
    { action = "Open Pack", state = STATES.SHOP, phase = "Shop", choice = { action = "Open Pack", slot = 1 } },
    { action = "Reroll", state = STATES.SHOP, phase = "Shop", choice = { action = "Reroll" } },
    { action = "Next Round", state = STATES.SHOP, phase = "Shop", choice = { action = "Next Round" } },
    { action = "Select Blind", state = STATES.BLIND_SELECT, phase = "BlindSelect", choice = { action = "Select Blind" } },
    { action = "Skip Blind", state = STATES.BLIND_SELECT, phase = "BlindSelect", choice = { action = "Skip Blind" } },
    { action = "Reroll Boss", state = STATES.BLIND_SELECT, phase = "BlindSelect", choice = { action = "Reroll Boss" } },
    { action = "Pick Pack", state = STATES.TAROT_PACK, phase = "Pack", choice = { action = "Pick Pack", slot = 1 } },
    { action = "Skip Pack", state = STATES.TAROT_PACK, phase = "Pack", choice = { action = "Skip Pack" } },
    { action = "Cash Out", state = STATES.ROUND_EVAL, phase = "RoundEval", choice = { action = "Cash Out" }, round_eval = true },
  }
  local covered = {}
  for _, tc in ipairs(cases) do
    local G = make_G(tc.state)
    if tc.round_eval then
      G.STATE_COMPLETE = true
      G.round_eval = { get_UIE_by_ID = function(_, id) return id == "cash_out_button" and { id = "cash_out_button" } or nil end }
    end
    assert_ok(G, tc.choice, tc.phase)
    covered[tc.action] = true
  end
  assert(type(E.SUPPORTED_ACTIONS) == "table" and #E.SUPPORTED_ACTIONS == #cases,
    "SUPPORTED_ACTIONS must match exhaustive contract list")
  for _, act in ipairs(E.SUPPORTED_ACTIONS) do
    assert(covered[act], "missing exhaustive exec test for action: " .. tostring(act))
  end
end

-- 9. Autoplay stuck-state watchdog unit tests
do
  local wd = E.new_watchdog(3)
  -- Immediate pause on exec failure
  local pause, reason = wd:on_attempt("sigA", false, "unsupported action: Bogus")
  assert(pause == true and reason == "Auto paused: unsupported action: Bogus")

  -- State advancing never pauses
  for i = 1, 5 do
    local p, r = wd:on_attempt("sig_" .. tostring(i), true, nil)
    assert(p == false and r == nil, "advancing states must not trip watchdog")
  end

  -- Same state stuck for 3 consecutive attempts pauses on 3rd attempt
  local p1, r1 = wd:on_attempt("stuck_sig", true, nil)
  assert(p1 == false and r1 == nil)
  local p2, r2 = wd:on_attempt("stuck_sig", true, nil)
  assert(p2 == false and r2 == nil)
  local p3, r3 = wd:on_attempt("stuck_sig", true, nil)
  assert(p3 == true and r3 and r3:find("Auto paused:", 1, true) and r3:find("3 attempts", 1, true),
    "expected watchdog pause on 3rd consecutive stuck attempt, got: " .. tostring(r3))

  -- After tripping, watchdog resets cleanly
  local p4 = wd:on_attempt("stuck_sig", true, nil)
  assert(p4 == false, "watchdog must reset after tripping")
  wd:reset()
  assert(wd.last_sig == nil and wd.same_count == 0)
end

-- 10. Cycle-aware watchdog: 2-cycle oscillation, Move Joker cycle-breaking fallback, and step_key reset
do
  local G = make_G(STATES.SELECTING_HAND)
  local wd = E.new_watchdog(3, 2)
  local sk1 = E.step_key({ phase = "Playing", ante = 1, round = 1, hands_left = 4, discards_left = 3, money = 4, chips = 0 }, "Playing")
  local sk2 = E.step_key({ phase = "Playing", ante = 1, round = 1, hands_left = 3, discards_left = 3, money = 4, chips = 120 }, "Playing")
  assert(sk1 ~= sk2, "step_key must change when hands_left/chips change")

  local move12 = { action = "Move Joker", from_index = 1, to_index = 2 }
  local move21 = { action = "Move Joker", from_index = 2, to_index = 1 }
  local bad_alt = { action = "Play", slots = { 99 } } -- illegal slot, must be skipped
  local play_alt = { action = "Play", slots = { 1, 2 } }

  -- Step 1 (State A): Move Joker 1 -> 2 allowed
  local c1, err1, broke1 = wd:choose_move(G, "Playing", "sigA", sk1, { move12, bad_alt, play_alt })
  assert(c1 == move12 and err1 == nil and broke1 == false)
  local pa1, ra1 = wd:on_attempt("sigA", true, nil, "Move Joker", sk1)
  assert(pa1 == false and ra1 == nil and wd.consec_moves == 1)

  -- Step 2 (State B): Move Joker 2 -> 1 allowed
  local c2, err2, broke2 = wd:choose_move(G, "Playing", "sigB", sk1, { move21, bad_alt, play_alt })
  assert(c2 == move21 and err2 == nil and broke2 == false)
  local pa2, ra2 = wd:on_attempt("sigB", true, nil, "Move Joker", sk1)
  assert(pa2 == false and ra2 == nil and wd.consec_moves == 2)

  -- Step 3 (Back at State A -> 2-cycle AND consec_moves >= 2): must pick top legal non-Move-Joker alt (play_alt, skipping bad_alt)
  local c3, err3, broke3 = wd:choose_move(G, "Playing", "sigA", sk1, { move12, bad_alt, play_alt })
  assert(c3 == play_alt and err3 == nil and broke3 == true,
    "expected cycle-breaking fallback to play_alt, got: " .. tostring(c3 and c3.action) .. " err=" .. tostring(err3))
  -- Recording the cycle-breaking move in on_attempt must NOT trip state cycle detection!
  local pa3, ra3 = wd:on_attempt("sigA", true, nil, c3.action, sk1, broke3)
  assert(pa3 == false and ra3 == nil and wd.consec_moves == 0,
    "cycle-breaking move must not trip on_attempt, got: " .. tostring(ra3))

  -- After step_key advances (e.g. hand played), Move Joker history resets cleanly
  local c4, err4, broke4 = wd:choose_move(G, "Playing", "sigA", sk2, { move12, play_alt })
  assert(c4 == move12 and err4 == nil and broke4 == false, "step_key advance must clear seen_sigs & consec_moves")

  -- Move Joker loop with NO legal non-Move-Joker alternative must pause with 'Auto paused: move loop detected'
  wd:reset()
  assert(wd:on_attempt("sigA", true, nil, "Move Joker", sk1) == false)
  assert(wd:on_attempt("sigB", true, nil, "Move Joker", sk1) == false)
  local c5, err5, broke5 = wd:choose_move(G, "Playing", "sigA", sk1, { move12, move21, bad_alt })
  assert(c5 == nil and broke5 == false and err5 == "Auto paused: move loop detected",
    "expected move loop pause when no safe alternative exists, got: " .. tostring(err5))

  -- 3-state Move Joker chain (A -> B -> C) trips on 3rd Move Joker via consec_moves >= 2 even without revisiting A
  wd:reset()
  assert(wd:on_attempt("sigA", true, nil, "Move Joker", sk1) == false)
  assert(wd:on_attempt("sigB", true, nil, "Move Joker", sk1) == false)
  local c6, err6, broke6 = wd:choose_move(G, "Playing", "sigC", sk1, { move12, play_alt })
  assert(c6 == play_alt and err6 == nil and broke6 == true, "expected consec_moves limit to break 3-step Move Joker chain")

  -- Multi-step non-Move-Joker cycle (A -> B -> A) detected by choose_move and on_attempt
  wd:reset()
  assert(wd:on_attempt("sigA", true, nil, "Reroll", sk1) == false)
  assert(wd:on_attempt("sigB", true, nil, "Reroll", sk1) == false)
  local c7, err7 = wd:choose_move(G, "Playing", "sigA", sk1, { play_alt })
  assert(c7 == nil and err7 == "Auto paused: state cycle detected", "expected state cycle pause, got: " .. tostring(err7))

  wd:reset()
  assert(wd:on_attempt("sigA", true, nil, "Reroll", sk1) == false)
  assert(wd:on_attempt("sigB", true, nil, "Reroll", sk1) == false)
  local p_cyc, r_cyc = wd:on_attempt("sigA", true, nil, "Reroll", sk1)
  assert(p_cyc == true and r_cyc == "Auto paused: state cycle detected",
    "expected on_attempt to catch A->B->A cycle, got: " .. tostring(r_cyc))
end

-- Phase 1: c_death seats source (target_slots[2]) to the right of dest (target_slots[1]) before use_card
do
  local G, calls = make_G(STATES.SELECTING_HAND)
  local c1 = { config = { center = { key = "c_base" } }, T = { x = 10 }, VT = { x = 10 }, id = "src_king" }
  local c2 = { config = { center = { key = "c_base" } }, T = { x = 20 }, VT = { x = 20 }, id = "mid_card" }
  local c3 = { config = { center = { key = "c_base" } }, T = { x = 30 }, VT = { x = 30 }, id = "dst_two" }
  local ranked, aligned = 0, 0
  G.hand.cards = { c1, c2, c3 }
  G.hand.set_ranks = function() ranked = ranked + 1 end
  G.hand.align_cards = function() aligned = aligned + 1 end
  G.consumeables.cards = { { config = { center = { key = "c_death" } }, ability = {} } }
  -- target_slots = { dest=3, source=1 }: source < dest, so exec must swap slots 3 and 1
  local ok, err = E.execute(G, {
    action = "Use Consumable",
    slot = 1,
    item_key = "c_death",
    target_slots = { 3, 1 },
  }, "Playing")
  assert(ok, "c_death exec failed: " .. tostring(err))
  assert(G.hand.cards[1].id == "dst_two" and G.hand.cards[3].id == "src_king",
    "c_death must place source to the right of dest")
  assert(G.hand.cards[1].T.x == 10 and G.hand.cards[3].T.x == 30,
    "c_death swap must update T.x")
  assert(ranked == 1 and aligned == 1, "c_death swap must call set_ranks and align_cards")
  assert(#G.hand.highlighted == 2, "c_death must highlight both cards")
end

-- Phase 1: Reach swaps two hand cards in Playing phase
do
  local G = make_G(STATES.SELECTING_HAND)
  local cards = {}
  for i = 1, 11 do
    cards[i] = { config = { center = { key = "c_base" } }, T = { x = i * 10 }, VT = { x = i * 10 }, tag = i }
  end
  G.hand.cards = cards
  local ok, err = E.execute(G, { action = "Reach", from_index = 11, to_index = 2 }, "Playing")
  assert(ok, "Reach exec failed: " .. tostring(err))
  assert(G.hand.cards[2].tag == 11 and G.hand.cards[11].tag == 2, "Reach must swap hand cards")
  assert(G.hand.cards[2].T.x == 20 and G.hand.cards[11].T.x == 110, "Reach must preserve slot T.x")
end

-- Phase 2: Play with non-ascending slots rearranges played cards in G.hand.cards left-to-right before playing
do
  local G = make_G(STATES.SELECTING_HAND)
  local c1 = { config = { center = { key = "c_base" } }, T = { x = 10 }, VT = { x = 10 }, tag = "five" }
  local c2 = { config = { center = { key = "c_base" } }, T = { x = 20 }, VT = { x = 20 }, tag = "mid" }
  local c3 = { config = { center = { key = "c_base" } }, T = { x = 30 }, VT = { x = 30 }, tag = "king" }
  local ranked, aligned = 0, 0
  G.hand.cards = { c1, c2, c3 }
  G.hand.set_ranks = function() ranked = ranked + 1 end
  G.hand.align_cards = function() aligned = aligned + 1 end
  local ok, err = E.execute(G, { action = "Play", slots = { 3, 1 } }, "Playing")
  assert(ok, "reordered Play exec failed: " .. tostring(err))
  assert(G.hand.cards[1].tag == "king" and G.hand.cards[2].tag == "mid" and G.hand.cards[3].tag == "five",
    "Play must rearrange played cards into optimal left-to-right order")
  assert(G.hand.cards[1].T.x == 10 and G.hand.cards[3].T.x == 30, "Play rearrange must preserve slot T.x")
  assert(ranked == 1 and aligned == 1, "Play rearrange must call set_ranks and align_cards")
end

print("test_exec.lua: ALL PASSED")
