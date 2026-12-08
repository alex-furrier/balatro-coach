local P=assert(SMODS.load_file("public.lua"))()
local S=assert(SMODS.load_file("score.lua"))()
local J=assert(SMODS.load_file("json.lua"))()
local V=assert(SMODS.load_file("view.lua"))()
local ok_e, E=pcall(function() return assert(SMODS.load_file("exec.lua"))() end)
local ok_n, N=pcall(function() return assert(SMODS.load_file("native.lua"))() end)
if not ok_n then N=nil end

local default_cfg_ok, default_cfg=pcall(function() return assert(SMODS.load_file("config.lua"))() end)
local defaults=(default_cfg_ok and type(default_cfg)=="table") and default_cfg or {
  theme="balatro_arcade",
  show_why=true,
  auto_show=false,
  opacity=2,
  seen_help=false,
  allow_exec=true,
  autoplay_speed=2,
}

local mod=SMODS.current_mod
if N and mod and mod.path then pcall(N.init, mod.path) end
local cfg=(mod and type(mod.config)=="table") and mod.config or {}
if not V.THEMES[cfg.theme] then cfg.theme=defaults.theme end
if cfg.show_why==nil then cfg.show_why=defaults.show_why end
if cfg.auto_show==nil then cfg.auto_show=defaults.auto_show end
if cfg.seen_help==nil then cfg.seen_help=defaults.seen_help and true or false end
if cfg.allow_exec==nil then cfg.allow_exec=(defaults.allow_exec~=false) end
if type(cfg.opacity)~="number" or cfg.opacity<1 or cfg.opacity>#V.OPACITIES then
  cfg.opacity=defaults.opacity
end
if type(cfg.autoplay_speed)~="number" or cfg.autoplay_speed<1 or cfg.autoplay_speed>#V.AUTOPLAY_SPEEDS then
  cfg.autoplay_speed=defaults.autoplay_speed or 2
end
cfg.autoplay_speed=math.floor(cfg.autoplay_speed)
if mod then mod.config=cfg end

local function save_cfg()
  if mod and SMODS and type(SMODS.save_mod_config)=="function" then
    pcall(SMODS.save_mod_config, mod)
  end
end

local function ensure_funcs()
  if G and G.FUNCS then
    G.FUNCS.bcoach_cycle_opacity=function(args)
      local idx=(args and args.to_key) or 2
      if idx>=1 and idx<=#V.OPACITIES then
        cfg.opacity=idx
        save_cfg()
      end
    end
    G.FUNCS.bcoach_cycle_speed=function(args)
      local idx=(args and args.to_key) or 2
      if idx>=1 and idx<=#V.AUTOPLAY_SPEEDS then
        cfg.autoplay_speed=idx
        save_cfg()
      end
    end
  end
end
ensure_funcs()

if mod then
  mod.config_tab=function()
    ensure_funcs()
    local UIT=G.UIT
    return {
      n=UIT.ROOT,
      config={align="cm",padding=0.08,colour=G.C.BLACK,r=0.1,minw=7.2},
      nodes={
        {
          n=UIT.R,
          config={align="cm",padding=0.06},
          nodes={
            {
              n=UIT.T,
              config={text="Balatro Coach Settings (Click UI | C Toggle | E Move | A Auto | S Speed | Tab | ? / H)",scale=0.34,colour=G.C.UI.TEXT_LIGHT},
            },
          },
        },
        create_option_cycle({
          label="Panel Opacity",
          scale=0.85,
          w=4.4,
          options=V.OPACITY_LABELS,
          current_option=cfg.opacity,
          opt_callback="bcoach_cycle_opacity",
          colour=G.C.ORANGE,
        }),
        create_option_cycle({
          label="Autoplay Speed",
          scale=0.85,
          w=4.4,
          options=V.AUTOPLAY_NAMES,
          current_option=cfg.autoplay_speed,
          opt_callback="bcoach_cycle_speed",
          colour=G.C.GREEN,
        }),
        create_toggle({
          label="Show Grounded Why TL;DR",
          ref_table=cfg,
          ref_value="show_why",
          callback=save_cfg,
        }),
        create_toggle({
          label="Auto-Show Panel on Run Start",
          ref_table=cfg,
          ref_value="auto_show",
          callback=save_cfg,
        }),
        create_toggle({
          label="Controls Help Shown",
          ref_table=cfg,
          ref_value="seen_help",
          callback=save_cfg,
        }),
        create_toggle({
          label="Enable 1-Click Do Move (E)",
          ref_table=cfg,
          ref_value="allow_exec",
          callback=save_cfg,
        }),
      },
    }
  end
