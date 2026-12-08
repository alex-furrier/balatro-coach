local V=dofile("mod/BalatroCoach/view.lua")
local p={chips=250,requirement=300,cards={{rank="9",suit="Hearts",visible=true},{rank="9",suit="Clubs",visible=true}}}
local best={hand="Pair",score=56,slots={1,2}}
local v=V.model(p,best,false)
assert(v.clear and v.score=="56" and #v.cards==2)
assert(not V.model(p,nil,false))
assert(V.model(p,nil,true).mode=="unavailable")
assert(not V.model(nil,best,true))
p.cards[1].visible=false
assert(not V.model(p,best,false))
p.cards[1].visible=true
best.score=1234567
assert(V.model(p,best,false).score=="1,234,567")
for _,wh in ipairs({{320,200},{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
  local w,h=wh[1],wh[2]
  local calls=0
  local function check(x,y,a,b)
    assert(x>=0 and y>=0 and x+a<=w and y+b<=h)
    calls=calls+1
  end
  V.paint({box=function(x,y,a,b)check(x,y,a,b)end,text=function(x,y,s,size,_,_,width)check(x,y,width,size)end},
    V.model(p,best,true),w,h)
  assert(calls>8)
end
print("render model, hidden information and compact bounds: PASS")
local pol={status="ok",scope="opening-hand-only",choices={
  {action="Discard",slots={1},policy_probability=.65},
  {action="Play",slots={1,2},policy_probability=.19,preview={hand="Pair",luck_free_points=56}},
  {action="Discard",slots={2},policy_probability=.12}
}}
local pv=V.model(p,best,true,pol)
assert(pv.mode=="policy" and #pv.alternatives==3)
assert(pv.alternatives[1].preference=="65.0%" and pv.alternatives[1].score==nil)
assert(pv.alternatives[2].label=="Pair" and pv.alternatives[2].score=="56")
assert(V.model(p,best,false,{status="unsupported"}).mode=="hint")
p.cards[1].visible=false
local pv_fd=V.model(p,best,false,pol)
assert(pv_fd and pv_fd.mode=="policy" and pv_fd.alternatives[1].cards[1].rank=="?" and pv_fd.alternatives[1].cards[1].suit=="?")
p.cards[1].visible=true
local pol_a1={status="ok",scope="ante1-blind",choices={
  {action="Play",slots={1,2},policy_probability=1.0,preview={hand="Pair",luck_free_points=56}}
}}
local pv1=V.model(p,best,true,pol_a1)
assert(pv1.mode=="policy" and #pv1.alternatives==1 and pv1.alternatives[1].score=="56")
assert(pv1.alternatives[1].clear==true and pv1.alternatives[1].delta=="Clears blind")
V.paint({box=function() end, text=function() end}, pv1, 1280, 720)
print("three distinct action labels, discard has no score, unsupported fallback, ante1-blind single-choice: PASS")

-- Primary Play delta ("-N left") when not clearing blind
local p_short={chips=100,requirement=300,cards=p.cards}
local pv_short=V.model(p_short,best,false,pol_a1)
assert(pv_short.alternatives[1].clear==false and pv_short.alternatives[1].delta=="-144 left")
local seen_short={}
V.paint({box=function() end, text=function(_,_,s) seen_short[#seen_short+1]=s end}, pv_short, 1280, 720)
local has_left=false
for _,s in ipairs(seen_short) do if s=="-144 left" then has_left=true end end
assert(has_left, "expected -144 left in policy mode")

-- Filter <0.5% tail noise when choice #1 dominates, and show hand type on Play alternatives
local pol_dom={status="ok",scope="ante1-blind",choices={
  {action="Play",slots={1,2},policy_probability=.996,preview={hand="Pair",luck_free_points=56}},
  {action="Discard",slots={1},policy_probability=.003},
  {action="Discard",slots={2},policy_probability=.001},
}}
local pv_dom=V.model(p,best,true,pol_dom)
assert(#pv_dom.alternatives==1 and pv_dom.filtered_tail==true)
local pol_nondom={status="ok",scope="ante1-blind",choices={
  {action="Play",slots={1,2},policy_probability=.90,preview={hand="Pair",luck_free_points=56}},
  {action="Discard",slots={1},policy_probability=.003},
}}
local pv_nondom=V.model(p,best,true,pol_nondom)
assert(#pv_nondom.alternatives==2 and pv_nondom.filtered_tail==false)

local texts_alt={}
V.paint({box=function() end, text=function(_,_,s) texts_alt[#texts_alt+1]=s end}, pv, 1280, 720)
local has_play_hand=false
for _,s in ipairs(texts_alt) do
  if s:find("2%. Play Pair: 9H 9C") then has_play_hand=true end
end
assert(has_play_hand, "expected hand type on Play alternative")

-- Dynamic expanded height + strict <= 50% vertical bound across resolutions (never clips card pips)
local function measure_bounds(model,w,h)
  local max_y,min_y,max_h=0,h,0
  V.paint({
    box=function(x,y,a,b)
      assert(x>=0 and y>=0 and x+a<=w and y+b<=h, string.format("box OOB: %g,%g,%g,%g in %dx%d",x,y,a,b,w,h))
      if y<min_y then min_y=y end
      if y+b>max_y then max_y=y+b end
      if b>max_h then max_h=b end
    end,
    text=function(x,y,s,size,_,_,width)
      assert(x>=0 and y>=0 and x+width<=w and y+size<=h)
    end
  }, model, w, h)
  return min_y, max_y, max_h
end

local _,_,h1=measure_bounds(pv1, 1280, 720)
local pol_two={status="ok",scope="ante1-blind",choices={pol.choices[1],pol.choices[2]}}
local _,_,h2=measure_bounds(V.model(p,best,true,pol_two), 1280, 720)
local _,_,h3=measure_bounds(pv, 1280, 720)
assert(h1<h2 and h2<h3, string.format("expected dynamic heights h1<h2<h3, got %g %g %g",h1,h2,h3))

for _,wh in ipairs({{320,200},{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
  local w,h=wh[1],wh[2]
  for _,m in ipairs({pv1, pv, V.model(p,best,false,pol), V.cue()}) do
    local _,max_y=measure_bounds(m, w, h)
    assert(max_y<=h*0.50+1, string.format("overlay bottom %g exceeded 50%% of %d", max_y, h))
  end
end

-- playing scope + unsupported abstain reason in F9 detail mode
local pol_play={status="ok",scope="playing",choices={
  {action="Play",slots={1,2},policy_probability=0.88,preview={hand="Pair",luck_free_points=120}},
  {action="Discard",slots={1},policy_probability=0.12},
}}
local pv_play=V.model(p,best,true,pol_play)
assert(pv_play.mode=="policy" and #pv_play.alternatives==2 and pv_play.alternatives[1].score=="120")

local pol_unsup={status="unsupported",reason="unknown joker: j_modded_foo"}
local uv=V.model(p,nil,true,pol_unsup)
assert(uv.mode=="unavailable" and uv.reason=="unknown joker: j_modded_foo")
local seen_unsup={}
V.paint({box=function() end, text=function(_,_,s) seen_unsup[#seen_unsup+1]=s end}, uv, 1280, 720)
local has_reason=false
for _,s in ipairs(seen_unsup) do if s:find("unknown joker: j_modded_foo",1,true) then has_reason=true end end
assert(has_reason, "expected abstain reason in F9 unavailable panel")
local _,max_y_uv=measure_bounds(uv, 1280, 720)
assert(max_y_uv<=720*0.50+1)

local hv=V.model(p,best,true,pol_unsup)
assert(hv.mode=="hint" and hv.reason=="unknown joker: j_modded_foo")

-- Shop overlay rendering: compact F8, expanded F9, <0.5% tail filter, dynamic height, top-left non-overlapping bounds
local p_shop={phase="Shop",money=14}
local pol_shop={status="ok",scope="shop",choices={
  {action="Buy",label="Buy Blueprint",cost=10,policy_probability=0.72},
  {action="Open Pack",label="Open Buffoon Pack",cost=4,policy_probability=0.18},
  {action="Next Round",label="Next Round",policy_probability=0.10},
}}
local sv_compact=V.model(p_shop,nil,false,pol_shop)
assert(sv_compact.mode=="shop_policy" and #sv_compact.alternatives==3)
assert(sv_compact.alternatives[1].badge=="$10" and sv_compact.alternatives[1].preference=="72.0%")
local sv_expand=V.model(p_shop,nil,true,pol_shop)
assert(sv_expand.mode=="shop_policy" and sv_expand.detail==true)

local pol_shop_dom={status="ok",scope="shop",choices={
  {action="Buy Voucher",label="Buy Voucher: Grabber",cost=10,policy_probability=0.98},
  {action="Next Round",label="Next Round",policy_probability=0.004},
}}
local sv_dom=V.model(p_shop,nil,true,pol_shop_dom)
assert(#sv_dom.alternatives==1 and sv_dom.filtered_tail==true)

local _,_,sh_compact=measure_bounds(sv_compact, 1280, 720)
local _,_,sh_dom=measure_bounds(sv_dom, 1280, 720)
local _,_,sh_expand=measure_bounds(sv_expand, 1280, 720)
assert(sh_compact<sh_dom and sh_dom<sh_expand, string.format("expected shop heights compact<dom<expand, got %g %g %g",sh_compact,sh_dom,sh_expand))

-- Verify Shop overlay stays strictly in top-left quadrant (never overlaps Shop Buy/Reroll/Next Round buttons)
for _,wh in ipairs({{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
  local w,h=wh[1],wh[2]
  for _,m in ipairs({sv_compact, sv_expand, sv_dom, V.cue("Shop"), V.model(p_shop,nil,true,pol_unsup)}) do
    local max_x,max_y=0,0
    V.paint({
      box=function(x,y,a,b)
        assert(x>=0 and y>=0 and x+a<=w and y+b<=h)
        if x+a>max_x then max_x=x+a end
        if y+b>max_y then max_y=y+b end
      end,
      text=function(x,y,s,size,_,_,width)
        assert(x>=0 and y>=0 and x+width<=w and y+size<=h)
      end
    }, m, w, h)
    assert(max_x<=w*0.35, string.format("shop overlay right %g exceeded 35%% of %d", max_x, w))
    assert(max_y<=h*0.32, string.format("shop overlay bottom %g exceeded 32%% of %d", max_y, h))
  end
end

-- BlindSelect & Pack policy overlays (compact + expanded + <0.5% tail filter + top-left bounds)
local p_bs={schema="public-state/v4",phase="BlindSelect",money=14}
local pol_bs={status="ok",scope="blind-select",choices={
  {action="Select Blind",label="Select Small Blind",policy_probability=0.82},
  {action="Skip Blind",label="Skip for Rare Tag",policy_probability=0.18},
}}
local bsv_compact=V.model(p_bs,nil,false,pol_bs)
assert(bsv_compact.mode=="blind_select_policy" and #bsv_compact.alternatives==2)
assert(bsv_compact.alternatives[1].badge=="PLAY" and bsv_compact.alternatives[2].badge=="SKIP")
local bsv_expand=V.model(p_bs,nil,true,pol_bs)
assert(bsv_expand.mode=="blind_select_policy" and bsv_expand.detail==true)

local p_pk={schema="public-state/v4",phase="Pack",money=8,pack_choices_left=2}
local pol_pk={status="ok",scope="pack",choices={
  {action="Pick Pack",label="Pick The Empress -> AS, KD",policy_probability=0.64},
  {action="Pick Pack",label="Pick The Hermit",policy_probability=0.30},
  {action="Skip Pack",label="Skip Pack",policy_probability=0.06},
}}
local pkv_compact=V.model(p_pk,nil,false,pol_pk)
assert(pkv_compact.mode=="pack_policy" and #pkv_compact.alternatives==3 and pkv_compact.picks_left==2)
assert(pkv_compact.alternatives[1].badge=="PICK" and pkv_compact.alternatives[3].badge=="SKIP")
local pkv_expand=V.model(p_pk,nil,true,pol_pk)
assert(pkv_expand.mode=="pack_policy" and pkv_expand.detail==true)

local pol_pk_dom={status="ok",scope="pack",choices={
  {action="Pick Pack",label="Pick Blueprint",policy_probability=0.99},
  {action="Skip Pack",label="Skip Pack",policy_probability=0.002},
}}
local pkv_dom=V.model(p_pk,nil,true,pol_pk_dom)
assert(#pkv_dom.alternatives==1 and pkv_dom.filtered_tail==true)

for _,wh in ipairs({{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
  local w,h=wh[1],wh[2]
  for _,m in ipairs({bsv_compact, bsv_expand, pkv_compact, pkv_expand, pkv_dom, V.cue("BlindSelect"), V.cue("Pack"), V.model(p_pk,nil,true,pol_unsup)}) do
    local max_x,max_y=0,0
    V.paint({
      box=function(x,y,a,b)
        assert(x>=0 and y>=0 and x+a<=w and y+b<=h)
        if x+a>max_x then max_x=x+a end
        if y+b>max_y then max_y=y+b end
      end,
      text=function(x,y,s,size,_,_,width)
        assert(x>=0 and y>=0 and x+width<=w and y+size<=h)
      end
    }, m, w, h)
    assert(max_x<=w*0.36, string.format("blind/pack overlay right %g exceeded 36%% of %d", max_x, w))
    assert(max_y<=h*0.32, string.format("blind/pack overlay bottom %g exceeded 32%% of %d", max_y, h))
  end
end
print("policy delta, tail filter, Play alt hand type, dynamic height, <=50% vertical bound, F8 cue, playing+shop+blind-select+pack scope & abstain reason: PASS")

-- Mid-hand Use Consumable (with target card chips) & Sell Joker / Sell Consumable in Playing mode
local p_mid={chips=120,requirement=600,cards={
  {rank="Ace",suit="Spades",visible=true},
  {rank="King",suit="Diamonds",visible=true},
}}
local pol_use={status="ok",scope="playing",choices={
  {action="Use Consumable",label="Use The Empress",slot=1,target_slots={1,2},policy_probability=0.58},
  {action="Sell Joker",label="Sell Luchador",slot=2,sell_value=3,policy_probability=0.25},
  {action="Play",slots={1,2},policy_probability=0.17,preview={hand="High Card",luck_free_points=40}},
}}
local mv_compact=V.model(p_mid,best,false,pol_use)
assert(mv_compact.mode=="policy" and #mv_compact.alternatives==3)
assert(mv_compact.alternatives[1].label=="Use The Empress" and mv_compact.alternatives[1].badge=="USE")
assert(#mv_compact.alternatives[1].cards==2 and mv_compact.alternatives[1].cards[1].rank=="A" and mv_compact.alternatives[1].cards[2].rank=="K")
assert(mv_compact.alternatives[2].badge=="+$3")
local mv_expand=V.model(p_mid,best,true,pol_use)
local seen_mid={}
V.paint({box=function() end, text=function(_,_,s) seen_mid[#seen_mid+1]=s end}, mv_expand, 1280, 720)
local has_empress, has_sell_alt, has_sell_val = false, false, false
for _,s in ipairs(seen_mid) do
  if s=="Use The Empress" then has_empress=true end
  if s:find("2%. Sell Luchador") then has_sell_alt=true end
  if s:find("%+%$3") then has_sell_val=true end
end
assert(has_empress and has_sell_alt and has_sell_val, "expected Use The Empress + Sell Luchador +$3 in F9 expanded")

-- Mid-hand Sell Joker as primary choice (no target cards -> subtitle shown) + Sell Consumable alt
local pol_sell={status="ok",scope="playing",choices={
  {action="Sell Joker",label="Sell Luchador",slot=1,sell_value=3,policy_probability=0.61},
  {action="Use Consumable",label="Use Mercury",slot=1,policy_probability=0.29},
  {action="Sell Consumable",label="Sell Mercury",slot=1,sell_value=1,policy_probability=0.10},
}}
local sv_mid=V.model(p_mid,best,true,pol_sell)
assert(sv_mid.mode=="policy" and sv_mid.alternatives[1].badge=="+$3" and #sv_mid.alternatives[1].cards==0)
assert(sv_mid.alternatives[1].subtitle=="Joker #1")
assert(sv_mid.alternatives[3].badge=="+$1")

-- Hidden targeted hand card renders as '?' in policy mode
p_mid.cards[2].visible=false
local mv_fd=V.model(p_mid,best,false,pol_use)
assert(mv_fd and mv_fd.alternatives[1].cards[2].rank=="?" and mv_fd.alternatives[1].cards[2].suit=="?")
p_mid.cards[2].visible=true

-- Strict <=50% vertical bound across all resolutions for mid-hand Use/Sell modes
for _,wh in ipairs({{320,200},{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
  local w,h=wh[1],wh[2]
  for _,m in ipairs({mv_compact, mv_expand, sv_mid}) do
    local _,max_y=measure_bounds(m, w, h)
    assert(max_y<=h*0.50+1, string.format("mid-hand Use/Sell overlay bottom %g exceeded 50%% of %d", max_y, h))
  end
end
print("mid-hand Use Consumable (with targets) & Sell Joker/Consumable rendering + <=50% bounds: PASS")

-- M6: 3 Balatro-native themes, theme cycling, opacity normalization, grounded `why` TL;DR rendering & strict bounds
assert(V.next_theme("balatro_arcade")=="obsidian_gold")
assert(V.next_theme("obsidian_gold")=="compact_ribbon")
assert(V.next_theme("compact_ribbon")=="balatro_arcade")
assert(V.next_theme("unknown_theme")=="balatro_arcade")
assert(V.normalize_cfg({theme="bogus",opacity=99,show_why=false}).theme=="balatro_arcade")
assert(V.normalize_cfg({theme="obsidian_gold",opacity=1,show_why=false}).alpha==V.OPACITIES[1])
assert(V.normalize_cfg({theme="obsidian_gold",opacity=1,show_why=false}).show_why==false)

local pol_why_play={status="ok",scope="playing",choices={
  {action="Play",slots={1,2},policy_probability=0.84,preview={hand="Pair",luck_free_points=120},why="Scores 120 (180 left to clear)"},
  {action="Discard",slots={1},policy_probability=0.16,why="Digs 1 card (best play 120 vs 300)"},
}}
local pol_why_shop={status="ok",scope="shop",choices={
  {action="Buy",label="Buy Blueprint",cost=10,policy_probability=0.76,why="Adds Joker to open slot (1/5) for $10"},
  {action="Next Round",label="Next Round",policy_probability=0.24,why="Saves $14 for interest"},
}}
local pol_why_bs={status="ok",scope="blind-select",choices={
  {action="Select Blind",label="Select Small Blind",policy_probability=0.81,why="Plays Small Blind for $3 + interest"},
  {action="Skip Blind",label="Skip for Rare Tag",policy_probability=0.19,why="Skips Small Blind for Rare Tag"},
}}
local pol_why_pk={status="ok",scope="pack",choices={
  {action="Pick Pack",label="Pick The Empress -> AS, KD",policy_probability=0.69,why="Uses The Empress on AS KD"},
  {action="Skip Pack",label="Skip Pack",policy_probability=0.31,why="Skips remaining pack picks"},
}}

local m_play_c=V.model(p,best,false,pol_why_play)
local m_play_e=V.model(p,best,true,pol_why_play)
local m_shop_c=V.model(p_shop,nil,false,pol_why_shop)
local m_shop_e=V.model(p_shop,nil,true,pol_why_shop)
local m_bs_e=V.model(p_bs,nil,true,pol_why_bs)
local m_pk_e=V.model(p_pk,nil,true,pol_why_pk)

assert(m_play_c.alternatives[1].why=="Scores 120 (180 left to clear)")
assert(m_shop_c.alternatives[1].why=="Adds Joker to open slot (1/5) for $10")
assert(m_bs_e.alternatives[1].why=="Plays Small Blind for $3 + interest")
assert(m_pk_e.alternatives[1].why=="Uses The Empress on AS KD")

for _,theme in ipairs(V.THEME_ORDER) do
  local cfg_on={theme=theme,show_why=true,opacity=2}
  local cfg_off={theme=theme,show_why=false,opacity=1}

  -- Verify `why` renders when show_why=true and is suppressed when show_why=false
  local seen_on, seen_off = {}, {}
  V.paint({box=function() end, text=function(_,_,s) seen_on[#seen_on+1]=s end}, m_play_c, 1280, 720, cfg_on)
  V.paint({box=function() end, text=function(_,_,s) seen_off[#seen_off+1]=s end}, m_play_c, 1280, 720, cfg_off)
  local found_on, found_off = false, false
  for _,s in ipairs(seen_on) do if s:find("Scores 120",1,true) then found_on=true end end
  for _,s in ipairs(seen_off) do if s:find("Scores 120",1,true) then found_off=true end end
  assert(found_on, "expected why TL;DR rendered for theme "..theme)
  assert(not found_off, "expected why TL;DR hidden when show_why=false for theme "..theme)

  -- Verify strict bounds across resolutions for all 3 themes
  for _,wh in ipairs({{320,200},{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
    local w,h=wh[1],wh[2]
    for _,m in ipairs({m_play_c, m_play_e, V.cue("Playing")}) do
      local max_y=0
      V.paint({
        box=function(x,y,a,b)
          assert(x>=0 and y>=0 and x+a<=w and y+b<=h, string.format("playing box OOB (%s %dx%d): %g,%g,%g,%g",theme,w,h,x,y,a,b))
          if y+b>max_y then max_y=y+b end
        end,
        text=function(x,y,s,size,_,_,width)
          assert(x>=0 and y>=0 and x+width<=w and y+size<=h, string.format("playing text OOB (%s %dx%d): %s",theme,w,h,s))
        end
      }, m, w, h, cfg_on)
      assert(max_y<=h*0.50+1, string.format("theme %s playing bottom %g exceeded 50%% of %d", theme, max_y, h))
    end
  end
  for _,wh in ipairs({{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
    local w,h=wh[1],wh[2]
    for _,m in ipairs({m_shop_c, m_shop_e, m_bs_e, m_pk_e, V.cue("Shop")}) do
      local max_x,max_y=0,0
      V.paint({
        box=function(x,y,a,b)
          assert(x>=0 and y>=0 and x+a<=w and y+b<=h, string.format("topleft box OOB (%s %dx%d)",theme,w,h))
          if x+a>max_x then max_x=x+a end
          if y+b>max_y then max_y=y+b end
        end,
        text=function(x,y,s,size,_,_,width)
          assert(x>=0 and y>=0 and x+width<=w and y+size<=h, string.format("topleft text OOB (%s %dx%d)",theme,w,h))
        end
      }, m, w, h, cfg_on)
      assert(max_x<=w*0.35, string.format("theme %s topleft right %g exceeded 35%% of %d", theme, max_x, w))
      assert(max_y<=h*0.35, string.format("theme %s topleft bottom %g exceeded 35%% of %d", theme, max_y, h))
    end
  end
end
print("M6 3 themes (balatro_arcade, obsidian_gold, compact_ribbon), why TL;DR & strict bounds: PASS")

-- M7/M8: Mouse-first Controls & Legend Help popup across all 3 themes & resolutions, plus clickable cue/header pills
local seen_cue={}
local cue_boxes={}
local res_cue=V.paint({
  box=function(x,y,a,b,r,col) cue_boxes[#cue_boxes+1]={x=x,y=y,w=a,h=b,r=r,col=col} end,
  text=function(_,_,s) seen_cue[s]=true end,
}, V.cue("Playing"), 1280, 720)
assert(seen_cue["Coach (C)"] and not seen_cue["v"] and seen_cue["?"], "expected clickable Option B cue pill 'Coach (C)', vector caret (no ASCII 'v'), and '?'")
assert(res_cue and res_cue.panel_rect and #res_cue.hitboxes==2, "expected cue hitboxes")

local seen_hdr_c, seen_hdr_e = {}, {}
V.paint({box=function() end, text=function(_,_,s) seen_hdr_c[s]=true end}, m_play_c, 1280, 720)
V.paint({box=function() end, text=function(_,_,s) seen_hdr_e[s]=true end}, m_play_e, 1280, 720)
assert(seen_hdr_c["+"] and not seen_hdr_c["Theme"] and seen_hdr_c["?"] and seen_hdr_c["x"], "expected collapsed header pills without Theme")
assert(seen_hdr_e["-"] and not seen_hdr_e["Theme"] and seen_hdr_e["?"] and seen_hdr_e["x"], "expected expanded header pills without Theme")

local expected_help_strings={
  "COACH CONTROLS & LEGEND",
  "Close",
  "Click",
  "C",
  "E",
  "A",
  "S",
  "Tab",
  "H / ?",
  "Click buttons directly on the panel",
  "Toggle Coach on / off",
  "Do Move (execute top pick)",
  "Autoplay on / pause",
  "Cycle autoplay speed: 0.4s / 1.2s / 2.5s / 4.5s",
  "Expand / collapse details",
  "Open / close this help card",
  "Pick % = how strongly coach recommends it (not win odds)",
  "Why = quick score, draw, or money note",
  "Space / Esc pauses autoplay | F7-F9 | Mods -> BalatroCoach",
  "Click Close or press ? / H / C / Esc to dismiss",
}

for _,theme in ipairs(V.THEME_ORDER) do
  local cfg_h={theme=theme,show_why=true,opacity=2}
  local hm=V.help(cfg_h)
  assert(hm.mode=="help" and #hm.keys==7 and #hm.legend==3)
  local seen_help={}
  local hr=V.paint({box=function() end, text=function(_,_,s) seen_help[s]=true end}, hm, 1280, 720, cfg_h)
  assert(hr and hr.panel_rect and #hr.hitboxes==1 and hr.hitboxes[1].id=="help")
  for _,needle in ipairs(expected_help_strings) do
    assert(seen_help[needle], "missing help string '"..needle.."' for theme "..theme)
  end
  for _,wh in ipairs({{320,200},{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
    local w,h=wh[1],wh[2]
    local max_y=0
    V.paint({
      box=function(x,y,a,b)
        assert(x>=0 and y>=0 and x+a<=w and y+b<=h, string.format("help box OOB (%s %dx%d): %g,%g,%g,%g",theme,w,h,x,y,a,b))
        if y+b>max_y then max_y=y+b end
      end,
      text=function(x,y,s,size,_,_,width)
        assert(x>=0 and y>=0 and x+width<=w and y+size<=h, string.format("help text OOB (%s %dx%d): %s",theme,w,h,s))
      end
    }, hm, w, h, cfg_h)
    assert(max_y<=h*0.50+1, string.format("help popup bottom %g exceeded 50%% of %d for theme %s", max_y, h, theme))
  end
end
print("M7/M8 Controls & Legend help popup across 3 themes & resolutions + clickable cue/header pills: PASS")

-- M8: exec_choice, hitboxes, hit_test, contains_rect, hover highlight, and strict bounds
local function hit_map(hbs)
  local m={}
  for _,hb in ipairs(hbs or {}) do m[hb.id]=hb end
  return m
end

assert(m_play_c.exec_choice and m_play_c.exec_choice.action, "playing policy must expose exec_choice")
local shop_m8=V.model({phase="Shop",money=14},nil,true,{status="ok",scope="shop",choices={
  {action="Buy",slot=1,label="Jolly Joker",cost=4,policy_probability=0.72,why="Strong +8 Mult early"},
  {action="Reroll",label="Reroll shop",cost=5,policy_probability=0.18},
  {action="Next Round",label="Next Round",policy_probability=0.10},
}})
assert(shop_m8 and shop_m8.exec_choice and shop_m8.exec_choice.action=="Buy", "shop policy must expose exec_choice")
local blind_m8=V.model({phase="BlindSelect",money=10},nil,true,{status="ok",scope="blind-select",choices={
  {action="Select Blind",label="Select Small Blind",policy_probability=0.88,why="Build economy"},
  {action="Skip Blind",label="Skip for Tag",policy_probability=0.12},
}})
assert(blind_m8 and blind_m8.exec_choice and blind_m8.exec_choice.action=="Select Blind", "blind-select policy must expose exec_choice")
local pack_m8=V.model({phase="Pack",pack_choices_left=1},nil,true,{status="ok",scope="pack",choices={
  {action="Pick Pack",slot=2,label="The Empress",policy_probability=0.65,why="+4 Mult on two cards"},
  {action="Skip Pack",label="Skip Pack",policy_probability=0.35},
}})
assert(pack_m8 and pack_m8.exec_choice and pack_m8.exec_choice.action=="Pick Pack", "pack policy must expose exec_choice")

-- Hitbox presence, V.hit_test, V.contains_rect, and allow_exec=false suppression
for _,panel in ipairs({m_play_e, shop_m8, blind_m8, pack_m8}) do
  local res=V.paint({box=function() end, text=function() end}, panel, 1280, 720, {theme="balatro_arcade",show_why=true,allow_exec=true})
  assert(res and res.panel_rect and res.hitboxes)
  local hm=hit_map(res.hitboxes)
  for _,id in ipairs({"toggle","detail","help","exec","auto","speed"}) do
    local hb=hm[id]
    assert(hb, "missing hitbox '"..id.."' on mode "..panel.mode)
    assert(V.contains_rect(hb, hb.x+hb.w/2, hb.y+hb.h/2), "contains_rect true inside "..id)
    assert(not V.contains_rect(hb, hb.x-5, hb.y-5), "contains_rect false outside "..id)
    assert(V.hit_test(res.hitboxes, hb.x+hb.w/2, hb.y+hb.h/2)==id, "hit_test failed for "..id)
  end
  assert(hm.theme==nil, "theme cycling hitbox must not be exposed on mode "..panel.mode)
  assert(V.hit_test(res.hitboxes, -10, -10)==nil)
  assert(V.contains_rect(res.panel_rect, res.panel_rect.x+4, res.panel_rect.y+4))
  local res_noexec=V.paint({box=function() end, text=function() end}, panel, 1280, 720, {theme="balatro_arcade",allow_exec=false})
  assert(hit_map(res_noexec.hitboxes).exec==nil, "allow_exec=false must hide exec button")
end

-- Fallback (unavailable) header pills
local unav_m8=V.model({phase="Playing",cards={},chips=0,requirement=300},nil,true,{status="unsupported",reason="No model"})
local unav_res=V.paint({box=function() end, text=function() end}, unav_m8, 1280, 720)
local uhm=hit_map(unav_res.hitboxes)
assert(uhm.detail and uhm.help and uhm.toggle and not uhm.exec and not uhm.theme)

-- Hover highlight changes exec button fill color
local cols_idle, cols_hov = {}, {}
V.paint({box=function(_,_,_,_,_,col) cols_idle[col]=true end, text=function() end}, m_play_c, 1280, 720, nil, nil)
V.paint({box=function(_,_,_,_,_,col) cols_hov[col]=true end, text=function() end}, m_play_c, 1280, 720, nil, "exec")
assert(cols_idle["#25855a"] and not cols_idle["#2fa872"], "expected idle exec color")
assert(cols_hov["#2fa872"], "expected hovered exec highlight color")

-- Strict bounds with Do Move (E) across all 3 themes & resolutions
for _,theme in ipairs(V.THEME_ORDER) do
  local cfg_m8={theme=theme,show_why=true,allow_exec=true,opacity=2}
  for _,wh in ipairs({{1024,640},{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
    local w,h=wh[1],wh[2]
    local max_y=0
    V.paint({box=function(x,y,a,b) if y+b>max_y then max_y=y+b end end, text=function() end}, m_play_e, w, h, cfg_m8, "exec")
    assert(max_y<=h*0.50+1, string.format("M8 playing bottom %g > 50%% of %d (%s)", max_y, h, theme))
    for _,sp in ipairs({shop_m8, blind_m8, pack_m8}) do
      local sx,sy=0,0
      V.paint({box=function(x,y,a,b) if x+a>sx then sx=x+a end; if y+b>sy then sy=y+b end end, text=function() end}, sp, w, h, cfg_m8, "exec")
      assert(sx<=w*0.35+1, string.format("M8 %s width %g > 35%% of %d (%s)", sp.mode, sx, w, theme))
      assert(sy<=h*0.35+1, string.format("M8 %s height %g > 35%% of %d (%s)", sp.mode, sy, h, theme))
    end
  end
end
print("M8 mouse-first hitboxes, exec_choice, Do Move (E), hover state & strict bounds: PASS")

-- M9: Cash Out panel, Autoplay speed normalization, active visual state, hitboxes & strict bounds
assert(#V.AUTOPLAY_SPEEDS==4 and V.AUTOPLAY_SPEEDS[1]==0.4 and V.AUTOPLAY_SPEEDS[2]==1.2 and V.AUTOPLAY_SPEEDS[3]==2.5 and V.AUTOPLAY_SPEEDS[4]==4.5)
assert(V.AUTOPLAY_LABELS[1]=="0.4s" and V.AUTOPLAY_LABELS[4]=="4.5s")
assert(V.AUTOPLAY_NAMES[2]=="Normal (1.2s)" and V.AUTOPLAY_NAMES[4]=="Think (4.5s)")
local default_cfg=dofile("mod/BalatroCoach/config.lua")
assert(default_cfg.autoplay_speed==2, "config.lua default autoplay_speed must be 2 (1.2s Normal)")
assert(default_cfg.theme=="balatro_arcade", "config.lua default theme must remain balatro_arcade")
assert(V.normalize_cfg({}).autoplay_speed==2 and V.normalize_cfg({}).autoplay_active==false)
assert(V.normalize_cfg({autoplay_speed=0}).autoplay_speed==2)
assert(V.normalize_cfg({autoplay_speed=9}).autoplay_speed==2)
assert(V.normalize_cfg({autoplay_speed=3,autoplay_active=true}).autoplay_speed==3)
assert(V.normalize_cfg({autoplay_speed=3,autoplay_active=true}).autoplay_active==true)

local co_idle=V.cash_out({autoplay_speed=2,autoplay_active=false})
assert(co_idle.mode=="cash_out" and co_idle.phase=="RoundEval" and co_idle.exec_choice and co_idle.exec_choice.action=="Cash Out")

local co_texts_idle, co_cols_idle = {}, {}
local co_res=V.paint({
  box=function(_,_,_,_,_,col) co_cols_idle[col]=true end,
  text=function(_,_,s) co_texts_idle[s]=true end
}, co_idle, 1280, 720, {theme="balatro_arcade",autoplay_speed=2,autoplay_active=false})
local chm=hit_map(co_res.hitboxes)
for _,id in ipairs({"auto","speed","help","toggle","exec"}) do
  assert(chm[id], "cash_out missing hitbox "..id)
  assert(V.hit_test(co_res.hitboxes, chm[id].x+chm[id].w/2, chm[id].y+chm[id].h/2)==id)
end
assert(co_texts_idle["ROUND CLEARED"] and co_texts_idle["Cash Out (E)"] and co_texts_idle["Auto"] and co_texts_idle["1.2s"])
assert(not co_cols_idle["#c97a16"], "idle cash_out must not use active amber highlight")

-- Active autoplay visual state on cash_out and policy panels
local co_texts_on, co_cols_on = {}, {}
V.paint({
  box=function(_,_,_,_,_,col) co_cols_on[col]=true end,
  text=function(_,_,s) co_texts_on[s]=true end
}, V.cash_out({autoplay_speed=1,autoplay_active=true}), 1280, 720, {theme="balatro_arcade",autoplay_speed=1,autoplay_active=true})
assert(co_texts_on["Pause"] and co_texts_on["0.4s"] and co_cols_on["#c97a16"], "expected active Pause + 0.4s + amber highlight on cash_out")

local pl_texts_on, pl_cols_on = {}, {}
V.paint({
  box=function(_,_,_,_,_,col) pl_cols_on[col]=true end,
  text=function(_,_,s) pl_texts_on[s]=true end
}, m_play_c, 1280, 720, {theme="balatro_arcade",autoplay_speed=4,autoplay_active=true})
assert(pl_texts_on["Pause (A)"] and pl_texts_on["4.5s"] and pl_cols_on["#c97a16"], "expected active Pause (A) + 4.5s + amber highlight on policy panel")

-- Strict bounds for Cash Out + active autoplay panels across 3 themes & 5 resolutions
for _,theme in ipairs(V.THEME_ORDER) do
  local cfg_m9={theme=theme,show_why=true,allow_exec=true,opacity=2,autoplay_speed=3,autoplay_active=true}
  for _,wh in ipairs({{1024,640},{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
    local w,h=wh[1],wh[2]
    for _,tp in ipairs({V.cash_out(cfg_m9), V.cue("RoundEval"), shop_m8, blind_m8, pack_m8}) do
      local sx,sy=0,0
      V.paint({
        box=function(x,y,a,b)
          assert(x>=0 and y>=0 and x+a<=w and y+b<=h, string.format("M9 topleft OOB (%s %dx%d)",theme,w,h))
          if x+a>sx then sx=x+a end
          if y+b>sy then sy=y+b end
        end,
        text=function(x,y,s,size,_,_,width)
          assert(x>=0 and y>=0 and x+width<=w and y+size<=h, string.format("M9 topleft text OOB (%s %dx%d): %s",theme,w,h,s))
        end
      }, tp, w, h, cfg_m9, "auto")
      assert(sx<=w*0.35+1, string.format("M9 %s width %g > 35%% of %d (%s)", tp.mode, sx, w, theme))
      assert(sy<=h*0.35+1, string.format("M9 %s height %g > 35%% of %d (%s)", tp.mode, sy, h, theme))
    end
    local py=0
    V.paint({
      box=function(x,y,a,b)
        assert(x>=0 and y>=0 and x+a<=w and y+b<=h, string.format("M9 playing OOB (%s %dx%d)",theme,w,h))
        if y+b>py then py=y+b end
      end,
      text=function(x,y,s,size,_,_,width)
        assert(x>=0 and y>=0 and x+width<=w and y+size<=h, string.format("M9 playing text OOB (%s %dx%d): %s",theme,w,h,s))
      end
    }, m_play_e, w, h, cfg_m9, "auto")
    assert(py<=h*0.50+1, string.format("M9 playing bottom %g > 50%% of %d (%s)", py, h, theme))
  end
end
print("M9 Cash Out panel, Autoplay speed/toggle hitboxes, active state & strict bounds: PASS")

-- M10: Option B Glanceable Action Pill (5 states, box() vector primitives, no %, hitboxes, non-vanishing, bounds)
local p_flush={chips=0,requirement=300,cards={
  {rank="Ace",suit="Hearts",visible=true},
  {rank="King",suit="Hearts",visible=true},
  {rank="Queen",suit="Hearts",visible=true},
  {rank="Jack",suit="Hearts",visible=true},
  {rank="9",suit="Hearts",visible=true},
}}
local m_flush=V.model(p_flush,best,false,{status="ok",scope="playing",choices={
  {action="Play",slots={1,2,3,4,5},policy_probability=0.91,preview={hand="Flush",luck_free_points=280}},
}})
local m_disc3=V.model(p_flush,best,false,{status="ok",scope="playing",choices={
  {action="Discard",slots={1,2,3},policy_probability=0.77},
}})
local m_skip_orb=V.model(p_bs,nil,false,{status="ok",scope="blind-select",choices={
  {action="Skip Blind",label="Skip for Orbital Tag",policy_probability=0.83},
}})
local m_take_merc=V.model(p_pk,nil,false,{status="ok",scope="pack",choices={
  {action="Pick Pack",label="Pick Mercury",policy_probability=0.79},
}})
assert(V.glance_action(m_flush)=="Play: Flush")
assert(V.glance_action(m_disc3)=="Discard 3")
assert(V.glance_action(sv_compact)=="Buy: Blueprint")
assert(V.glance_action(m_skip_orb)=="Skip: Orbital")
assert(V.glance_action(bsv_compact)=="Play Blind")
assert(V.glance_action(m_take_merc)=="Take: Mercury")
assert(V.glance_action(pkv_compact)=="Take: The Empress")
assert(V.glance_action(co_idle)=="Cash Out")
assert(V.glance_action(mv_compact)=="Use: The Empress")
assert(V.glance_action(sv_mid)=="Sell: Luchador")
assert(V.glance_action(V.model(p,best,false))=="Play: Pair")

local function render_cue(cue_model, cfg_opt, hover)
  local boxes, texts, cols = {}, {}, {}
  local res=V.paint({
    box=function(x,y,a,b,r,col)
      boxes[#boxes+1]={x=x,y=y,w=a,h=b,r=r,col=col}
      cols[col]=true
    end,
    text=function(_,_,s)
      texts[#texts+1]=s
      assert(not s:find("%%",1), "collapsed pill must never show % confidence: "..s)
      assert(s~="v", "collapsed pill must use vector dropdown caret, not ASCII 'v'")
      assert(not s:find("\226\151\143",1,true), "collapsed pill must not use Unicode circle glyph")
      assert(not s:find("\226\154\160",1,true), "collapsed pill must not use Unicode warning glyph")
      assert(not s:find("\226\150\190",1,true), "collapsed pill must not use Unicode triangle glyph")
    end,
  }, cue_model, 1024, 640, cfg_opt, hover)
  local tset={}
  for _,s in ipairs(texts) do tset[s]=true end
  return res, boxes, texts, tset, cols
end

-- Helper: verify stepped 7 -> 5 -> 3 -> 1 vector downward triangle caret in box() calls (at 1024x640, scale=1)
local function has_vector_caret(boxes)
  for i=1,#boxes-3 do
    local b1,b2,b3,b4=boxes[i],boxes[i+1],boxes[i+2],boxes[i+3]
    if math.abs(b1.w-7)<0.01 and math.abs(b2.w-5)<0.01 and math.abs(b3.w-3)<0.01 and math.abs(b4.w-1)<0.01
        and math.abs((b2.x-b1.x)-1)<0.01 and math.abs((b3.x-b2.x)-1)<0.01 and math.abs((b4.x-b3.x)-1)<0.01
        and b2.y>b1.y and b3.y>b2.y and b4.y>b3.y then
      return true
    end
  end
  return false
end

-- 1. Waiting / Idle: hollow vector ring + Coach (C) + vector caret + ?
local c_wait=V.cue("Playing")
assert(c_wait.status=="waiting")
local r_wait, b_wait, _, t_wait, col_wait = render_cue(c_wait, {theme="balatro_arcade"})
assert(t_wait["Coach (C)"] and not t_wait["v"] and t_wait["?"])
assert(has_vector_caret(b_wait), "waiting pill must render 7->5->3->1 stepped vector dropdown caret")
assert(col_wait["#7a9aa0"] and col_wait["#3c5a62"] and col_wait["#1d2f36"] and col_wait["#b7cfc5"], "waiting pill needs distinct border, raised bevel/face, and hollow ring")
assert(r_wait.panel_rect.w>=175 and r_wait.panel_rect.w<=210, "waiting pill width out of compact range: "..r_wait.panel_rect.w)
local hm_wait=hit_map(r_wait.hitboxes)
assert(hm_wait.toggle and hm_wait.help and not hm_wait.auto)

-- 2. Hint Ready: filled green/teal vector circle + concise 1-line move (no %) + vector caret + ?
local c_ready=V.cue("Playing",{panel=m_flush})
assert(c_ready.status=="ready" and c_ready.action=="Play: Flush")
local r_ready, b_ready, _, t_ready, col_ready = render_cue(c_ready, {theme="balatro_arcade"})
assert(t_ready["Play: Flush"] and not t_ready["v"] and t_ready["?"])
assert(has_vector_caret(b_ready), "ready pill must render 7->5->3->1 stepped vector dropdown caret")
assert(col_ready["#2e9968"] and col_ready["#7ee081"], "ready pill must draw filled green/teal vector circle")
assert(r_ready.panel_rect.w>=175 and r_ready.panel_rect.w<=210, "ready pill width out of compact range: "..r_ready.panel_rect.w)

-- Long action truncates cleanly and stays within 210px logical width
local c_long=V.cue("Shop",{action="Buy: Very Long Modded Legendary Joker Name 99%"})
local r_long, _, txt_long = render_cue(c_long, {theme="balatro_arcade"})
assert(r_long.panel_rect.w<=210, "long ready pill exceeded 210px logical width: "..r_long.panel_rect.w)
local saw_trunc=false
for _,s in ipairs(txt_long) do if s:find("%.%.%.$") then saw_trunc=true end end
assert(saw_trunc, "expected clean ellipsis truncation for long collapsed pill action")

-- 3. Thinking / Loading: 3-bar vector pulse (animates across time) + Coach · Thinking + vector caret + ? (never vanishes)
local c_think0=V.cue("Playing",{pending=true,now=0.0})
local c_think1=V.cue("Playing",{pending=true,now=0.2})
assert(c_think0.status=="thinking" and c_think1.status=="thinking")
local r_t0, b_t0, _, t_t0, col_t0 = render_cue(c_think0, {theme="balatro_arcade"})
local _, b_t1 = render_cue(c_think1, {theme="balatro_arcade"})
assert(t_t0["Coach - Thinking"] and not t_t0["v"] and t_t0["?"])
assert(has_vector_caret(b_t0), "thinking pill must render vector dropdown caret")
assert(col_t0["#009dff"] and col_t0["#f3b958"], "thinking pill must draw 3-bar pulse in play + accent colors")
assert(r_t0.panel_rect and r_t0.panel_rect.w>=175 and r_t0.panel_rect.w<=210)
-- Verify bar heights animate between frames
local pulse_diff=false
for i=1,math.min(#b_t0,#b_t1) do
  if b_t0[i].h~=b_t1[i].h then pulse_diff=true; break end
end
assert(pulse_diff, "expected 3-bar vector pulse heights to animate with now")

-- 4. Abstained / Engine Offline: coral square with '!' + non-vanishing in Shop/BlindSelect/Pack
local c_abs=V.cue("Shop",{abstained=true})
assert(c_abs.status=="abstained")
local r_abs, b_abs, _, t_abs, col_abs = render_cue(c_abs, {theme="balatro_arcade"})
assert(t_abs["!"] and t_abs["Coach - Abstained"] and not t_abs["v"] and t_abs["?"])
assert(has_vector_caret(b_abs), "abstained pill must render vector dropdown caret")
assert(col_abs["#fe5f55"], "abstained pill must use coral accent")
assert(r_abs.panel_rect and r_abs.panel_rect.w>=175 and r_abs.panel_rect.w<=210)

local c_off=V.cue("Pack",{offline=true})
assert(c_off.status=="offline")
local r_off, b_off, _, t_off, col_off = render_cue(c_off, {theme="balatro_arcade"})
assert(t_off["!"] and t_off["Engine offline"] and not t_off["v"] and t_off["?"])
assert(has_vector_caret(b_off), "offline pill must render vector dropdown caret")
assert(col_off["#fe5f55"], "offline pill must use coral accent")

-- 5. Auto Active: amber square with 'A' + Auto <speed> · <short move> + clickable inline pause ('||') + '?'
local c_auto=V.cue("Playing",{panel=m_flush,autoplay_active=true,autoplay_speed=2})
assert(c_auto.status=="auto")
local r_auto, b_auto, _, t_auto, col_auto = render_cue(c_auto, {theme="balatro_arcade",autoplay_active=true,autoplay_speed=2})
assert(t_auto["A"] and t_auto["||"] and not t_auto["v"] and t_auto["?"])
assert(has_vector_caret(b_auto), "auto pill must render vector dropdown caret")
assert(t_auto["Auto 1.2s - Play: Flush"], "expected 'Auto 1.2s - Play: Flush' in Auto Active pill")
assert(col_auto["#f3b958"] and col_auto["#c97a16"], "auto pill must use amber vector square + pause button")
assert(r_auto.panel_rect.w>=175 and r_auto.panel_rect.w<=210)
local hm_auto=hit_map(r_auto.hitboxes)
assert(hm_auto.toggle and hm_auto.auto and hm_auto.help, "auto pill must expose toggle, inline auto pause, and help hitboxes")
assert(V.hit_test(r_auto.hitboxes, hm_auto.auto.x+hm_auto.auto.w/2, hm_auto.auto.y+hm_auto.auto.h/2)=="auto")
assert(V.hit_test(r_auto.hitboxes, hm_auto.toggle.x+hm_auto.toggle.w/2, hm_auto.toggle.y+hm_auto.toggle.h/2)=="toggle")
assert(V.hit_test(r_auto.hitboxes, hm_auto.help.x+hm_auto.help.w/2, hm_auto.help.y+hm_auto.help.h/2)=="help")

-- Strict bounds across all 5 collapsed pill states, 3 themes, and 5 resolutions
local all_cues={
  V.cue("Playing"),
  V.cue("Playing",{panel=m_flush}),
  V.cue("Playing",{pending=true,now=0.35}),
  V.cue("Playing",{abstained=true}),
  V.cue("Playing",{offline=true}),
  V.cue("Playing",{panel=m_flush,autoplay_active=true,autoplay_speed=2}),
}
local topleft_cues={
  V.cue("Shop",{panel=sv_compact}),
  V.cue("Shop",{abstained=true}),
  V.cue("BlindSelect",{panel=m_skip_orb}),
  V.cue("Pack",{pending=true,now=0.1}),
  V.cue("Pack",{offline=true}),
  V.cue("RoundEval",{panel=co_idle,autoplay_active=true,autoplay_speed=1}),
}
for _,theme in ipairs(V.THEME_ORDER) do
  local cfg_c={theme=theme,opacity=2}
  for _,wh in ipairs({{320,200},{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
    local w,h=wh[1],wh[2]
    for _,cm in ipairs(all_cues) do
      local _,max_y=measure_bounds(cm, w, h)
      assert(max_y<=h*0.50+1, string.format("M10 playing cue %s bottom %g > 50%% of %d (%s)", cm.status, max_y, h, theme))
    end
  end
  for _,wh in ipairs({{1024,640},{1280,720},{1920,1080},{1728,1068},{2560,1080}}) do
    local w,h=wh[1],wh[2]
    for _,cm in ipairs(topleft_cues) do
      local sx,sy=0,0
      V.paint({
        box=function(x,y,a,b)
          assert(x>=0 and y>=0 and x+a<=w and y+b<=h)
          if x+a>sx then sx=x+a end
          if y+b>sy then sy=y+b end
        end,
        text=function(x,y,s,size,_,_,width)
          assert(x>=0 and y>=0 and x+width<=w and y+size<=h)
        end
      }, cm, w, h, cfg_c)
      assert(sx<=w*0.35+1, string.format("M10 %s cue width %g > 35%% of %d (%s)", cm.phase, sx, w, theme))
      assert(sy<=h*0.35+1, string.format("M10 %s cue height %g > 35%% of %d (%s)", cm.phase, sy, h, theme))
    end
  end
end
print("M10 Option B Glanceable Action Pill (5 states, vector shapes, no %, hitboxes, non-vanishing, bounds): PASS")

-- M11: Move Joker rendering in Playing mode + plain-English Pick % copy (no ML jargon)
local pol_move={status="ok",scope="playing",choices={
  {action="Move Joker",label="Move Blueprint -> #1",slot=2,from_index=2,to_index=1,policy_probability=0.81,why="Reorder joker to improve trigger order"},
  {action="Play",slots={1,2},policy_probability=0.19,preview={hand="Pair",luck_free_points=56}},
}}
local mv_joker=V.model(p,best,true,pol_move)
assert(mv_joker and mv_joker.mode=="policy" and mv_joker.alternatives[1].badge=="MOVE")
assert(mv_joker.alternatives[1].subtitle=="Slot #2 -> #1")
assert(V.glance_action(mv_joker)=="Move Blueprint -> #1")
local seen_joker={}
V.paint({box=function() end, text=function(_,_,s) seen_joker[#seen_joker+1]=s end}, mv_joker, 1280, 720)
local saw_plain_footer=false
for _,s in ipairs(seen_joker) do
  assert(not s:lower():find("policy preference",1,true), "ML jargon 'policy preference' must not appear in UI: "..s)
  if s=="Pick % = coach's pick strength, not win odds" then saw_plain_footer=true end
end
assert(saw_plain_footer, "expected plain-English Pick % footer in expanded Playing panel")
print("M11 Move Joker UI & plain-English Pick % copy: PASS")

-- M12: Pack target card pills, omit-empty-why strip, and 100% ASCII UI output
local p_pk_hand={
  schema="public-state/v4",
  phase="Pack",
  money=12,
  pack_choices_left=1,
  hand={
    {rank="Ace",suit="Spades",visible=true},
    {rank="King",suit="Diamonds",visible=true},
    {rank="9",suit="Clubs",visible=true},
  },
}
local pol_pk_targets={status="ok",scope="pack",choices={
  {action="Pick Pack",label="Pick The Empress",slot=1,target_slots={1,2},policy_probability=0.78,why="Makes AS, KD Mult cards"},
  {action="Pick Pack",label="Pick The Chariot",slot=2,target_slots={3},policy_probability=0.18,why="Makes 9C Steel (x1.5)"},
  {action="Skip Pack",label="Skip Pack",policy_probability=0.04,why=""},
}}
local pk_tgt=V.model(p_pk_hand,nil,true,pol_pk_targets)
assert(pk_tgt and pk_tgt.mode=="pack_policy" and pk_tgt.alternatives[1].cards and #pk_tgt.alternatives[1].cards==2)
assert(pk_tgt.alternatives[1].cards[1].rank=="A" and pk_tgt.alternatives[1].cards[1].suit=="S")
assert(pk_tgt.alternatives[1].cards[2].rank=="K" and pk_tgt.alternatives[1].cards[2].suit=="D")
local pk_texts={}
V.paint({box=function() end, text=function(_,_,s) pk_texts[#pk_texts+1]=s end}, pk_tgt, 1280, 720, {theme="balatro_arcade",show_why=true,allow_exec=true})
local saw_a, saw_k, saw_alt_9c = false, false, false
for _,s in ipairs(pk_texts) do
  if s=="A" then saw_a=true end
  if s=="K" then saw_k=true end
  if s:find("Pick The Chariot %(9C%)",1) then saw_alt_9c=true end
end
assert(saw_a and saw_k and saw_alt_9c, "expected target card pills and alt target label in pack_policy")

-- Empty why omits why strip cleanly and reduces panel height
local pol_shop_empty_why={status="ok",scope="shop",choices={
  {action="Buy",label="Buy Blueprint",cost=0,policy_probability=0.92,why=""},
}}
local pol_shop_with_why={status="ok",scope="shop",choices={
  {action="Buy",label="Buy Blueprint",cost=10,policy_probability=0.92,why="Keeps $2 interest"},
}}
local sv_no_why=V.model(p_shop,nil,false,pol_shop_empty_why)
local sv_yes_why=V.model(p_shop,nil,false,pol_shop_with_why)
assert(sv_no_why.alternatives[1].why==nil, "empty why must normalize to nil")
local _,_,h_no_why=measure_bounds(sv_no_why, 1280, 720)
local _,_,h_yes_why=measure_bounds(sv_yes_why, 1280, 720)
assert(h_no_why<h_yes_why, string.format("expected empty why panel height (%g) < with-why (%g)", h_no_why, h_yes_why))

-- Strict 100% ASCII check across all rendered panels & cues
local ascii_models={
  V.help({theme="balatro_arcade"}),
  V.cue("Playing",{pending=true,now=0.1}),
  V.cue("Shop",{abstained=true}),
  V.cue("Playing",{panel=m_flush,autoplay_active=true,autoplay_speed=2}),
  pk_tgt, sv_no_why, sv_yes_why, m_play_e, co_idle,
}
for _,m in ipairs(ascii_models) do
  V.paint({
    box=function() end,
    text=function(_,_,s)
      for i=1,#s do
        assert(s:byte(i)<128, string.format("non-ASCII byte %d in painted text: %q", s:byte(i), s))
      end
    end,
  }, m, 1280, 720, {theme="balatro_arcade",show_why=true,allow_exec=true,autoplay_active=true,autoplay_speed=2})
end
print("M12 pack target pills, omit-empty-why & 100% ASCII UI: PASS")
