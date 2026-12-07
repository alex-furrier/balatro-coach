-- Small transparent fallback, NOT the trained model. Only current plain-card Small/Big blind.
local M={}
local rank={Ace=14,King=13,Queen=12,Jack=11}
local function points(r) return r==14 and 11 or math.min(r,10) end
function M.best(p)
  if p.deck~="b_red" or p.joker_count~=0 or (p.blind~="bl_small" and p.blind~="bl_big") then return nil end
  local n=#p.cards
  if n<1 or n>10 then return nil end
  local seen={}
  for _,c in ipairs(p.cards) do
    if not c.visible or not c.plain or c.debuffed or not (rank[c.rank] or tonumber(c.rank)) or not c.suit then return nil end
    local key=c.rank.."/"..c.suit
    if seen[key] then return nil end; seen[key]=true
  end
  local best=nil
  local function examine(ids)
    local byrank,distinct,ranks,same={}, {}, {},true
    local suit=p.cards[ids[1]].suit
    for _,i in ipairs(ids) do
      local c=p.cards[i]; local r=rank[c.rank] or tonumber(c.rank)
      ranks[#ranks+1]=r
      byrank[r]=(byrank[r] or 0)+1
      same=same and c.suit==suit
    end
    for r in pairs(byrank) do distinct[#distinct+1]=r end
    table.sort(distinct)
    local groups={}; for r,c in pairs(byrank) do groups[#groups+1]={r=r,n=c} end
    table.sort(groups,function(a,b) if a.n~=b.n then return a.n>b.n else return a.r>b.r end end)
    local g,h=groups[1],groups[2]
    if g.n==5 then return end  -- unsupported duplicate-deck special hand
    local straight=#distinct==5 and (distinct[5]-distinct[1]==4 or
        (distinct[1]==2 and distinct[4]==5 and distinct[5]==14))
    local flush=#ids==5 and same
    local name,include
    if straight and flush then name="Straight Flush"; include=function() return true end
    elseif g.n==4 then name="Four of a Kind"; include=function(r) return r==g.r end
    elseif g.n==3 and h and h.n==2 then name="Full House"; include=function() return true end
    elseif flush then
      if g.n>1 then return end -- exclude Flush House and other duplicate-card special cases
      name="Flush"; include=function() return true end
    elseif straight then name="Straight"; include=function() return true end
    elseif g.n==3 then name="Three of a Kind"; include=function(r) return r==g.r end
    elseif g.n==2 and h and h.n==2 then name="Two Pair"; include=function(r) return r==g.r or r==h.r end
    elseif g.n==2 then name="Pair"; include=function(r) return r==g.r end
    else name="High Card"; include=function(r) return r==g.r end end
    local level=p.levels[name]; if not level then return end
    local chips=level.chips
    for _,r in ipairs(ranks) do if include(r) then chips=chips+points(r) end end
    local score=math.floor(chips*level.mult)
    if not best or score>best.score or (score==best.score and #ids<#best.slots) then
      best={hand=name,score=score,slots={}}
      for _,i in ipairs(ids) do best.slots[#best.slots+1]=i end
    end
  end
  local ids={}
  local function enumerate(i)
    if #ids>0 then examine(ids) end
    if #ids==5 then return end
    for j=i,n do ids[#ids+1]=j; enumerate(j+1); ids[#ids]=nil end
  end
  enumerate(1)
  return best
end
return M