end

local visible=cfg.auto_show and true or false
local detail=false
local user_toggled_run=false
local show_help=false
local help_auto_opened=false
local last_payload, last_snapshot, last_response, last_native_raw, panel, pending_since
local last_policy_status, engine_offline = nil, false
local last_issue_log_key = nil
local last_ui, last_phase
local next_update=0
local was_locked=false
local autoplay=false
local auto_ready_at=nil
local auto_last_sig=nil
local auto_watchdog=(ok_e and E and type(E.new_watchdog)=="function") and E.new_watchdog(3, 2) or nil
local PENDING_GRACE=0.45

-- Opt-in live E2E autopilot harness (100% inert unless BALATRO_COACH_E2E_AUTOPILOT=1).
local e2e=nil
if os and type(os.getenv)=="function" and os.getenv("BALATRO_COACH_E2E_AUTOPILOT")=="1" then
  local max_moves=tonumber(os.getenv("BALATRO_COACH_E2E_MAX_MOVES")) or 35
  local seed=os.getenv("BALATRO_COACH_E2E_SEED")
  if type(seed)~="string" or #seed==0 then seed="COACHE2E" end
  local log_path=os.getenv("BALATRO_COACH_E2E_LOG")
  e2e={
    enabled=true,
    started=false,
    entered_run=false,
    exiting=false,
    start_at=nil,
    last_progress_at=nil,
    moves=0,
    max_moves=math.max(1, math.floor(max_moves)),
    seed=seed,
    log_path=(type(log_path)=="string" and #log_path>0) and log_path or nil,
    last_phase=nil,
  }
  cfg.autoplay_speed=1
  cfg.allow_exec=true
  cfg.seen_help=true
  show_help=false
end

local function e2e_log(tbl)
  if not e2e then return end
  tbl.t=(love and love.timer and love.timer.getTime) and math.floor(love.timer.getTime()*1000)/1000 or 0
  local ok_j, line=pcall(J.encode, tbl)
  if not ok_j or type(line)~="string" then return end
  if e2e.log_path then
    local f=io.open(e2e.log_path, "a")
    if f then
      f:write(line.."\n")
      f:flush()
      f:close()
    end
  end
  sendInfoMessage("E2E :: "..line, "COACH")
end

local function e2e_finish(code, reason)
  if not e2e or e2e.exiting then return end
  e2e.exiting=true
  local rr=G and G.GAME and G.GAME.round_resets
  e2e_log({
    event="exit",
    code=code,
    reason=tostring(reason or ""),
    seed=e2e.seed,
    moves=e2e.moves,
    ante=rr and rr.ante or nil,
    round=G and G.GAME and G.GAME.round or nil,
    money=G and G.GAME and G.GAME.dollars or nil,
    won=G and G.GAME and G.GAME.won and true or false,
  })
  if love and love.event and type(love.event.quit)=="function" then
    love.event.quit(code)
  end
end

if e2e then
  local orig_err=love.errorhandler or love.errhand
  love.errorhandler=function(msg)
    e2e_log({event="lua_error", error=tostring(msg)})
    e2e_finish(1, "lua_error")
    if orig_err then return orig_err(msg) end
  end
end

local function make_draw_cfg()
  return {
    theme=cfg.theme,
    show_why=cfg.show_why,
    auto_show=cfg.auto_show,
    opacity=cfg.opacity,
    seen_help=cfg.seen_help,
    allow_exec=cfg.allow_exec,
    autoplay_speed=cfg.autoplay_speed,
    autoplay_active=autoplay,
  }
end

local function reset_state()
  last_payload=nil; last_snapshot=nil; last_response=nil; panel=nil; pending_since=nil
  last_policy_status=nil; engine_offline=false
end

local function pause_autoplay(reason)
  if auto_watchdog then auto_watchdog:reset() end
  if autoplay then
    autoplay=false
    auto_ready_at=nil
    auto_last_sig=nil
    if reason then sendInfoMessage(reason, "COACH") end
    if e2e and e2e.started and not e2e.exiting and reason then
      e2e_log({event="watchdog_pause", reason=tostring(reason)})
      e2e_finish(1, reason)
    end
  else
    auto_ready_at=nil
    auto_last_sig=nil
  end
end

local function supported_phase()
  local in_playing = G and G.STATES and G.STATE==G.STATES.SELECTING_HAND
  local in_shop = G and G.STATES and G.STATE==G.STATES.SHOP
  local in_blind_select = G and G.STATES and G.STATE==G.STATES.BLIND_SELECT
  local in_pack = P.is_pack_state(G)
  local in_round_eval = G and G.STATES and G.STATES.ROUND_EVAL~=nil and G.STATE==G.STATES.ROUND_EVAL
  if in_shop then return "Shop" end
  if in_blind_select then return "BlindSelect" end
  if in_pack then return "Pack" end
  if in_round_eval then return "RoundEval" end
  if in_playing then return "Playing" end
  return nil
end

local function do_exec(current_phase, override_choice, log_auto, broke_cycle)
  if not (ok_e and E and type(E.execute)=="function" and cfg.allow_exec~=false) then
    return false, "exec disabled"
  end
  local choice
  if override_choice then
    if current_phase~="RoundEval" then
      if not last_payload then return false, "no executable move" end
      local cur=P.snapshot(G)
      if not cur or J.encode(cur)~=last_payload then return false, "stale state" end
    end
    choice=override_choice
  elseif current_phase=="RoundEval" then
    choice={action="Cash Out",label="Cash Out"}
  else
    if not (panel and panel.exec_choice and last_payload) then return false, "no executable move" end
    local cur=P.snapshot(G)
    if not cur or J.encode(cur)~=last_payload then return false, "stale state" end
    choice=panel.exec_choice
  end
  local label=tostring(choice.label or choice.action or "")
  local call_ok, ok, err=pcall(E.execute, G, choice, current_phase)
  if not call_ok then
    sendInfoMessage("Coach Do Move skipped: "..tostring(ok), "COACH")
    return false, tostring(ok)
  end
  if ok then
    if log_auto then
      local suffix=broke_cycle and " [cycle-break]" or ""
      sendInfoMessage("Auto move: "..tostring(current_phase).." -> "..tostring(choice.action).." ("..label..")"..suffix, "COACH")
      if e2e and e2e.started and not e2e.exiting then
        e2e.moves=e2e.moves+1
        e2e.last_progress_at=(love and love.timer and love.timer.getTime) and love.timer.getTime() or e2e.last_progress_at
        local rr=G and G.GAME and G.GAME.round_resets
        e2e_log({
          event="move",
          idx=e2e.moves,
          phase=current_phase,
          action=choice.action,
          label=label,
          broke_cycle=broke_cycle and true or false,
          ante=rr and rr.ante or nil,
          round=G and G.GAME and G.GAME.round or nil,
          money=G and G.GAME and G.GAME.dollars or nil,
        })
        if e2e.moves>=e2e.max_moves then
          e2e_finish(0, "max_moves_reached")
        end
      end
    end
    reset_state()
    return true, nil
  else
    sendInfoMessage("Coach Do Move skipped: "..tostring(err), "COACH")
    return false, tostring(err)
  end
end

local function status()
  local p=P.snapshot(G)
  if not p then reset_state(); return end
  local json=J.encode(p)
  local use_native=N and N.is_available()
  local raw
  if use_native then
    local polled=N.poll()
    if polled then last_native_raw=polled end
    raw=last_native_raw
  else
    raw=love.filesystem.read("BalatroCoach/policy_hint.json")
  end
  local now=love.timer.getTime()
  if json==last_payload and raw==last_response then
    if not (pending_since and (now-pending_since)>=PENDING_GRACE) then return end
  end
  local policy, native_err_reason
  if raw and #raw<262144 then
    local ok,r=pcall(J.decode,raw)
    if ok and type(r)=="table" then
      if r.request==json then
        policy=r
      elseif r.status=="error" then
        native_err_reason=tostring(r.reason or "unknown native error")
      end
    end
  end
  if json~=last_payload then
    if use_native then
      N.submit(json)
    else
      love.filesystem.createDirectory("BalatroCoach")
      love.filesystem.write("BalatroCoach/public_hand.json",json)
    end
    pending_since=policy and nil or now
  elseif policy then
    pending_since=nil
  end
  local function log_policy_issue(kind, reason)
    local sk=(ok_e and E and type(E.step_key)=="function") and E.step_key(p, p.phase) or tostring(p.phase)
    local msg=tostring(reason or "unknown")
    local key=sk.."|"..kind.."|"..msg
    if key~=last_issue_log_key then
      last_issue_log_key=key
      sendInfoMessage("Policy "..kind.." ("..tostring(p.phase).."): "..msg, "COACH")
      if e2e and e2e.started and not e2e.exiting then
        e2e_log({
          event="policy_issue",
          kind=kind,
          phase=p.phase,
          blind=p.blind,
          reason=msg,
        })
      end
    end
  end
  if policy then
    last_policy_status=policy.status
    engine_offline=(policy.status=="error")
    if policy.status=="unsupported" or policy.status=="error" then
      log_policy_issue(policy.status=="unsupported" and "abstain" or "error", policy.reason)
    else
      last_issue_log_key=nil
    end
    local best=(p.phase=="Playing") and S.best(p) or nil
    local show_detail=detail or (visible and policy.status=="unsupported")
    panel=V.model(p,best,show_detail,policy)
  elseif native_err_reason then
    pending_since=nil
    last_policy_status="error"
    engine_offline=true
    log_policy_issue("error", native_err_reason)
    local best=(p.phase=="Playing") and S.best(p) or nil
    panel=V.model(p,best,detail,nil)
  elseif pending_since and (now-pending_since)<PENDING_GRACE then
    -- Suppress stale hints and fallback flicker while awaiting matching policy_hint.json.
    last_policy_status=nil
    engine_offline=false
    panel=nil
  else
    pending_since=nil
    last_policy_status=nil
    engine_offline=not use_native
    local best=(p.phase=="Playing") and S.best(p) or nil
    panel=V.model(p,best,detail,nil)
  end
  last_payload=json; last_snapshot=p; last_response=raw
end

local last_key_t={f7=0,f8=0,f9=0,c=0,e=0,a=0,s=0,tab=0,h=0,help_q=0}
local function debounced(k)
  local now=(love and love.timer and love.timer.getTime) and love.timer.getTime() or 0
  if now>0 and (now-(last_key_t[k] or 0))<0.35 then return true end
  last_key_t[k]=now
  return false
end

local function dismiss_help()
  if show_help then
    show_help=false
    cfg.seen_help=true
    save_cfg()
  end
end

local function action_help()
  if show_help then
    dismiss_help()
  else
    show_help=true
  end
end

local function action_toggle()
  dismiss_help()
  visible=not visible
  user_toggled_run=true
  last_response=nil
  next_update=0
end

local function action_detail()
  dismiss_help()
  visible=true
  user_toggled_run=true
  detail=not detail
  last_response=nil
  next_update=0
end

local function action_autoplay()
  if autoplay then
    pause_autoplay("Coach Autoplay PAUSED")
  else
    dismiss_help()
    visible=true
    user_toggled_run=true
    autoplay=true
    if auto_watchdog then auto_watchdog:reset() end
    local now=(love and love.timer and love.timer.getTime) and love.timer.getTime() or 0
    auto_last_sig=nil
    auto_ready_at=now+(V.AUTOPLAY_SPEEDS[cfg.autoplay_speed] or 1.2)
    sendInfoMessage("Coach Autoplay ON ("..(V.AUTOPLAY_NAMES[cfg.autoplay_speed] or "Normal (1.2s)")..")","COACH")
  end
end

local function action_speed()
  cfg.autoplay_speed=(cfg.autoplay_speed % #V.AUTOPLAY_SPEEDS)+1
  save_cfg()
  auto_ready_at=nil
  auto_last_sig=nil
  if auto_watchdog then auto_watchdog:reset() end
  sendInfoMessage("Coach Autoplay speed: "..(V.AUTOPLAY_NAMES[cfg.autoplay_speed] or "1.2s"),"COACH")
end

local function can_use_easy_key()
  if not supported_phase() then return false end
  if G and G.CONTROLLER and G.CONTROLLER.text_input_hook then return false end
  return true
end

SMODS.Keybind{key_pressed="f7",action=function()
  if debounced("f7") then return end
  action_help()
end}
SMODS.Keybind{key_pressed="f8",action=function()
  if debounced("f8") then return end
  action_toggle()
end}
SMODS.Keybind{key_pressed="f9",action=function()
  if debounced("f9") then return end
  action_detail()
end}

SMODS.Keybind{key_pressed="c",action=function()
  if not can_use_easy_key() or debounced("c") then return end
  action_toggle()
end}
SMODS.Keybind{key_pressed="e",action=function()
  if not can_use_easy_key() or debounced("e") then return end
  do_exec(last_phase or supported_phase())
end}
SMODS.Keybind{key_pressed="tab",action=function()
  if not can_use_easy_key() or debounced("tab") then return end
  action_detail()
end}
SMODS.Keybind{key_pressed="h",action=function()
  if not can_use_easy_key() or debounced("h") then return end
  action_help()
end}
SMODS.Keybind{key_pressed="?",action=function()
  if not can_use_easy_key() or debounced("help_q") then return end
  action_help()
end}
SMODS.Keybind{key_pressed="/",action=function()
  local kb=love and love.keyboard
  if not (kb and kb.isDown and (kb.isDown("lshift") or kb.isDown("rshift"))) then return end
  if not can_use_easy_key() or debounced("help_q") then return end
  action_help()
end}
SMODS.Keybind{key_pressed="a",action=function()
  if not can_use_easy_key() or debounced("a") then return end
  action_autoplay()
end}
SMODS.Keybind{key_pressed="s",action=function()
  if not can_use_easy_key() or debounced("s") then return end
  action_speed()
end}
SMODS.Keybind{key_pressed="space",action=function()
  if not autoplay then return end
  if G and G.CONTROLLER and G.CONTROLLER.text_input_hook then return end
  pause_autoplay("Coach Autoplay paused")
end}
SMODS.Keybind{key_pressed="escape",action=function()
  if not autoplay then return end
  if G and G.CONTROLLER and G.CONTROLLER.text_input_hook then return end
  pause_autoplay("Coach Autoplay paused")
end}

local orig_mousepressed=love.mousepressed
love.mousepressed=function(x, y, button, ...)
  local phase=supported_phase()
  if phase and button==1 and last_ui then
    local hit=V.hit_test and V.hit_test(last_ui.hitboxes, x, y)
    if hit=="toggle" then
      action_toggle()
    elseif hit=="detail" then
      action_detail()
    elseif hit=="help" then
      action_help()
    elseif hit=="exec" then
      do_exec(last_phase or phase)
    elseif hit=="auto" then
      action_autoplay()
    elseif hit=="speed" then
      action_speed()
    end
    if hit or (V.contains_rect and last_ui.panel_rect and V.contains_rect(last_ui.panel_rect, x, y)) then
      return
    end
  end
  if orig_mousepressed then return orig_mousepressed(x, y, button, ...) end
end

local function draw_ui(model, hover_id)
  local gr=love.graphics
  gr.push("all")
  local ok, ui=pcall(function()
    gr.origin()
    gr.setCanvas()
    return V.draw(gr, model, make_draw_cfg(), hover_id)
  end)
  gr.pop()
  last_ui=ok and ui or nil
end

local draw=love.draw
love.draw=function(...)
  draw(...)
  -- Reset auto-show gate and autoplay when returning outside a run (e.g. main menu / game over).
  local in_run = G and G.STAGES and G.STAGE==G.STAGES.RUN
  local leaving_run = G and G.STATES and (G.STATE==G.STATES.GAME_OVER or G.STATE==G.STATES.MENU)
  if e2e and not e2e.exiting then
    local now_e2e=(love and love.timer and love.timer.getTime) and love.timer.getTime() or 0
    if not e2e.started then
      if G and G.SETTINGS then
        G.SETTINGS.tutorial_complete=true
        G.SETTINGS.GAMESPEED=4
        if G.SETTINGS.SOUND then G.SETTINGS.SOUND.volume=0 end
      end
      if G and G.STAGES and G.STAGE==G.STAGES.MAIN_MENU and G.FUNCS and type(G.FUNCS.start_run)=="function" then
        if not e2e.start_at then e2e.start_at=now_e2e+0.75 end
        if now_e2e>=e2e.start_at then
          e2e.started=true
          e2e.last_progress_at=now_e2e
          cfg.autoplay_speed=1
          cfg.allow_exec=true
          cfg.seen_help=true
          show_help=false
          visible=true
          autoplay=true
          if auto_watchdog then auto_watchdog:reset() end
          e2e_log({event="start_run", seed=e2e.seed, max_moves=e2e.max_moves})
          local ok_sr, err_sr=pcall(G.FUNCS.start_run, nil, {stake=1, seed=e2e.seed})
          if not ok_sr then
            e2e_log({event="start_run_error", error=tostring(err_sr)})
            e2e_finish(1, "start_run_failed")
          end
        end
      end
    else
      if G and G.SETTINGS and G.SETTINGS.GAMESPEED~=4 then
        G.SETTINGS.GAMESPEED=4
      end
      if G and G.STATES and G.STATE==G.STATES.GAME_OVER then
        e2e_finish(0, "game_over")
      elseif G and G.GAME and G.GAME.won then
        e2e_finish(0, "run_won")
      elseif in_run and not leaving_run and not e2e.entered_run then
        e2e.entered_run=true
        autoplay=true
        visible=true
        e2e.last_progress_at=now_e2e
      elseif e2e.last_progress_at and (now_e2e - e2e.last_progress_at) > 25.0 then
        e2e_finish(1, "e2e_stalled")
      end
    end
  end
  if not in_run or leaving_run then
    pause_autoplay(nil)
  end
  if not in_run then
    help_auto_opened=false
    show_help=false
    if user_toggled_run or (not cfg.auto_show and visible) then
      user_toggled_run=false
      visible=cfg.auto_show and true or false
    end
  elseif cfg.auto_show and not user_toggled_run and not visible then
    visible=true
  end
  -- Never show stale advice after leaving supported screens (Playing, Shop, BlindSelect, Pack, RoundEval).
  local phase=supported_phase()
  if not phase then
    last_ui=nil; last_phase=nil; auto_ready_at=nil; auto_last_sig=nil; last_issue_log_key=nil
    if auto_watchdog then auto_watchdog:reset() end
    reset_state(); return
  end
  last_phase=phase
  if e2e and e2e.started and not e2e.exiting and phase~=e2e.last_phase then
    e2e.last_phase=phase
    e2e.last_progress_at=(love and love.timer and love.timer.getTime) and love.timer.getTime() or e2e.last_progress_at
    local rr=G and G.GAME and G.GAME.round_resets
    e2e_log({
      event="phase",
      phase=phase,
      ante=rr and rr.ante or nil,
      round=G and G.GAME and G.GAME.round or nil,
      money=G and G.GAME and G.GAME.dollars or nil,
    })
  end
  local hover_id=nil
  if last_ui and last_ui.hitboxes and V.hit_test and love and love.mouse and love.mouse.getPosition then
    local mx, my=love.mouse.getPosition()
    hover_id=V.hit_test(last_ui.hitboxes, mx, my)
  end
  if not cfg.seen_help and not help_auto_opened then
    show_help=true
    help_auto_opened=true
  end
  if show_help then
    draw_ui(V.help(cfg), hover_id)
    return
  end
  local now=love.timer.getTime()
  if phase=="RoundEval" then
    local co=V.cash_out(make_draw_cfg())
    if not visible then
      draw_ui(V.cue(phase,{panel=co,now=now,autoplay_active=autoplay,autoplay_speed=cfg.autoplay_speed}), hover_id)
    else
      draw_ui(co, hover_id)
    end
    local can_co = ok_e and E and type(E.can_exec)=="function" and E.can_exec(G, {action="Cash Out"}, "RoundEval")
    if autoplay and cfg.allow_exec~=false and can_co then
      local sig="RoundEval"
      if sig~=auto_last_sig or not auto_ready_at then
        auto_last_sig=sig
        auto_ready_at=now+(V.AUTOPLAY_SPEEDS[cfg.autoplay_speed] or 1.2)
      elseif now>=auto_ready_at then
        local exec_ok, exec_err=do_exec("RoundEval", nil, true, false)
        auto_ready_at=nil; auto_last_sig=nil
        if exec_err~="stale state" then
          if auto_watchdog then
            local should_pause, pause_reason=auto_watchdog:on_attempt(sig, exec_ok, exec_err, "Cash Out", "RoundEval")
            if should_pause then pause_autoplay(pause_reason) end
          elseif not exec_ok then
            pause_autoplay("Auto paused: "..tostring(exec_err or "action failed"))
          end
        end
      end
    else
      auto_ready_at=nil; auto_last_sig=nil
    end
    return
  end
  local locked=G and G.CONTROLLER and G.CONTROLLER.locked and true or false
  if was_locked and not locked then
    next_update=0
    if last_policy_status=="unsupported" then
      last_policy_status=nil
      last_payload=nil
      last_response=nil
    end
  end
  was_locked=locked
  if not locked and (last_payload==nil or (pending_since and N and N.is_available()) or now>=next_update) then
    local ok=pcall(status); if not ok then reset_state() end
    next_update=now+(pending_since and 0.04 or (visible and 0.125 or 0.25))
  end
  local cue_opts={
    panel=panel,
    pending=(pending_since~=nil),
    offline=engine_offline,
    abstained=(last_policy_status=="unsupported"),
    now=now,
    autoplay_active=autoplay,
    autoplay_speed=cfg.autoplay_speed,
  }
  if not visible or not panel then
    draw_ui(V.cue(phase, cue_opts), hover_id)
  else
    draw_ui(panel, hover_id)
  end
  if autoplay and cfg.allow_exec~=false and not (G and G.CONTROLLER and G.CONTROLLER.locked) then
    if last_policy_status=="unsupported" or engine_offline
        or (panel and (panel.mode=="unsupported" or panel.mode=="fallback" or panel.mode=="unavailable" or panel.mode=="hint")) then
      pause_autoplay("Coach Autoplay paused (abstained/unsupported)")
    elseif panel and (panel.mode=="policy" or panel.mode=="shop_policy" or panel.mode=="blind_select_policy" or panel.mode=="pack_policy")
        and panel.exec_choice and not pending_since and last_payload then
      local sig=last_payload
      if sig~=auto_last_sig or not auto_ready_at then
        auto_last_sig=sig
        auto_ready_at=now+(V.AUTOPLAY_SPEEDS[cfg.autoplay_speed] or 1.2)
      elseif now>=auto_ready_at then
        local step_key=(ok_e and E and type(E.step_key)=="function") and E.step_key(last_snapshot, phase) or phase
        local choices=(type(panel.exec_choices)=="table" and #panel.exec_choices>0) and panel.exec_choices or {panel.exec_choice}
        local chosen, block_err, broke_cycle=panel.exec_choice, nil, false
        if auto_watchdog and type(auto_watchdog.choose_move)=="function" then
          chosen, block_err, broke_cycle=auto_watchdog:choose_move(G, phase, sig, step_key, choices)
        end
        auto_ready_at=nil; auto_last_sig=nil
        if not chosen then
          pause_autoplay(block_err or "Auto paused: move loop detected")
        else
          local exec_ok, exec_err=do_exec(phase, chosen, true, broke_cycle)
          if exec_err~="stale state" then
            if auto_watchdog then
              local should_pause, pause_reason=auto_watchdog:on_attempt(sig, exec_ok, exec_err, chosen.action, step_key, broke_cycle)
              if should_pause then pause_autoplay(pause_reason) end
            elseif not exec_ok then
              pause_autoplay("Auto paused: "..tostring(exec_err or "action failed"))
            end
          end
        end
      end
    end
  end
end
local orig_quit=love.quit
love.quit=function(...)
  if N and N.shutdown then pcall(N.shutdown) end
  if orig_quit then return orig_quit(...) end
end
sendInfoMessage("Balatro Coach loaded; Click UI or C toggle, E Do Move, A Auto, S Speed, Tab details, ? / H help (F7-F9)","COACH")
