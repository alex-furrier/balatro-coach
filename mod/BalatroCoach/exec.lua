-- Fail-closed 1-click move execution across Playing, Shop, BlindSelect, Pack, and RoundEval.
local E = {}
local PACK_KEYS = { "TAROT_PACK", "PLANET_PACK", "SPECTRAL_PACK", "STANDARD_PACK", "BUFFOON_PACK", "SMODS_BOOSTER_OPENED" }

local function is_pack_state(G)
  local st = G and G.STATES
  if not st then return false end
  for _, k in ipairs(PACK_KEYS) do if st[k] ~= nil and G.STATE == st[k] then return true end end
  return false
end

function E.current_phase(G)
  local st = G and G.STATES
  if not st then return nil end
  if G.STATE == st.SELECTING_HAND then return "Playing" end
  if G.STATE == st.SHOP then return "Shop" end
  if G.STATE == st.BLIND_SELECT then return "BlindSelect" end
  if st.ROUND_EVAL ~= nil and G.STATE == st.ROUND_EVAL then return "RoundEval" end
  return is_pack_state(G) and "Pack" or nil
end

local function is_pos_int(n) return type(n) == "number" and n >= 1 and n == math.floor(n) end
local function is_face_down(c) return not c or c.facing == "back" or (c.ability and c.ability.wheel_flipped) end
local function need_fn(F, name)
  if type(F[name]) == "function" then return F[name] end
  return nil, "G.FUNCS." .. name .. " unavailable"
end

local function check_card(area, slot, item_key, label, allow_face_down)
  if not is_pos_int(slot) then return nil, "invalid " .. label .. " slot" end
  local card = area and area.cards and area.cards[slot]
  if not card then return nil, label .. " slot out of range: " .. tostring(slot) end
  if not allow_face_down and is_face_down(card) then return nil, "face-down " .. label .. " card" end
  local key = card.config and card.config.center and card.config.center.key
  if type(item_key) == "string" and #item_key > 0 and key ~= nil and key ~= item_key then
    return nil, "item_key mismatch: expected " .. item_key .. ", got " .. tostring(key)
  end
  return card
end

