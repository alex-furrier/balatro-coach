-- Pure presentation model: no game API, no actions and no prediction math.
local M={}

M.THEME_ORDER={"balatro_arcade","obsidian_gold","compact_ribbon"}
M.THEME_LABELS={"Balatro Arcade","Obsidian Gold","Compact Ribbon"}
M.OPACITIES={0.82,0.94,1.0}
M.OPACITY_LABELS={"82%","94%","100%"}
M.AUTOPLAY_SPEEDS={0.4,1.2,2.5,4.5}
M.AUTOPLAY_LABELS={"0.4s","1.2s","2.5s","4.5s"}
M.AUTOPLAY_NAMES={"Fast (0.4s)","Normal (1.2s)","Watch (2.5s)","Think (4.5s)"}

M.THEMES={
  balatro_arcade={
    name="Balatro Arcade",
    short="Arcade",
    compact=false,
    radius=8,
    shadow_dy=5,
    shadow="#0a1317",
    outer_border="#7a9aa0",
    bevel_top="#3c5a62",
    body="#1d2f36",
    header_bg="#142228",
    divider="#3c5a62",
    why_bg="#142329",
    why_accent="#f3b958",
    why_text="#f2e6c2",
    white="#faf6e6",
    muted="#b7cfc5",
    play="#009dff",
    discard="#fe5f55",
    buy="#2e9968",
    sell="#c4453d",
    skip="#d4842a",
    clear="#7ee081",
    meter_bg="#0f1b20",
    meter_hi="#f3b958",
    meter_mid="#009dff",
    meter_lo="#7a9aa0",
    card_shadow="#0e191e",
    card_lip="#bfb296",
    card_face="#f7f1df",
    card_red="#d9383a",
    card_blk="#24333d",
    cue_border="#7a9aa0",
    cue_body="#18282e",
    cue_text="#d6e8df",
  },
  obsidian_gold={
    name="Obsidian Gold",
    short="Obsidian",
    compact=false,
    radius=8,
    shadow_dy=5,
    shadow="#06060a",
    outer_border="#d8ad4e",
    bevel_top="#6b5321",
    body="#15151d",
    header_bg="#0e0e14",
    divider="#594620",
    why_bg="#1d1b26",
    why_accent="#e6ba52",
    why_text="#f4df9e",
    white="#fcf8ed",
    muted="#c7beaa",
    play="#2c7dd4",
    discard="#cc4444",
    buy="#2c9466",
    sell="#b53b3b",
    skip="#cf822b",
    clear="#7fe395",
    meter_bg="#0b0b10",
    meter_hi="#e6ba52",
    meter_mid="#c49337",
    meter_lo="#73664c",
    card_shadow="#07070c",
    card_lip="#a69060",
    card_face="#f6efe0",
    card_red="#cc3339",
    card_blk="#1f232e",
    cue_border="#d8ad4e",
    cue_body="#14141c",
    cue_text="#f4df9e",
  },
  compact_ribbon={
    name="Compact Ribbon",
    short="Ribbon",
    compact=true,
    radius=6,
    shadow_dy=3,
    shadow="#070d10",
    outer_border="#4f757d",
    bevel_top="#2b454d",
    body="#121e24",
    header_bg="#0d161b",
    divider="#304b52",
    why_bg="#0e181d",
    why_accent="#4fd19b",
    why_text="#d9f0e6",
    white="#f5f8f6",
    muted="#9db8b3",
    play="#1f8fd6",
    discard="#e05252",
    buy="#2d996d",
    sell="#ba4343",
    skip="#cc822e",
    clear="#5fe0a3",
    meter_bg="#0a1216",
    meter_hi="#4fd19b",
    meter_mid="#1f8fd6",
    meter_lo="#5e7d82",
    card_shadow="#0a1317",
    card_lip="#aeb5b0",
    card_face="#f2f4ef",
    card_red="#d63c42",
    card_blk="#1f2e36",
    cue_border="#4f757d",
    cue_body="#101a1f",
    cue_text="#cde3dc",
  },
}

function M.normalize_cfg(cfg)
  local c=type(cfg)=="table" and cfg or {}
  local theme=M.THEMES[c.theme] and c.theme or "balatro_arcade"
  local show_why=c.show_why==nil and true or (c.show_why and true or false)
  local auto_show=c.auto_show and true or false
  local opacity_idx=tonumber(c.opacity) or 2
  if opacity_idx<1 or opacity_idx>#M.OPACITIES then opacity_idx=2 end
  opacity_idx=math.floor(opacity_idx)
  local allow_exec=c.allow_exec==nil and true or (c.allow_exec and true or false)
  local speed_idx=tonumber(c.autoplay_speed) or 2
  if speed_idx<1 or speed_idx>#M.AUTOPLAY_SPEEDS then speed_idx=2 end
  speed_idx=math.floor(speed_idx)
  local autoplay_active=c.autoplay_active and true or false
  return {
    theme=theme,
    show_why=show_why,
    auto_show=auto_show,
    allow_exec=allow_exec,
    autoplay_speed=speed_idx,
    autoplay_active=autoplay_active,
    opacity=opacity_idx,
    alpha=M.OPACITIES[opacity_idx] or 0.94,
  }
end

function M.contains_rect(rect,mx,my)
  if type(rect)~="table" or type(mx)~="number" or type(my)~="number" then return false end
  return mx>=rect.x and mx<=rect.x+rect.w and my>=rect.y and my<=rect.y+rect.h
end

function M.hit_test(hitboxes,mx,my)
  if type(hitboxes)~="table" or type(mx)~="number" or type(my)~="number" then return nil end
  for i=#hitboxes,1,-1 do
    local hb=hitboxes[i]
    if M.contains_rect(hb,mx,my) then return hb.id,hb end
  end
  return nil
end

