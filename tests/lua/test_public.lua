local P=dofile("mod/BalatroCoach/public.lua")
local S=dofile("mod/BalatroCoach/score.lua")
local function plain(r,s) return {facing="front",base={value=r,suit=s},config={center={key="c_base"}},ability={bonus=0,perma_bonus=0}} end
local g={STATE=1,STATES={SELECTING_HAND=1},GAME={
  round=2, stake=1, hands_played=3, unused_discards=2, skips=0,
  last_hand_played="Pair",
  consumeable_usage_total={tarot=0,planet=0,spectral=0},
  round_resets={ante=1, blind_states={Small="Defeated",Big="Current",Boss="Upcoming"}},
  chips=120,
  blind={chips=450, triggered=false, config={blind={key="bl_big"}}},
  current_round={hands_left=3,discards_left=2,hands_played=1,discards_used=2},
  dollars=9,
  selected_back={effect={center={key="b_red"}}},
  hands={
    ["High Card"]={chips=5,mult=1,played=0,played_this_round=0},
    ["Pair"]={chips=10,mult=2,played=3,played_this_round=1},
    ["Two Pair"]={chips=20,mult=2,played=0,played_this_round=0},
    ["Three of a Kind"]={chips=30,mult=3,played=0,played_this_round=0},
    ["Straight"]={chips=30,mult=4,played=0,played_this_round=0},
    ["Flush"]={chips=35,mult=4,played=0,played_this_round=0},
    ["Full House"]={chips=40,mult=4,played=0,played_this_round=0},
    ["Four of a Kind"]={chips=60,mult=7,played=0,played_this_round=0},
    ["Straight Flush"]={chips=100,mult=8,played=0,played_this_round=0},
  }},
  hand={cards={plain("5","Spades"),plain("5","Hearts"),plain("5","Clubs"),plain("Ace","Hearts")},config={card_limit=8}},
  discard={cards={plain("2","Clubs"),{facing="back",base={value="9",suit="Spades"},config={center={key="c_base"}},ability={bonus=0,perma_bonus=0,wheel_flipped=true}}}},
  deck={cards={plain("3","Diamonds")}},
  jokers={cards={},config={card_limit=5}}}