local function check_hand_slots(G, slots)
  if type(slots) ~= "table" or #slots == 0 then return nil, "missing or empty slots" end
  local h = G.hand
  if not h or type(h.cards) ~= "table" or type(h.unhighlight_all) ~= "function" or type(h.add_to_highlighted) ~= "function" then
    return nil, "G.hand unavailable"
  end
  local seen, cards = {}, {}
  for _, idx in ipairs(slots) do
    if not is_pos_int(idx) then return nil, "invalid hand slot: " .. tostring(idx) end
    if seen[idx] then return nil, "duplicate hand slot: " .. tostring(idx) end
    seen[idx] = true
    local card, err = check_card(h, idx, nil, "hand", true)
    if not card then return nil, err end
    cards[#cards + 1] = card
  end
  return cards
end

local function highlight_hand(G, cards)
  if not cards then return end
  G.hand:unhighlight_all()
  for _, c in ipairs(cards) do G.hand:add_to_highlighted(c, true) end
end

local function swap_hand_slots(G, i, j)
  local h = G and G.hand
  local cards = h and h.cards
  if type(cards) ~= "table" or i == j or not cards[i] or not cards[j] then return end
  local xi = cards[i].T and type(cards[i].T.x) == "number" and cards[i].T.x or nil
  local xj = cards[j].T and type(cards[j].T.x) == "number" and cards[j].T.x or nil
  cards[i], cards[j] = cards[j], cards[i]
  if xi ~= nil and cards[i].T then
    cards[i].T.x = xi
    if cards[i].VT then cards[i].VT.x = xi end
  end
  if xj ~= nil and cards[j].T then
    cards[j].T.x = xj
    if cards[j].VT then cards[j].VT.x = xj end
  end
  if type(h.set_ranks) == "function" then h:set_ranks() end
  if type(h.align_cards) == "function" then h:align_cards() end
end

local function arrange_play_slots(G, slots)
  if type(slots) ~= "table" or #slots <= 1 then return end
  local sorted = true
  for i = 1, #slots - 1 do
    if slots[i] > slots[i + 1] then sorted = false; break end
  end
  if sorted then return end
  local h = G and G.hand
  local hcards = h and h.cards
  if type(hcards) ~= "table" then return end
  local target_slots = {}
  local ordered_cards = {}
  local xs = {}
  for i = 1, #slots do
    target_slots[i] = slots[i]
    ordered_cards[i] = hcards[slots[i]]
  end
  table.sort(target_slots)
  for i = 1, #target_slots do
    local c = hcards[target_slots[i]]
    if c and c.T and type(c.T.x) == "number" then xs[i] = c.T.x end
  end
  for i = 1, #target_slots do
    local s = target_slots[i]
    local c = ordered_cards[i]
    hcards[s] = c
    if xs[i] ~= nil and c and c.T then
      c.T.x = xs[i]
      if c.VT then c.VT.x = xs[i] end
    end
  end
  if type(h.set_ranks) == "function" then h:set_ranks() end
  if type(h.align_cards) == "function" then h:align_cards() end
end

local function blind_on_deck(G)
  local g = G.GAME
  if not g then return nil end
  if type(g.blind_on_deck) == "string" and #g.blind_on_deck > 0 then return g.blind_on_deck end
  local bs = g.round_resets and g.round_resets.blind_states
  for _, k in ipairs({ "Small", "Big", "Boss" }) do if bs and bs[k] == "Select" then return k end end
  return nil
end

local SIMPLE = {
  Reroll = { "Shop", "reroll_shop" },
  ["Next Round"] = { "Shop", "toggle_shop" },
  ["Reroll Boss"] = { "BlindSelect", "reroll_boss" },
  ["Skip Pack"] = { "Pack", "skip_booster" },
}

local function is_cash_out_btn_active(btn)
  return btn ~= nil and (type(btn.config) ~= "table" or btn.config.button ~= nil)
end

local function find_cash_out_button(G)
  local disabled_btn = nil
  if G.round_eval and G.round_eval.get_UIE_by_ID then
    local btn = G.round_eval:get_UIE_by_ID("cash_out_button")
    if is_cash_out_btn_active(btn) then return btn, true end
    if btn then disabled_btn = btn end
  end
  local boxes = G.I and G.I.UIBOX
  if type(boxes) == "table" then
    for i = #boxes, 1, -1 do
      local b = boxes[i]
      if b and b.get_UIE_by_ID then
        local btn = b:get_UIE_by_ID("cash_out_button")
        if is_cash_out_btn_active(btn) then return btn, true end
        if btn and not disabled_btn then disabled_btn = btn end
      end
    end
  end
  return disabled_btn, false
end

local function cash_out_ready(G)
  if G.STATE_COMPLETE == false then return nil, "round_eval still animating" end
  if not G.round_eval then return nil, "round_eval not ready" end
  local btn, active = find_cash_out_button(G)
  if not btn then return nil, "cash_out_button not ready" end
  if not active then return nil, "cash_out already triggered" end
  return btn, nil
end

local function plan_exec(G, choice, expected_phase)
  if type(G) ~= "table" or not G.STATES or not G.FUNCS then return nil, "missing G/STATES/FUNCS" end
  if G.CONTROLLER and G.CONTROLLER.locked then return nil, "controller locked" end
  if type(choice) ~= "table" or type(choice.action) ~= "string" then return nil, "missing choice/action" end
  local phase = E.current_phase(G)
  if not phase then return nil, "unsupported game state" end
  if expected_phase ~= nil and phase ~= expected_phase then
    return nil, "phase mismatch: expected " .. tostring(expected_phase) .. ", got " .. phase
  end
  local act, F = choice.action, G.FUNCS
  if act == "Cash Out" then
    if phase ~= "RoundEval" then return nil, "Cash Out requires RoundEval" end
    local btn, rerr = cash_out_ready(G)
    if not btn then return nil, rerr end
    local fn, err = need_fn(F, "cash_out")
    if not fn then return nil, err end
    return function()
      if type(btn.config) ~= "table" then btn.config = {} end
      fn(btn)
      btn.config.button = nil
    end
  end
  if SIMPLE[act] then
    if phase ~= SIMPLE[act][1] then return nil, act .. " requires " .. SIMPLE[act][1] end
    if act == "Next Round" and G.STATE_COMPLETE == false then return nil, "shop still animating" end
    local fn, err = need_fn(F, SIMPLE[act][2])
    return fn and function() fn(nil) end or nil, err
  end
  if act == "Play" or act == "Discard" then
    if phase ~= "Playing" then return nil, act .. " requires Playing" end
    local dl = G.GAME and G.GAME.current_round and G.GAME.current_round.discards_left
    if act == "Discard" and type(dl) == "number" and dl <= 0 then return nil, "no discards left" end
    local fn, err = need_fn(F, act == "Play" and "play_cards_from_highlighted" or "discard_cards_from_highlighted")
    if not fn then return nil, err end
    local cards, cerr = check_hand_slots(G, choice.slots)
    if not cards then return nil, cerr end
    if act == "Play" then
      local play_slots = choice.slots
      return function()
        arrange_play_slots(G, play_slots)
        highlight_hand(G, cards)
        fn(nil)
      end
    end
    return function() highlight_hand(G, cards); fn(nil) end
  end
  if act == "Use Consumable" or act == "Pick Pack" then
    local ok = (act == "Use Consumable" and (phase == "Playing" or phase == "Shop" or phase == "BlindSelect" or phase == "Pack"))
      or (act == "Pick Pack" and phase == "Pack")
    if not ok then return nil, act .. " invalid in " .. phase end
    local fn, err = need_fn(F, "use_card")
    if not fn then return nil, err end
    local card, cerr = check_card(act == "Use Consumable" and G.consumeables or G.pack_cards, choice.slot, choice.item_key, act)
    if not card then return nil, cerr end
    local targets, terr
    if type(choice.target_slots) == "table" and #choice.target_slots > 0 then
      targets, terr = check_hand_slots(G, choice.target_slots)
      if not targets then return nil, terr end
    end
    local card_key = (card.config and card.config.center and card.config.center.key) or choice.item_key
    local death_swap_dest, death_swap_src = nil, nil
    if card_key == "c_death" and type(choice.target_slots) == "table" and #choice.target_slots == 2 then
      -- target_slots = { dest, source }: Death copies the RIGHTMOST card onto the LEFTMOST.
      local dest_idx, src_idx = choice.target_slots[1], choice.target_slots[2]
      if src_idx < dest_idx then
        death_swap_dest, death_swap_src = dest_idx, src_idx
      end
    end
    return function()
      if death_swap_dest and death_swap_src then
        swap_hand_slots(G, death_swap_dest, death_swap_src)
      end
      highlight_hand(G, targets)
      fn({ config = { ref_table = card } })
    end
  end
  if act == "Sell Joker" or act == "Sell Consumable" then
    if phase ~= "Playing" and phase ~= "Shop" and phase ~= "BlindSelect" and phase ~= "Pack" then
      return nil, act .. " invalid in " .. phase
    end
    local fn, err = need_fn(F, "sell_card")
    if not fn then return nil, err end
    local card, cerr = check_card(act == "Sell Joker" and G.jokers or G.consumeables, choice.slot, choice.item_key, act)
    if not card then return nil, cerr end
    if act == "Sell Joker" and card.ability and card.ability.eternal then return nil, "cannot sell eternal joker" end
    return function() fn({ config = { ref_table = card } }) end
  end
  if act == "Move Joker" then
    if phase ~= "Playing" and phase ~= "Shop" and phase ~= "BlindSelect" and phase ~= "Pack" then
      return nil, "Move Joker invalid in " .. phase
    end
    local jokers = G.jokers
    if not jokers or type(jokers.cards) ~= "table" then return nil, "G.jokers unavailable" end
    local cards = jokers.cards
    local from_idx = choice.from_index or choice.slot
    local to_idx = choice.to_index or choice.target_slot
    if not is_pos_int(from_idx) then return nil, "invalid Move Joker from_index" end
    if not is_pos_int(to_idx) then return nil, "invalid Move Joker to_index" end
    if from_idx > #cards then return nil, "Move Joker from_index out of range: " .. tostring(from_idx) end
    if to_idx > #cards then return nil, "Move Joker to_index out of range: " .. tostring(to_idx) end
    if from_idx == to_idx then return nil, "Move Joker from_index equals to_index" end
    local card = cards[from_idx]
    if not card then return nil, "Move Joker card missing at " .. tostring(from_idx) end
    if card.pinned then return nil, "cannot move pinned joker" end
    if cards[to_idx] and cards[to_idx].pinned then return nil, "cannot move onto pinned joker" end
    local key = card.config and card.config.center and card.config.center.key
    if type(choice.item_key) == "string" and #choice.item_key > 0 and key ~= nil and key ~= choice.item_key then
      return nil, "item_key mismatch: expected " .. choice.item_key .. ", got " .. tostring(key)
    end
    return function()
      local xs = {}
      for i = 1, #cards do
        if cards[i] and cards[i].T and type(cards[i].T.x) == "number" then
          xs[i] = cards[i].T.x
        end
      end
      local moved = table.remove(cards, from_idx)
      table.insert(cards, to_idx, moved)
      for i = 1, #cards do
        if xs[i] ~= nil and cards[i] and cards[i].T then
          cards[i].T.x = xs[i]
          if cards[i].VT then cards[i].VT.x = xs[i] end
        end
      end
      if type(jokers.set_ranks) == "function" then jokers:set_ranks() end
      if type(jokers.align_cards) == "function" then jokers:align_cards() end
    end
  end
  if act == "Reach" then
    if phase ~= "Playing" then return nil, "Reach requires Playing" end
    local h = G.hand
    if not h or type(h.cards) ~= "table" then return nil, "G.hand unavailable" end
    local cards = h.cards
    local from_idx = choice.from_index or choice.slot
    local to_idx = choice.to_index or choice.target_slot
    if not is_pos_int(from_idx) then return nil, "invalid Reach from_index" end
    if not is_pos_int(to_idx) then return nil, "invalid Reach to_index" end
    if from_idx > #cards then return nil, "Reach from_index out of range: " .. tostring(from_idx) end
    if to_idx > #cards then return nil, "Reach to_index out of range: " .. tostring(to_idx) end
    if from_idx == to_idx then return nil, "Reach from_index equals to_index" end
    return function() swap_hand_slots(G, from_idx, to_idx) end
  end
  if act == "Buy" or act == "Buy & Use" or act == "Buy Voucher" or act == "Open Pack" then
    if phase ~= "Shop" then return nil, act .. " requires Shop" end
    local is_shop = (act == "Buy" or act == "Buy & Use")
    local area = is_shop and G.shop_jokers or (act == "Buy Voucher" and G.shop_vouchers or G.shop_booster)
    local fn, err = need_fn(F, is_shop and "buy_from_shop" or "use_card")
    if not fn then return nil, err end
    local card, cerr = check_card(area, choice.slot, choice.item_key, act)
    if not card then return nil, cerr end
    return function() fn({ config = { ref_table = card, id = (act == "Buy & Use") and "buy_and_use" or nil } }) end
  end
  if act == "Select Blind" or act == "Skip Blind" then
    if phase ~= "BlindSelect" then return nil, act .. " requires BlindSelect" end
    local fn, err = need_fn(F, act == "Select Blind" and "select_blind" or "skip_blind")
    if not fn then return nil, err end
    local deck = blind_on_deck(G)
    if not deck then return nil, "no blind on deck" end
    if act == "Skip Blind" and string.lower(deck) == "boss" then return nil, "cannot skip boss blind" end
    local pane, rr, btn = G.blind_select_opts and G.blind_select_opts[string.lower(deck)], G.GAME.round_resets, nil
    if act == "Select Blind" then
      btn = pane and pane.get_UIE_by_ID and pane:get_UIE_by_ID("select_blind_button") or nil
      local ref = not btn and rr and rr.blind_choices and G.P_BLINDS and G.P_BLINDS[rr.blind_choices[deck]]
      btn = btn or (ref and { config = { ref_table = ref } } or nil)
    else
      if pane and pane.get_UIE_by_ID then
        local te = pane:get_UIE_by_ID("tag_" .. deck)
        btn = (te and te.children and te.children[2]) or pane:get_UIE_by_ID("tag_container")
      end
      local ref = not btn and rr and rr.blind_tags and rr.blind_tags[deck]
      btn = btn or (ref and { config = { ref_table = ref } } or nil)
    end
    if not btn then return nil, act .. " button not found" end
    return function() fn(btn) end
  end

  return nil, "unsupported action: " .. tostring(act)
end

function E.can_exec(G, choice, expected_phase)
  local run, err = plan_exec(G, choice, expected_phase)
  return run ~= nil, err
end

function E.execute(G, choice, expected_phase)
  local run, err = plan_exec(G, choice, expected_phase)
  if not run then return false, err end
  local ok, rerr = pcall(run)
  return ok, (not ok and ("exec failed: " .. tostring(rerr)) or nil)
end

E.SUPPORTED_ACTIONS = {
  "Play",
  "Discard",
  "Use Consumable",
  "Sell Joker",
  "Sell Consumable",
  "Move Joker",
  "Reach",
  "Buy",
  "Buy & Use",
  "Buy Voucher",
  "Open Pack",
  "Reroll",
  "Next Round",
  "Select Blind",
  "Skip Blind",
  "Reroll Boss",
  "Pick Pack",
  "Skip Pack",
  "Cash Out",
}

function E.step_key(p, phase)
  local ph = tostring(phase or (type(p) == "table" and p.phase) or "")
  if type(p) ~= "table" then return ph end
  return table.concat({
    ph,
    tostring(p.ante or ""),
    tostring(p.round or ""),
    tostring(p.hands_left or ""),
    tostring(p.discards_left or ""),
    tostring(p.money or ""),
    tostring(p.chips or ""),
    tostring(p.pack_choices_left or ""),
  }, "|")
end

function E.new_watchdog(max_same_attempts, max_consec_moves)
  local limit = (type(max_same_attempts) == "number" and max_same_attempts >= 1) and math.floor(max_same_attempts) or 3
  local move_limit = (type(max_consec_moves) == "number" and max_consec_moves >= 1) and math.floor(max_consec_moves) or 2
  local wd = {
    last_sig = nil,
    same_count = 0,
    limit = limit,
    move_limit = move_limit,
    step_key = nil,
    seen_sigs = {},
    seen_order = {},
    consec_moves = 0,
  }
  local function clear_step_history(self, sk)
    self.step_key = sk
    self.seen_sigs = {}
    self.seen_order = {}
    self.consec_moves = 0
  end
  local function record_seen(self, sig)
    if sig == nil or self.seen_sigs[sig] then return end
    self.seen_sigs[sig] = true
    self.seen_order[#self.seen_order + 1] = sig
    if #self.seen_order > 16 then
      local old = table.remove(self.seen_order, 1)
      if old ~= nil then self.seen_sigs[old] = nil end
    end
  end
  function wd:reset()
    self.last_sig = nil
    self.same_count = 0
    clear_step_history(self, nil)
  end
  function wd:choose_move(G, phase, sig, step_key, choices)
    if step_key ~= nil and step_key ~= self.step_key then
      clear_step_history(self, step_key)
    end
    local primary = type(choices) == "table" and choices[1] or nil
    if not primary then return nil, "no executable move", false end
    local revisited = (sig ~= nil and self.seen_sigs[sig] == true)
    local is_move = (primary.action == "Move Joker")
    local move_loop = is_move and (self.consec_moves >= self.move_limit or revisited)
    local state_cycle = (not is_move) and revisited and (sig ~= self.last_sig)
    if move_loop then
      for i = 1, #choices do
        local alt = choices[i]
        if type(alt) == "table" and alt.action ~= "Move Joker" and E.can_exec(G, alt, phase) then
          return alt, nil, true
        end
      end
      self:reset()
      return nil, "Auto paused: move loop detected", false
    end
    if state_cycle then
      self:reset()
      return nil, "Auto paused: state cycle detected", false
    end
    return primary, nil, false
  end
  function wd:on_attempt(sig, ok, err, action, step_key, broke_cycle)
    if not ok then
      self:reset()
      return true, "Auto paused: " .. tostring(err or "action failed")
    end
    if step_key ~= nil and step_key ~= self.step_key then
      clear_step_history(self, step_key)
    end
    if sig ~= nil and sig == self.last_sig then
      self.same_count = self.same_count + 1
    else
      self.last_sig = sig
      self.same_count = 1
    end
    if self.same_count >= self.limit then
      self:reset()
      return true, "Auto paused: state did not advance after " .. tostring(self.limit) .. " attempts"
    end
    if broke_cycle then
      -- Cycle-breaking alternative was intentionally chosen from a revisited state;
      -- clear cycle history so the move can advance the game cleanly.
      clear_step_history(self, step_key ~= nil and step_key or self.step_key)
      return false, nil
    end
    if sig ~= nil and self.seen_sigs[sig] and self.same_count == 1 then
      self:reset()
      if action == "Move Joker" then
        return true, "Auto paused: move loop detected"
      end
      return true, "Auto paused: state cycle detected"
    end
    record_seen(self, sig)
    if action == "Move Joker" then
      self.consec_moves = self.consec_moves + 1
    else
      self.consec_moves = 0
    end
    return false, nil
  end
  return wd
end

E.is_pack_state = is_pack_state
return E
