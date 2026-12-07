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
        card("j1", "j_joker"),
        card("j2", "j_blueprint", { ability = { eternal = true } }),
      },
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

  -- Face-down cards (facing == "back" and wheel_flipped)
  assert_fail(G, log, { action = "Play", slots = { 4 } }, "Playing", "face-down")
  assert_fail(G, log, { action = "Play", slots = { 5 } }, "Playing", "face-down")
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
  G.round_eval = { get_UIE_by_ID = function(_, id) return id == "cash_out_button" and { id = "cash_out_button" } or nil end }
  assert(E.current_phase(G) == "RoundEval", "expected RoundEval phase")
  assert_ok(G, { action = "Cash Out" }, "RoundEval")
  assert(#log == 1 and log[1].fn == "cash_out" and type(log[1].arg) == "table" and type(log[1].arg.config) == "table")

  -- Cash Out fails closed while round_eval is still tallying rewards (no cash_out_button yet)
  G, log = make_G(STATES.ROUND_EVAL)
  G.STATE_COMPLETE = true
  G.round_eval = { get_UIE_by_ID = function() return nil end }
  assert_fail(G, log, { action = "Cash Out" }, "RoundEval", "cash_out_button not ready")
  G.round_eval = nil
  assert_fail(G, log, { action = "Cash Out" }, "RoundEval", "round_eval not ready")
  G.STATE_COMPLETE = false
  assert_fail(G, log, { action = "Cash Out" }, "RoundEval", "still animating")

  -- Cash Out also succeeds when cash_out_button lives in G.I.UIBOX
  G, log = make_G(STATES.ROUND_EVAL)
  G.STATE_COMPLETE = true
  G.round_eval = { get_UIE_by_ID = function() return nil end }
  G.I = { UIBOX = { { get_UIE_by_ID = function(_, id) return id == "cash_out_button" and { id = "cash_out_button" } or nil end } } }
  assert_ok(G, { action = "Cash Out" }, "RoundEval")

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

print("test_exec.lua: ALL PASSED")