local p=P.snapshot(g)
assert(p.schema=="public-state/v4")
assert(p.round==2 and p.chips==120 and p.requirement==450 and p.blind=="bl_big")
assert(p.blind_states[1]=="Defeated" and p.blind_states[2]=="Current" and p.blind_states[3]=="Upcoming")
assert(p.hands_played_total==3 and p.unused_discards==2 and p.skips==0 and p.last_hand_played=="Pair")
assert(p.levels["Pair"].played==3 and p.levels["Pair"].played_this_round==1 and p.levels["Pair"].level==1)
assert(p.most_played=="Pair")
assert(p.tarot_used==0 and p.planets_used==0 and p.spectral_used==0 and p.blind_triggered==false and p.blind_disabled==false)
assert(#p.discarded==2 and p.discarded[1].hidden==false and p.discarded[1].rank=="2" and p.discarded[1].suit=="Clubs")
-- Hidden/flipped discarded card must NOT leak rank or suit
assert(p.discarded[2].hidden==true and p.discarded[2].rank==nil and p.discarded[2].suit==nil)
assert(p.deck_count==1 and #p.deck_cards==1 and p.deck_cards[1].rank=="3" and p.deck_cards[1].suit=="Diamonds")
assert(S.best(p).score==135)
assert(S.best(p).hand=="Three of a Kind")

-- Verify Joker, card modifier, voucher, tag, consumable, and canonical deck_cards sorting
g.jokers.cards={{config={center={key="j_joker"}},edition={holo=true},sell_cost=2,debuff=false,pinned=false,ability={mult=4,eternal=true,perishable=false,rental=false}}}
g.consumeables={cards={{config={center={key="c_mercury"}},edition={negative=true},sell_cost=1}},config={card_limit=2}}
g.GAME.used_vouchers={v_grabber=true}
g.GAME.tags={{key="tag_double"}}
g.deck.cards={plain("Ace","Spades"), plain("2","Clubs")}
local p2=P.snapshot(g)
assert(p2.joker_count==1 and #p2.jokers==1 and p2.jokers[1].key=="j_joker" and p2.jokers[1].edition=="e_holo" and p2.jokers[1].eternal==true and p2.jokers[1].sell_value==2)
assert(p2.consumable_count==1 and p2.consumables[1].key=="c_mercury" and p2.consumables[1].edition=="e_negative")
assert(p2.voucher_count==1 and p2.vouchers[1]=="v_grabber")
assert(p2.tag_count==1 and p2.tags[1]=="tag_double")
-- deck_cards must be canonically sorted (Clubs before Spades) so draw order never leaks
assert(#p2.deck_cards==2 and p2.deck_cards[1].suit=="Clubs" and p2.deck_cards[2].suit=="Spades")
g.jokers.cards={}; g.consumeables=nil; g.GAME.used_vouchers=nil; g.GAME.tags=nil; g.deck.cards={plain("3","Diamonds")}
g.hand.cards[4].facing="back"; p=P.snapshot(g)
assert(not p.cards[4].visible and not p.cards[4].rank and not S.best(p))
g.hand.cards[4].facing="front"; g.hand.cards[4].ability.perma_bonus=10
assert(not S.best(P.snapshot(g)))
g.hand.cards[4].ability.perma_bonus=0
g.GAME.selected_back.effect.center.key="b_plasma"; assert(not S.best(P.snapshot(g)))
g.STATE=2; assert(not P.snapshot(g))

-- Verify Shop phase snapshot (G.STATES.SHOP)
g.STATES.SHOP = 5
g.STATE = 5
g.GAME.round_resets.blind_states = {Small="Defeated", Big="Select", Boss="Upcoming"}
g.GAME.current_round.reroll_cost = 5
g.GAME.current_round.free_rerolls = 1
g.GAME.current_round.voucher = "v_grabber"
g.shop_jokers = {cards={
  {config={center={key="j_joker",set="Joker"}}, cost=4, edition={foil=true}, ability={eternal=false,perishable=false,rental=false}},
  {config={center={key="m_lucky",set="Enhanced"}}, cost=1, base={value="Ace",suit="Spades",id=14}, ability={}},
}}
g.shop_vouchers = {cards={{config={center={key="v_grabber",set="Voucher"}}, cost=10}}}
g.shop_booster = {cards={{config={center={key="p_buffoon_normal_1",set="Booster"}}, cost=4, ability={couponed=false}}}}
g.deck.cards = {plain("King","Hearts"), plain("2","Clubs")}
local ps = P.snapshot(g)
assert(ps and ps.schema=="public-state/v4" and ps.phase=="Shop")
assert(ps.reroll_cost==5 and ps.free_rerolls==1 and ps.current_voucher=="v_grabber")
assert(#ps.shop_cards==2 and ps.shop_cards[1].key=="j_joker" and ps.shop_cards[1].cost==4 and ps.shop_cards[1].edition=="e_foil")
assert(ps.shop_cards[2].key=="m_lucky" and ps.shop_cards[2].rank=="Ace" and ps.shop_cards[2].suit=="Spades" and ps.shop_cards[2].id==14)
assert(#ps.shop_vouchers==1 and ps.shop_vouchers[1].key=="v_grabber" and ps.shop_vouchers[1].cost==10)
assert(#ps.shop_boosters==1 and ps.shop_boosters[1].key=="p_buffoon_normal_1" and ps.shop_boosters[1].cost==4)
assert(#ps.deck_cards==2 and ps.deck_cards[1].suit=="Clubs" and ps.deck_cards[2].suit=="Hearts")

-- Verify BlindSelect phase snapshot (G.STATES.BLIND_SELECT)
g.STATES.BLIND_SELECT = 7
g.STATE = 7
g.GAME.round_resets.blind_choices = {Boss="bl_hook"}
g.GAME.round_resets.blind_tags = {Small="tag_rare", Big="tag_double"}
g.P_CENTERS = {}
local pbs = P.snapshot(g)
assert(pbs and pbs.schema=="public-state/v4" and pbs.phase=="BlindSelect")
assert(pbs.blind_states[1]=="Defeated" and pbs.blind_states[2]=="Select" and pbs.blind_states[3]=="Upcoming")
assert(pbs.opening and pbs.opening.boss and pbs.opening.small_tag and pbs.opening.big_tag)

-- Verify Orbital Tag extraction from orbital_choices and blind_select_opts fallback
g.GAME.round_resets.ante = 2
g.GAME.round_resets.blind_tags = {Small="tag_orbital", Big="tag_orbital"}
g.GAME.orbital_choices = {[2] = {Small="Flush"}}
g.blind_select_opts = {big = {tag = {ability = {orbital_hand = "Full House"}}}}
local pbs_orb = P.snapshot(g)
assert(pbs_orb and pbs_orb.opening.small_tag=="tag_orbital" and pbs_orb.opening.big_tag=="tag_orbital")
assert(pbs_orb.opening.orbital_small=="Flush" and pbs_orb.opening.orbital_big=="Full House")
g.blind_select_opts = nil
g.GAME.orbital_choices = nil
g.GAME.round_resets.ante = 1
g.GAME.round_resets.blind_tags = {Small="tag_rare", Big="tag_double"}

-- Verify Booster Pack phase snapshots (TAROT_PACK, BUFFOON_PACK, STANDARD_PACK, SMODS_BOOSTER_OPENED)
g.STATES.TAROT_PACK = 999
g.STATES.PLANET_PACK = 15
g.STATES.SPECTRAL_PACK = 17
g.STATES.STANDARD_PACK = 18
g.STATES.BUFFOON_PACK = 19
g.STATES.SMODS_BOOSTER_OPENED = 31

-- Arcana pack opened from Shop with dealt hand cards
g.STATE = g.STATES.TAROT_PACK
g.GAME.PACK_INTERRUPT = g.STATES.SHOP
g.GAME.pack_choices = 1
g.opened_booster = {config={center={key="p_arcana_normal_1"}}}
g.pack_cards = {cards={
  {config={center={key="c_hermit",set="Tarot"}}, ability={}},
  {config={center={key="c_empress",set="Tarot"}}, ability={}},
}}
g.hand.cards = {plain("Ace","Spades"), plain("King","Diamonds")}
local pp_arc = P.snapshot(g)
assert(pp_arc and pp_arc.schema=="public-state/v4" and pp_arc.phase=="Pack")
assert(pp_arc.pack_key=="p_arcana_normal_1" and pp_arc.pack_choices_left==1 and pp_arc.in_shop==true)
assert(#pp_arc.pack_cards==2 and pp_arc.pack_cards[1].key=="c_hermit" and pp_arc.pack_cards[2].key=="c_empress")
assert(#pp_arc.hand==2 and pp_arc.hand[1].rank=="Ace" and pp_arc.hand[2].rank=="King")
assert(#pp_arc.shop_cards==2)

-- Transient empty hand during Arcana animation returns nil
g.hand.cards = {}
assert(P.snapshot(g) == nil)

-- Standard pack opened via SMODS_BOOSTER_OPENED with seal + enhancement
g.STATE = g.STATES.SMODS_BOOSTER_OPENED
g.GAME.PACK_INTERRUPT = g.STATES.BLIND_SELECT
g.shop_jokers = nil; g.shop_vouchers = nil; g.shop_booster = nil
g.opened_booster = {config={center={key="p_standard_normal_2"}}}
g.pack_cards = {cards={
  {config={center={key="m_glass",set="Enhanced"}}, edition={holo=true}, seal="Red", base={value="Queen",suit="Hearts",id=12}, ability={}},
}}
local pp_std = P.snapshot(g)
assert(pp_std and pp_std.phase=="Pack" and pp_std.pack_key=="p_standard_normal_2" and pp_std.in_shop==false)
assert(#pp_std.pack_cards==1 and pp_std.pack_cards[1].key=="m_glass" and pp_std.pack_cards[1].seal=="Red" and pp_std.pack_cards[1].edition=="e_holo" and pp_std.pack_cards[1].id==12)
assert(#pp_std.hand==0)

-- Phase 1: j_caino caino_xmult extraction + shop playing card seal (v_illusion)
g.STATE = g.STATES.SHOP
g.jokers.cards = {
  { config = { center = { key = "j_caino" } }, ability = { x_mult = 1, caino_xmult = 4 } },
}
g.shop_jokers = { cards = {
  { config = { center = { key = "m_gold", set = "Enhanced" } }, cost = 1, seal = "Gold", base = { value = "Ace", suit = "Spades", id = 14 }, ability = {} },
} }
g.shop_vouchers = { cards = {} }
g.shop_booster = { cards = {} }
local pp_caino = P.snapshot(g)
assert(pp_caino and pp_caino.phase == "Shop")
assert(pp_caino.jokers[1].key == "j_caino" and pp_caino.jokers[1].x_mult == 4, "j_caino must extract caino_xmult")
assert(pp_caino.shop_cards[1].key == "m_gold" and pp_caino.shop_cards[1].seal == "Gold", "shop playing card must include seal")

print("public snapshots (Playing + Shop + BlindSelect + Pack) and conservative base score: PASS")