function M.next_theme(current)
  for i,k in ipairs(M.THEME_ORDER) do
    if k==current then
      return M.THEME_ORDER[(i % #M.THEME_ORDER)+1]
    end
  end
  return M.THEME_ORDER[1]
end

local names={Ace="A",King="K",Queen="Q",Jack="J",["10"]="10"}
local letters={Spades="S",Hearts="H",Clubs="C",Diamonds="D"}
local function fmt(n)
  if n>=1e7 then return string.format("%.2g",n) end
  local s=string.format("%.0f",n)
  return s:reverse():gsub("(%d%d%d)","%1,"):reverse():gsub("^,","")
end
local function tokens_for(p,slots,allow_hidden)
  local hand=p and (p.cards or p.hand)
  if type(hand)~="table" or type(slots)~="table" then return nil end
  local tokens={}
  for _,i in ipairs(slots) do
    local c=hand[i]; if not c then return nil end
    if not c.visible then
      if not allow_hidden then return nil end
      tokens[#tokens+1]={rank="?",suit="?",red=false}
    else
      tokens[#tokens+1]={rank=names[c.rank] or c.rank,suit=letters[c.suit] or "?",
        red=c.suit=="Hearts" or c.suit=="Diamonds"}
    end
  end
  return tokens
end
local function short_text(r,limit)
  if type(r)~="string" or #r==0 then return nil end
  r=r:gsub("%s+"," "):gsub("^%s+",""):gsub("%s+$","")
  if #r==0 then return nil end
  local lim=limit or 48
  if #r>lim then return r:sub(1,lim-3).."..." end
  return r
end

function M.glance_action(panel)
  if type(panel)~="table" then return nil end
  if panel.mode=="cash_out" then return "Cash Out" end
  if panel.mode=="hint" then
    return (type(panel.hand)=="string" and #panel.hand>0) and ("Play: "..panel.hand) or nil
  end
  local a=(type(panel.alternatives)=="table") and panel.alternatives[1] or nil
  if not a then return nil end
  local act=a.action or ""
  local lbl=type(a.label)=="string" and a.label or ""
  if panel.mode=="policy" then
    if act=="Play" then
      return "Play: "..(#lbl>0 and lbl or "Hand")
    elseif act=="Discard" then
      local n=type(a.cards)=="table" and #a.cards or 0
      return n>0 and ("Discard "..tostring(n)) or "Discard"
    elseif act=="Use Consumable" then
      local name=lbl:gsub("^Use%s+","")
      return #name>0 and ("Use: "..name) or "Use"
    elseif act=="Sell Joker" or act=="Sell Consumable" then
      local name=lbl:gsub("^Sell%s+","")
      return #name>0 and ("Sell: "..name) or "Sell"
    elseif act=="Move Joker" then
      return #lbl>0 and lbl or "Move Joker"
    end
    return #lbl>0 and lbl or nil
  end
  if panel.mode=="shop_policy" or panel.mode=="blind_select_policy" or panel.mode=="pack_policy" then
    if act=="Buy" or act=="Buy Voucher" or act=="Buy & Use" then
      local name=lbl:gsub("^Buy%s+Voucher:%s*",""):gsub("^Buy%s*&%s*Use%s+",""):gsub("^Buy%s+","")
      return #name>0 and ("Buy: "..name) or "Buy"
    elseif act=="Open Pack" then
      local name=lbl:gsub("^Open%s+",""):gsub("%s+Pack$","")
      return #name>0 and ("Open: "..name) or "Open Pack"
    elseif act=="Sell Joker" or act=="Sell Consumable" then
      local name=lbl:gsub("^Sell%s+","")
      return #name>0 and ("Sell: "..name) or "Sell"
    elseif act=="Reroll" then
      return "Reroll"
    elseif act=="Next Round" then
      return "Next Round"
    elseif act=="Select Blind" then
      return "Play Blind"
    elseif act=="Skip Blind" then
      local tag=lbl:gsub("^Skip%s+for%s+",""):gsub("^Skip%s+Blind%s*",""):gsub("%s+Tag$","")
      return #tag>0 and ("Skip: "..tag) or "Skip Blind"
    elseif act=="Pick Pack" then
      local name=lbl:gsub("^Pick%s+",""):gsub("%s*%->.*$","")
      return #name>0 and ("Take: "..name) or "Take Card"
    elseif act=="Skip Pack" then
      return "Skip Pack"
    end
    return #lbl>0 and lbl or nil
  end
  return nil
end

function M.cue(phase,opts)
  local o=type(opts)=="table" and opts or {}
  local status=o.status
  local action=o.action
  if not action and type(o.panel)=="table" then
    action=M.glance_action(o.panel)
  end
  if not status then
    if o.autoplay_active then
      status="auto"
    elseif o.pending then
      status="thinking"
    elseif o.offline then
      status="offline"
    elseif o.abstained then
      status="abstained"
    elseif action and #action>0 then
      status="ready"
    elseif type(o.panel)=="table" and o.panel.mode=="unavailable" then
      status="abstained"
    else
      status="waiting"
    end
  end
  return {
    mode="cue",
    phase=phase or "Playing",
    status=status,
    action=action,
    now=tonumber(o.now) or 0,
    autoplay_active=o.autoplay_active and true or false,
    autoplay_speed=o.autoplay_speed,
  }
end
function M.cash_out(cfg)
  local nc=M.normalize_cfg(cfg)
  return {
    mode="cash_out",
    phase="RoundEval",
    autoplay_active=nc.autoplay_active,
    autoplay_speed=nc.autoplay_speed,
    exec_choice={action="Cash Out",label="Cash Out"},
  }
end
function M.help(cfg)
  local nc=M.normalize_cfg(cfg)
  local th=M.THEMES[nc.theme]
  return {
    mode="help",
    theme_name=th.name,
    keys={
      {"Click","Click buttons directly on the panel"},
      {"C","Toggle Coach on / off"},
      {"E","Do Move (execute top pick)"},
      {"A","Autoplay on / pause"},
      {"S","Cycle autoplay speed: 0.4s / 1.2s / 2.5s / 4.5s"},
      {"Tab","Expand / collapse details"},
      {"H / ?","Open / close this help card"},
    },
    legend={
      "Pick % = how strongly coach recommends it (not win odds)",
      "Why = quick score, draw, or money note",
      "Space / Esc pauses autoplay | F7-F9 | Mods -> BalatroCoach",
    },
    footer="Click Close or press ? / H / C / Esc to dismiss",
  }
end
local function pct(x)
  if x>0 and x<.001 then return "<0.1%" end
  if x>.999 and x<1 then return ">99.9%" end
  return string.format("%.1f%%",100*x)
end
local function shop_badge_kind(action)
  if action=="Buy" or action=="Buy Voucher" or action=="Buy & Use" or action=="Open Pack"
      or action=="Select Blind" or action=="Pick Pack" then
    return "buy"
  elseif action=="Sell Joker" or action=="Sell Consumable" then
    return "sell"
  elseif action=="Next Round" or action=="Skip Blind" or action=="Skip Pack" then
    return "skip"
  end
  return "play"
end
local function shop_badge_color(action,th)
  local kind=shop_badge_kind(action)
  if th then return th[kind] or th.play end
  if kind=="buy" then return "#2e8b57"
  elseif kind=="sell" then return "#a94d43"
  elseif kind=="skip" then return "#c87d28"
  end
  return "#2980b9"
end
local function shop_badge_text(choice)
  if type(choice.cost)=="number" then
    return choice.cost<=0 and "FREE" or ("$"..fmt(choice.cost))
  end
  if type(choice.sell_value)=="number" then
    return "+$"..fmt(choice.sell_value)
  end
  if choice.action=="Next Round" then return "GO" end
  if choice.action=="Select Blind" then return "PLAY" end
  if choice.action=="Skip Blind" or choice.action=="Skip Pack" then return "SKIP" end
  if choice.action=="Pick Pack" then return "PICK" end
  if choice.action=="Move Joker" then return "MOVE" end
  return choice.action or ""
end

function M.model(p,best,detail,policy)
  if not p then return nil end
  if policy and policy.status=="ok"
      and (policy.scope=="shop" or policy.scope=="blind-select" or policy.scope=="pack")
      and #policy.choices>=1 then
    local top_prob=policy.choices[1].policy_probability or 0
    local alternatives={}
    local filtered_tail=false
    for idx,choice in ipairs(policy.choices) do
      if type(choice.label)~="string" or #choice.label==0 then return nil end
      local prob=choice.policy_probability or 0
      if idx>3 then
        -- Keep extra choices in exec_choices for cycle breaking without overflowing the panel.
      elseif idx>1 and top_prob>=0.95 and prob<0.005 then
        filtered_tail=true
      else
        local target_cards=nil
        if policy.scope=="pack" and type(choice.target_slots)=="table" and #choice.target_slots>0 then
          target_cards=tokens_for(p,choice.target_slots,true)
        end
        alternatives[#alternatives+1]={
          action=choice.action or "",
          label=choice.label,
          cards=target_cards,
          badge=shop_badge_text(choice),
          badge_kind=shop_badge_kind(choice.action),
          badge_color=shop_badge_color(choice.action),
          preference=pct(prob),
          prob=prob,
          why=short_text(choice.why,58),
        }
      end
    end
    local mode = policy.scope=="shop" and "shop_policy"
      or (policy.scope=="blind-select" and "blind_select_policy" or "pack_policy")
    local phase = policy.scope=="shop" and "Shop"
      or (policy.scope=="blind-select" and "BlindSelect" or "Pack")
    return {mode=mode,phase=phase,alternatives=alternatives,detail=detail,
      filtered_tail=filtered_tail,money=type(p.money)=="number" and ("$"..fmt(p.money)) or nil,
      picks_left=type(p.pack_choices_left)=="number" and p.pack_choices_left or nil,
      exec_choice=policy.choices[1],exec_choices=policy.choices}
  end
  if policy and policy.status=="ok" and (policy.scope=="playing" or policy.scope=="ante1-blind" or policy.scope=="opening-hand-only") and #policy.choices>=1 then
    local top_prob=policy.choices[1].policy_probability or 0
    local alternatives={}
    local filtered_tail=false
    for idx,choice in ipairs(policy.choices) do
      local act=choice.action
      local is_card_act=(act=="Play" or act=="Discard")
      local is_inv_act=(act=="Use Consumable" or act=="Sell Joker" or act=="Sell Consumable" or act=="Move Joker")
      if not is_card_act and not is_inv_act then return nil end
      local tokens
      if is_card_act then
        tokens=tokens_for(p,choice.slots,true)
        if not tokens then return nil end
      else
        if type(choice.label)~="string" or #choice.label==0 then return nil end
        if type(choice.target_slots)=="table" and #choice.target_slots>0 then
          tokens=tokens_for(p,choice.target_slots,true)
          if not tokens then return nil end
        else
          tokens={}
        end
      end
      local prob=choice.policy_probability or 0
      if idx>3 then
        -- Keep extra choices in exec_choices for cycle breaking without overflowing the panel.
      elseif idx>1 and top_prob>=0.95 and prob<0.005 then
        filtered_tail=true
      elseif is_card_act then
        local preview=choice.preview
        local pts=preview and type(preview.luck_free_points)=="number" and preview.luck_free_points or nil
        local score=pts and fmt(pts) or nil
        local clear=pts~=nil and (p.chips+pts>=p.requirement) or false
        local delta=nil
        if act=="Play" and pts~=nil then
          delta=clear and "Clears blind" or ("-"..fmt(math.max(0,p.requirement-(p.chips+pts))).." left")
        end
        alternatives[#alternatives+1]={action=act,cards=tokens,
          label=act=="Play" and (preview and preview.hand or "Play cards") or "Discard "..#tokens.." cards",
          score=score,clear=clear,delta=delta,preference=pct(prob),prob=prob,
          why=short_text(choice.why,64)}
      else
        local badge, badge_kind, badge_color, subtitle
        if act=="Use Consumable" then
          badge="USE"
          badge_kind="buy"
          badge_color="#2e8b57"
          subtitle=type(choice.slot)=="number" and ("Consumable #"..tostring(choice.slot)) or "Use held card"
        elseif act=="Move Joker" then
          badge="MOVE"
          badge_kind="play"
          badge_color="#2980b9"
          if type(choice.from_index)=="number" and type(choice.to_index)=="number" then
            subtitle="Slot #"..tostring(choice.from_index).." -> #"..tostring(choice.to_index)
          elseif type(choice.slot)=="number" then
            subtitle="Joker #"..tostring(choice.slot)
          else
            subtitle="Reorder Joker"
          end
        else
          badge=type(choice.sell_value)=="number" and ("+$"..fmt(choice.sell_value)) or "SELL"
          badge_kind="sell"
          badge_color="#a94d43"
          if type(choice.slot)=="number" then
            subtitle=(act=="Sell Joker" and "Joker #" or "Consumable #")..tostring(choice.slot)
          end
        end
        alternatives[#alternatives+1]={action=act,cards=tokens,
          label=choice.label,badge=badge,badge_kind=badge_kind,badge_color=badge_color,
          subtitle=subtitle,preference=pct(prob),prob=prob,
          why=short_text(choice.why,64)}
      end
    end
    return {mode="policy",alternatives=alternatives,detail=detail,filtered_tail=filtered_tail,
      remaining=fmt(math.max(0,p.requirement-p.chips)),
      exec_choice=policy.choices[1],exec_choices=policy.choices}
  end
  local reason=(policy and policy.status=="unsupported") and short_text(policy.reason,48) or nil
  if not best then
    return detail and {mode="unavailable",phase=p.phase or "Playing",detail=true,reason=reason} or nil
  end
  local tokens=tokens_for(p,best.slots)
  if not tokens then return nil end
  return {mode="hint",hand=best.hand,score=fmt(best.score),cards=tokens,
    clear=best.score+p.chips>=p.requirement,
    needed=fmt(math.max(0,p.requirement-p.chips)),detail=detail,reason=reason}
end

local function paint_frame(box,w,h,th,alpha)
  local r=th.radius
  local dy=th.shadow_dy
  -- Outer drop shadow
  box(0,dy,w,h,r,th.shadow,alpha*0.88)
  -- Crisp outer CRT/bezel border
  box(0,0,w,h,r,th.outer_border,alpha)
  -- Subtle inner bevel highlight
  box(2,2,w-4,h-4,math.max(2,r-2),th.bevel_top,alpha)
  -- Main panel body
  box(3,3,w-6,h-6,math.max(2,r-3),th.body,alpha)
end

local function paint_meter(box,mx,my,mw,mh,prob,th,alpha)
  local p=math.max(0,math.min(1,tonumber(prob) or 0))
  box(mx,my,mw,mh,math.max(1,math.floor(mh/2)),th.meter_bg,alpha)
  local fill_w=math.max(mh,math.floor(mw*p+0.5))
  if p<=0 then fill_w=0 end
  if fill_w>0 then
    local col=p>=0.70 and th.meter_hi or (p>=0.35 and th.meter_mid or th.meter_lo)
    box(mx,my,math.min(mw,fill_w),mh,math.max(1,math.floor(mh/2)),col,math.min(1,alpha+0.06))
  end
end

local function paint_card_pills(box,text,cards,start_x,start_y,compact,th,alpha)
  local cw=compact and 30 or 34
  local ch=compact and 26 or 30
  local gap=compact and 3 or 4
  local text_a=math.min(1,alpha+0.12)
  for i,c in ipairs(cards) do
    local bx=start_x+(i-1)*(cw+gap)
    -- Drop shadow + 3D bottom lip + crisp card face
    box(bx,start_y+3,cw,ch,4,th.card_shadow,alpha*0.9)
    box(bx,start_y+1,cw,ch,4,th.card_lip,text_a)
    box(bx,start_y,cw,ch-2,4,th.card_face,text_a)
    local fg=c.red and th.card_red or th.card_blk
    text(bx,start_y+(compact and 2 or 3),c.rank,compact and 13 or 15,fg,"center",cw,text_a)
    text(bx,start_y+(compact and 14 or 16),c.suit,compact and 9 or 10,fg,"center",cw,text_a)
  end
end

-- Draw an information card in the empty play area above the hand (Playing)
-- or top-left over the decorative Shop/Blind/Pack banner.
-- Coordinates in logical 720px design space; resolution independent. No input interception.
function M.paint(d,v,w,h,cfg,hover_id)
  local hitboxes={}
  if not v then return {hitboxes=hitboxes,panel_rect=nil} end
  local nc=M.normalize_cfg(cfg)
  local th=M.THEMES[nc.theme]
  local alpha=nc.alpha
  local text_a=math.min(1,alpha+0.12)
  local compact=th.compact
  local scale=math.min(w/1024,h/640)
  local max_bottom=math.floor(h*0.50/scale)-th.shadow_dy

  local function make_panel(x,y,width,height)
    local panel_rect={x=x*scale,y=y*scale,w=width*scale,h=height*scale}
    local function box(ax,by,cw,ch,r,col,al) d.box((x+ax)*scale,(y+by)*scale,cw*scale,ch*scale,r*scale,col,al or alpha) end
    local function text(ax,by,s,size,col,align,tw,al) d.text((x+ax)*scale,(y+by)*scale,s,size*scale,col,align,(tw or width-20)*scale,al or text_a) end
    local function add_hit(id,rx,ry,rw,rh)
      hitboxes[#hitboxes+1]={id=id,x=(x+rx)*scale,y=(y+ry)*scale,w=rw*scale,h=rh*scale}
    end
    local function pill(id,rx,ry,rw,rh,label,size,bg,bg_hov,fg)
      local hov=(hover_id==id)
      local col=hov and (bg_hov or th.play) or (bg or th.body)
      box(rx,ry,rw,rh,4,col,hov and math.min(1,alpha+0.12) or text_a)
      text(rx,ry+math.max(1,math.floor((rh-size)/2)),label,size,fg or th.white,"center",rw,text_a)
      add_hit(id,rx,ry,rw,rh)
    end
    local function header_pills(hdr_h)
      local ph=hdr_h-4
      local py=5
      local rx=width-6
      local function push(id,pw,lbl)
        rx=rx-pw
        pill(id,rx,py,pw,ph,lbl,9,th.body,th.play,th.white)
        rx=rx-3
      end
      push("toggle",18,"x")
      push("help",18,"?")
      push("detail",18,v.detail and "-" or "+")
    end
    local function action_row(ry,bh,exec_lbl)
      local speed_w=compact and 36 or 40
      local auto_w=compact and 62 or 68
      local gap=4
      local exec_w=(width-20)-auto_w-speed_w-gap*2
      local fs=compact and 9.5 or 10
      pill("exec",10,ry,exec_w,bh,exec_lbl or "Do Move (E)",compact and 10 or 10.5,"#25855a","#2fa872",th.white)
      local ax=10+exec_w+gap
      local auto_on=nc.autoplay_active
      pill("auto",ax,ry,auto_w,bh,auto_on and "Pause (A)" or "Auto (A)",fs,
        auto_on and "#c97a16" or th.header_bg,auto_on and "#e08e24" or th.play,th.white)
      local sx=ax+auto_w+gap
      local speed_lbl=M.AUTOPLAY_LABELS[nc.autoplay_speed] or M.AUTOPLAY_LABELS[2]
      pill("speed",sx,ry,speed_w,bh,speed_lbl,fs,th.header_bg,th.play,th.why_accent)
    end
    return panel_rect,box,text,add_hit,pill,header_pills,action_row
  end

  if v.mode=="cue" then
    local status=v.status or "waiting"
    local auto_on=nc.autoplay_active or (cfg==nil and v.autoplay_active) or false
    if auto_on and status~="auto" then
      status="auto"
    end
    local speed_i=(cfg~=nil and cfg.autoplay_speed~=nil) and nc.autoplay_speed or (v.autoplay_speed or nc.autoplay_speed)
    local speed_lbl=M.AUTOPLAY_LABELS[speed_i] or M.AUTOPLAY_LABELS[2]
    local raw_act=type(v.action)=="string" and v.action or nil
    if raw_act then raw_act=raw_act:gsub("%%","") end

    local label
    if status=="auto" then
      local tail=raw_act and short_text(raw_act,12) or (v.status=="thinking" and "Thinking" or nil)
      label=tail and ("Auto "..speed_lbl.." - "..tail) or ("Auto "..speed_lbl)
      label=short_text(label,26) or ("Auto "..speed_lbl)
    elseif status=="ready" then
      label=short_text(raw_act or "Hint Ready",22) or "Hint Ready"
    elseif status=="thinking" then
      label="Coach - Thinking"
    elseif status=="offline" then
      label="Engine offline"
    elseif status=="abstained" then
      label="Coach - Abstained"
    else
      label="Coach (C)"
    end

    local height=compact and 22 or 24
    local help_w=compact and 18 or 19
    local pause_w=(status=="auto") and (compact and 20 or 22) or 0
    local min_w=compact and 168 or 176
    local max_w=compact and 202 or 210
    local est_w=54 + pause_w + math.floor(#label*(compact and 5.6 or 6.0))
    local width=math.max(min_w,math.min(max_w,est_w))
    local x,y
    if v.phase=="Shop" or v.phase=="BlindSelect" or v.phase=="Pack" or v.phase=="RoundEval" then
      x,y=12,12
    else
      x=math.floor(w*.645/scale-width/2)
      x=math.max(8,math.min(x,math.floor(w/scale-width-8)))
      y=math.max(8,max_bottom-height)
    end

    local border_col=th.cue_border
    if status=="ready" then
      border_col=th.buy
    elseif status=="abstained" or status=="offline" then
      border_col=th.discard
    elseif status=="auto" then
      border_col=th.why_accent
    end

    local panel_rect,box,text,add_hit,pill=make_panel(x,y,width,height)
    -- Outer drop shadow, status-tinted pill frame, and recessed inner trough
    box(0,2,width,height,6,th.shadow,alpha*0.85)
    box(0,0,width,height,6,border_col,alpha)
    box(1.5,1.5,width-3,height-3,5,th.header_bg,alpha)

    local py=2.5
    local bh=height-5
    local hx=width-help_w-2.5
    pill("help",hx,py,help_w,bh,"?",compact and 9.5 or 10,th.body,th.play,th.why_accent)

    local main_right=hx-2
    if status=="auto" then
      local px=hx-pause_w-2
      pill("auto",px,py,pause_w,bh,"||",compact and 9 or 9.5,"#c97a16","#e08e24",th.white)
      main_right=px-2
    end

    -- Raised clickable button face distinct from outer border & recessed trough
    local mx=2.5
    local main_w=math.max(40,main_right-mx)
    local hov_main=(hover_id=="toggle")
    local face_col=hov_main and th.play or th.body
    local bevel_col=hov_main and th.play or th.bevel_top
    box(mx,py,main_w,bh,4,bevel_col,text_a)
    box(mx,py+1,main_w,bh-1,4,face_col,text_a)
    add_hit("toggle",mx,py,main_w,bh)

    -- Colorblind-safe vector status primitive (pure box() + safe ASCII '!' / 'A')
    local ix=mx+5
    local iy=py+math.floor((bh-10)/2)
    if status=="ready" then
      box(ix,iy,10,10,5,th.buy,text_a)
      box(ix+2.5,iy+2.5,5,5,2.5,th.clear,text_a)
    elseif status=="thinking" then
      local step=math.floor((v.now or 0)*6)%3
      local h1,h2,h3=4,9,6
      if step==1 then h1,h2,h3=9,6,4
      elseif step==2 then h1,h2,h3=6,4,9 end
      box(ix+0.5,iy+(10-h1),2.2,h1,1,th.play,text_a)
      box(ix+3.9,iy+(10-h2),2.2,h2,1,th.why_accent,text_a)
      box(ix+7.3,iy+(10-h3),2.2,h3,1,th.play,text_a)
    elseif status=="abstained" or status=="offline" then
      box(ix,iy,10,10,2.5,th.discard,text_a)
      text(ix,iy+0.5,"!",9,th.white,"center",10,text_a)
    elseif status=="auto" then
      box(ix,iy,10,10,2.5,th.why_accent,text_a)
      text(ix,iy+0.5,"A",8.5,th.header_bg,"center",10,text_a)
    else
      -- Waiting / Idle: hollow vector ring
      box(ix,iy,10,10,5,th.muted,text_a)
      box(ix+2,iy+2,6,6,3,face_col,text_a)
    end

    -- Crisp vector downward triangle / dropdown caret (7 -> 5 -> 3 -> 1 stepped pixel rows)
    local chev_w=11
    local chev_x=mx+main_w-chev_w-2
    local lbl_x=ix+14
    local lbl_w=math.max(24,chev_x-lbl_x-1)
    local fs=compact and 9 or 9.5
    local lbl_col=(status=="waiting") and th.cue_text or th.white
    text(lbl_x,py+math.max(1,math.floor((bh-fs)/2)),label,fs,lbl_col,"left",lbl_w,text_a)
    local cx=chev_x+math.floor((chev_w-7)/2)
    local cy=py+math.floor((bh-4)/2)
    local caret_col=hov_main and th.white or th.muted
    box(cx,cy,7,1.2,0,caret_col,text_a)
    box(cx+1,cy+1,5,1.2,0,caret_col,text_a)
    box(cx+2,cy+2,3,1.2,0,caret_col,text_a)
    box(cx+3,cy+3,1,1.2,0,caret_col,text_a)
    return {hitboxes=hitboxes,panel_rect=panel_rect}
  end

  if v.mode=="cash_out" then
    local width=compact and 248 or 264
    local hdr_h=compact and 19 or 21
    local bh=compact and 20 or 22
    local body_y=hdr_h+(compact and 7 or 8)
    local height=body_y+bh+(compact and 7 or 8)
    local x,y=10,10
    local panel_rect,box,text,add_hit,pill=make_panel(x,y,width,height)
    paint_frame(box,width,height,th,alpha)
    box(3,3,width-6,hdr_h,math.max(2,th.radius-3),th.header_bg,alpha)
    text(11,compact and 6 or 7,"ROUND CLEARED",9.5,th.clear,nil,width-130)

    local ph=hdr_h-4
    local py=5
    local rx=width-6
    local auto_on=nc.autoplay_active or (cfg==nil and v.autoplay_active) or false
    local speed_i=(cfg~=nil and cfg.autoplay_speed~=nil) and nc.autoplay_speed or (v.autoplay_speed or nc.autoplay_speed)
    local speed_lbl=M.AUTOPLAY_LABELS[speed_i] or M.AUTOPLAY_LABELS[2]
    local function push_pill(id,pw,lbl,bg,bg_hov,fg)
      rx=rx-pw
      pill(id,rx,py,pw,ph,lbl,9,bg or th.body,bg_hov or th.play,fg or th.white)
      rx=rx-3
    end
    push_pill("toggle",18,"x")
    push_pill("help",18,"?")
    push_pill("speed",32,speed_lbl,th.body,th.play,th.why_accent)
    push_pill("auto",38,auto_on and "Pause" or "Auto",
      auto_on and "#c97a16" or th.body,auto_on and "#e08e24" or th.play,th.white)

    if nc.allow_exec and v.exec_choice~=nil then
      pill("exec",10,body_y,width-20,bh,"Cash Out (E)",compact and 10.5 or 11,"#25855a","#2fa872",th.white)
    else
      text(11,body_y+4,"Enable Do Move (E) in Config to cash out",9.5,th.muted,nil,width-22)
    end
    return {hitboxes=hitboxes,panel_rect=panel_rect}
  end

  if v.mode=="help" then
    local keys=v.keys or {}
    local legend=v.legend or {}
    local width=compact and 356 or 380
    local hdr_h=compact and 20 or 22
    local key_y=hdr_h+(compact and 7 or 8)
    local row_h=compact and 17 or 18
    local div1_y=key_y+#keys*row_h+(compact and 3 or 4)
    local leg_y=div1_y+(compact and 6 or 8)
    local leg_h=compact and 14 or 15
    local foot_y=leg_y+#legend*leg_h+(compact and 6 or 8)
    local height=foot_y+(compact and 15 or 17)
    local x=math.floor(w*0.50/scale-width/2)
    x=math.max(8,math.min(x,math.floor(w/scale-width-8)))
    local target_y=math.floor(h*0.26/scale-height/2)
    local y=math.max(8,math.min(target_y,max_bottom-height))
    local panel_rect,box,text,add_hit,pill=make_panel(x,y,width,height)

    paint_frame(box,width,height,th,alpha)
    box(3,3,width-6,hdr_h,math.max(2,th.radius-3),th.header_bg,alpha)
    text(12,compact and 5 or 6,"COACH CONTROLS & LEGEND",10,th.white,nil,width-84)
    pill("help",width-56,5,48,hdr_h-4,"Close",9.5,th.body,th.play,th.why_accent)

    for i,row in ipairs(keys) do
      local ry=key_y+(i-1)*row_h
      box(12,ry-1,40,compact and 14 or 15,4,th.header_bg,text_a)
      box(12,ry-1,3,compact and 14 or 15,1,th.play,text_a)
      text(14,ry+(compact and 1 or 1.5),row[1],9.5,th.why_accent,"center",38)
      text(58,ry+(compact and 1 or 1.5),row[2],compact and 9.5 or 10,th.white,nil,width-70)
    end

    box(12,div1_y,width-24,1,0,th.divider,alpha)
    local leg_box_h=#legend*leg_h+4
    box(12,leg_y-3,width-24,leg_box_h,4,th.why_bg,alpha)
    box(12,leg_y-3,3,leg_box_h,1,th.why_accent,text_a)
    for i,line in ipairs(legend) do
      local ly=leg_y+(i-1)*leg_h
      text(21,ly,line,9,i<=2 and th.why_text or th.muted,nil,width-34)
    end

    if v.footer then
      text(12,foot_y,v.footer,9,th.muted,"center",width-24)
    end
    return {hitboxes=hitboxes,panel_rect=panel_rect}
  end

  if v.mode=="shop_policy" or v.mode=="blind_select_policy" or v.mode=="pack_policy" then
    local alt_count=v.alternatives and math.max(0,#v.alternatives-1) or 0
    local is_pack = v.mode=="pack_policy"
    local a=v.alternatives[1]
    local show_why=nc.show_why and a and a.why and #a.why>0
    local show_targets=is_pack and a and type(a.cards)=="table" and #a.cards>0
    local show_exec=nc.allow_exec and v.exec_choice~=nil
    local width
    if compact then
      width=v.detail and (is_pack and 298 or 276) or (is_pack and 282 or 264)
    else
      width=v.detail and (is_pack and 312 or 288) or (is_pack and 294 or 276)
    end
    local hdr_h=compact and 19 or 21
    local target_h=show_targets and (compact and 32 or 36) or 0
    local exec_h=show_exec and (compact and 22 or 24) or 0
    local base_h=(compact and (show_why and 80 or 64) or (show_why and 90 or 74))+target_h+exec_h
    local row_h=compact and 15 or 17
    local height
    if v.detail then
      height=base_h + (alt_count>0 and (30 + alt_count*row_h) or 32)
    else
      height=base_h
    end
    local x,y=10,10
    local header = v.mode=="shop_policy" and "SHOP COACH"
      or (v.mode=="blind_select_policy" and "BLIND SELECT" or "PACK COACH")
    local panel_rect,box,text,add_hit,pill,header_pills,action_row=make_panel(x,y,width,height)

    paint_frame(box,width,height,th,alpha)
    -- Recessed header strip
    box(3,3,width-6,hdr_h,math.max(2,th.radius-3),th.header_bg,alpha)
    text(11,compact and 6 or 7,header,10,th.muted,nil,width-90)
    header_pills(hdr_h)

    local body_y=hdr_h+(compact and 5 or 7)
    text(11,body_y,a.label,compact and 13 or 14,th.white,nil,width-94)
    local bcol=shop_badge_color(a.action,th)
    box(width-78,body_y-1,67,compact and 22 or 24,5,bcol,text_a)
    text(width-78,body_y+(compact and 3 or 4),a.badge,compact and 12 or 12.5,th.white,"center",67)

    local meta_y=body_y+(compact and 24 or 27)
    if is_pack and v.picks_left then
      text(11,meta_y,"Picks: "..tostring(v.picks_left),10,th.muted,nil,90)
    elseif v.money then
      text(11,meta_y,"Bank: "..v.money,10,th.muted,nil,90)
    end
    -- Visual confidence meter bar + pick %
    local meter_x=96
    local meter_w=math.max(46,width-meter_x-78)
    paint_meter(box,meter_x,meta_y+4,meter_w,5,a.prob,th,alpha)
    text(width-72,meta_y,a.preference,10,(a.prob and a.prob>=0.7) and th.clear or th.muted,"right",61)

    local next_y=meta_y+(compact and 15 or 17)
    if show_targets then
      paint_card_pills(box,text,a.cards,11,next_y,compact,th,alpha)
      next_y=next_y+target_h
    end
    if show_why then
      local wy=next_y
      box(10,wy-2,width-20,compact and 16 or 17,4,th.why_bg,alpha)
      box(10,wy-2,3,compact and 16 or 17,1,th.why_accent,text_a)
      text(17,wy,a.why,9.5,th.why_text,nil,width-30)
      next_y=wy+(compact and 18 or 20)
    end

    if show_exec then
      local bh=compact and 18 or 20
      action_row(next_y,bh,"Do Move (E)")
    end

    if v.detail then
      local dy=base_h-1
      box(10,dy,width-20,1,0,th.divider,alpha)
      if alt_count>=1 then
        text(11,dy+4,"ALTERNATIVES",9,th.muted)
        for i=2,#v.alternatives do
          local q=v.alternatives[i]
          local ry=dy+15+(i-2)*row_h
          local alt_lbl=q.label
          if is_pack and type(q.cards)=="table" and #q.cards>0 then
            local cl={}
            for _,c in ipairs(q.cards) do cl[#cl+1]=c.rank..c.suit end
            alt_lbl=alt_lbl.." ("..table.concat(cl,", ")..")"
          end
          text(11,ry,i..". "..alt_lbl,9.5,th.white,nil,width-74)
          text(width-62,ry,q.preference,9.5,th.muted,"right",51)
        end
      else
        local msg=v.filtered_tail and "Dominant choice (others <0.5%)" or "Only legal choice"
        text(11,dy+6,msg,9.5,th.white)
      end
      text(11,height-13,"Pick % = coach's pick strength, not win odds",8.5,th.muted)
    end
    return {hitboxes=hitboxes,panel_rect=panel_rect}
  end

  -- Playing / Hint / Unavailable panels
  local alt_count=(v.mode=="policy" and v.alternatives) and math.max(0,#v.alternatives-1) or 0
  local a_top=(v.mode=="policy" and v.alternatives) and v.alternatives[1] or nil
  local show_why=nc.show_why and a_top and a_top.why and #a_top.why>0
  local hdr_h=compact and 19 or 22

  local width
  if v.mode=="policy" then
    if compact then
      width=v.detail and 344 or 296
    else
      width=v.detail and 362 or 312
    end
  elseif v.mode=="unavailable" then
    width=v.reason and 320 or 278
  else
    width=compact and 296 or 308
  end

  local height
  local base_h
  local show_exec=(v.mode=="policy") and nc.allow_exec and (v.exec_choice~=nil)
  local exec_h=show_exec and (compact and 22 or 24) or 0
  if v.mode=="policy" then
    base_h=(compact and (show_why and 104 or 86) or (show_why and 120 or 100))+exec_h
    if v.detail then
      local row_h=compact and 19 or 21
      height=base_h + (alt_count>0 and (34 + alt_count*row_h) or 36)
    else
      height=base_h
    end
  elseif v.mode=="hint" then
    height=v.detail and 146 or 106
  else
    height=v.reason and 92 or 81
  end

  local x,y
  if v.mode=="unavailable" and (v.phase=="Shop" or v.phase=="BlindSelect" or v.phase=="Pack") then
    x,y=10,10
  else
    x=math.floor(w*.645/scale-width/2)
    x=math.max(8,math.min(x,math.floor(w/scale-width-8)))
    local target_y=math.floor(h*.48/scale-height/2)
    y=math.max(8,math.min(target_y,max_bottom-height))
  end

  -- Panel stays strictly above the hand row (bottom+shadow <= 50% screen height)
  -- so it never clips card pips in slots 4-8, even when cards are raised.
  local panel_rect,box,text,add_hit,pill,header_pills,action_row=make_panel(x,y,width,height)

  paint_frame(box,width,height,th,alpha)
  box(3,3,width-6,hdr_h,math.max(2,th.radius-3),th.header_bg,alpha)

  if v.mode=="unavailable" then
    text(11,6,"COACH",10.5,th.muted,nil,width-90)
    header_pills(hdr_h)
    text(11,hdr_h+7,v.reason and "Coach abstained" or "No score hint for this hand",13.5,th.white)
    if v.reason then
      text(11,hdr_h+27,v.reason,10,th.muted)
    end
    text(11,height-17,"Click header buttons or press ? / H / Tab / C",9.5,th.muted)
    return {hitboxes=hitboxes,panel_rect=panel_rect}
  end

  if v.mode=="policy" then
    text(11,compact and 5 or 6,"COACH | "..th.short:upper(),10,th.muted,nil,width-96)
    header_pills(hdr_h)

    local a=v.alternatives[1]
    local is_inv=(a.action=="Use Consumable" or a.action=="Sell Joker" or a.action=="Sell Consumable" or a.action=="Move Joker")
    local headline=(a.action=="Play" and "Play: " or "")..a.label
    local head_size=compact and ((a.action=="Play" or is_inv) and 14 or 16) or ((a.action=="Play" or is_inv) and 15 or 18)
    local body_y=hdr_h+(compact and 5 or 7)
    text(11,body_y,headline,head_size,th.white,nil,width-116)

    local badge_col
    if a.badge_kind then
      badge_col=th[a.badge_kind] or th.play
    elseif a.action=="Play" then
      badge_col=th.play
    else
      badge_col=th.discard
    end
    local badge_txt=a.badge or a.score or "Draw new"
    box(width-99,body_y-1,88,compact and 24 or 27,5,badge_col,text_a)
    text(width-99,body_y+(compact and 3 or 4),badge_txt,compact and 14 or 15,th.white,"center",88)

    local cards_y=body_y+(compact and 27 or 31)
    local cards=a.cards
    if #cards>0 then
      paint_card_pills(box,text,cards,11,cards_y,compact,th,alpha)
    elseif a.subtitle then
      text(11,cards_y+6,a.subtitle,11.5,th.muted,nil,width-122)
    end

    -- Right-side status: delta / confidence meter bar / preference %
    local right_x=width-102
    local right_w=91
    if a.delta then
      text(right_x,cards_y-1,a.delta,10,a.clear and th.clear or th.muted,"right",right_w)
      paint_meter(box,right_x+10,cards_y+13,right_w-10,5,a.prob,th,alpha)
      text(right_x,cards_y+20,a.preference.." pick",9.5,th.muted,"right",right_w)
    else
      paint_meter(box,right_x+10,cards_y+5,right_w-10,6,a.prob,th,alpha)
      text(right_x,cards_y+14,a.preference.." pick",10.5,th.muted,"right",right_w)
    end

    if show_why then
      local wy=base_h-exec_h-(compact and 20 or 22)
      box(10,wy-2,width-20,compact and 17 or 18,4,th.why_bg,alpha)
      box(10,wy-2,3,compact and 17 or 18,1,th.why_accent,text_a)
      text(17,wy+1,a.why,9.5,th.why_text,nil,width-30)
    end

    if show_exec then
      local bh=compact and 18 or 20
      local ey=base_h-bh-3
      action_row(ey,bh,"Do Move (E)")
    end

    if v.detail then
      local dy=base_h
      local row_h=compact and 19 or 21
      box(10,dy,width-20,1,0,th.divider,alpha)
      if alt_count>=1 then
        text(11,dy+4,"ALTERNATIVES",9.5,th.muted)
        for i=2,#v.alternatives do
          local q=v.alternatives[i]
          local ry=dy+17+(i-2)*row_h
          local labels={}
          for _,c in ipairs(q.cards) do labels[#labels+1]=c.rank..c.suit end
          local desc, right_txt
          if q.action=="Play" then
            desc=i..". Play "..q.label..": "..table.concat(labels," ")
            right_txt=(q.score and q.score.." pts | " or "")..q.preference
          elseif q.action=="Discard" then
            desc=i..". Discard "..table.concat(labels," ")
            right_txt=q.preference
          else
            desc=i..". "..q.label..(#labels>0 and (" ("..table.concat(labels," ")..")") or "")
            local val=(q.badge and q.badge~="USE" and q.badge~="SELL") and (q.badge.." | ") or ""
            right_txt=val..q.preference
          end
          text(11,ry,desc,10.5,th.white,nil,width-120)
          text(width-106,ry,right_txt,10.5,th.muted,"right",95)
        end
      else
        local msg=v.filtered_tail and "Dominant choice (other options <0.5%)" or "Only legal choice for this hand"
        text(11,dy+7,msg,10.5,th.white)
      end
      text(11,height-15,"Pick % = coach's pick strength, not win odds",9.5,th.muted)
    end
    return {hitboxes=hitboxes,panel_rect=panel_rect}
  end

  -- Score-only fallback hint
  text(11,compact and 5 or 6,"BEST SCORE NOW",10.5,th.muted,nil,width-90)
  header_pills(hdr_h)
  local body_y=hdr_h+5
  text(11,body_y,v.hand,18,th.white)
  box(width-99,body_y-1,88,27,5,th.play,text_a)
  text(width-99,body_y+2,v.score,18,th.white,"center",88)
  paint_card_pills(box,text,v.cards,11,body_y+30,compact,th,alpha)
  local note=v.clear and "Clears blind" or "Not enough"
  text(width-102,body_y+39,note,11.5,v.clear and th.clear or th.muted,"right",91)
  if v.detail then
    box(10,98,width-20,1,0,th.divider,alpha)
    text(11,105,v.needed.." points remaining",11.5,th.white)
    text(11,122,v.reason and ("Abstained: "..v.reason) or "Score only - not strategy or win odds",9.5,th.muted)
  end
  return {hitboxes=hitboxes,panel_rect=panel_rect}
end

-- Convert the same paint calls to LÖVE shapes, using Balatro's native pixel font when available.
function M.draw(gr,v,cfg,hover_id)
  if not v then return {hitboxes={},panel_rect=nil} end
  local function rgb(hex,a)
    return tonumber(hex:sub(2,3),16)/255,tonumber(hex:sub(4,5),16)/255,tonumber(hex:sub(6,7),16)/255,a or 1
  end
  local font=(G and G.LANG and G.LANG.font and G.LANG.font.FONT) or (gr.getFont and gr.getFont())
  if font and gr.setFont then gr.setFont(font) end
  local font_h=(font and font.getHeight and font:getHeight()) or 14
  local backend={
    box=function(x,y,w,h,r,col,a)
      gr.setColor(rgb(col,a))
      gr.rectangle("fill",x,y,w,h,r,r)
    end,
    text=function(x,y,s,size,col,align,w,a)
      local z=size/font_h
      gr.setColor(rgb(col,a))
      gr.printf(s,x,y,w/z,align or "left",0,z,z)
    end
  }
  return M.paint(backend,v,gr.getWidth(),gr.getHeight(),cfg,hover_id)
end

return M
