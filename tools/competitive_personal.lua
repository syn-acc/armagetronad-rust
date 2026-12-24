-- Native personal pages from competitive-client 8a573fb0, GPL-2.0-or-later.
-- Only public statistics and the browser-approved, read-only account endpoint.
local HUB = "https://retrocyclesleague.com"
local modes, mode_labels = {"tst", "sumobar", "fortress"}, {"team sumo", "sumobar", "fortress"}
local tiers = {bronze="#CC8033",silver="#BFC7D4",gold="#FFD61F",platinum="#00D4FF",diamond="#B8F2FF",amethyst="#9966CC",master="#FF3D6E",grandmaster="#E8FF47",legend="#FF9400"}
local green, red, grey, white, accent = "#4FE89C", "#FF5470", "#8596A6", "#E8F0F5", "#E3FF38"
local service = {board={players={},total=0},profile=nil,public=nil,boards={},message="",connected=false,connecting=false,loading=false,board_error="",public_error="",generation=0,next_poll=0,next_profile=0}
local token, request_id, request_secret = nil, nil, nil
local public_slug, viewed_slug, selected_mode, history_page, board_page, search = "", "", 1, 0, 0, ""
local old_load_personal, old_tick_personal, old_menu_personal = on_load, on_tick, on_menu
local previous_page = ""

local function encode(s) return (s:gsub("[^%w%-%._~]", function(c) return string.format("%%%02X", c:byte()) end)) end
local function number(s)
  local n = tonumber(s)
  assert(n and n == n and math.abs(n) <= 1e12, "invalid number")
  return n
end
local function optional(s) if s and s ~= "" then number(s) end end
local function bounded(s,lo,hi) local n=number(s) assert(n==math.floor(n) and n>=lo and n<=hi,"invalid bounds") return n end
local function is_mode(s) return s=="tst" or s=="sumobar" or s=="fortress" end
local function hex_value(s,n) return type(s)=="string" and #s==n and not s:find("[^0-9a-f]") end
local function wire(body)
  assert(#body <= 131072 and body:sub(1,8)=="RCLHUB1\n", "unsupported response")
  local rows={}
  for line in (body:sub(9).."\n"):gmatch("([^\n]*)\n") do
    if line~="" then
      assert(#rows<256 and #line<=16384,"response too large")
      local row={}
      for field in (line.."\t"):gmatch("([^\t]*)\t") do
        assert(not field:gsub("%%[0-9A-Fa-f][0-9A-Fa-f]",""):find("%%"),"invalid encoding")
        field=field:gsub("%%(%x%x)",function(h) return string.char(tonumber(h,16)) end)
        assert(#field<=2048 and not field:find("[%z\1-\31\127]"),"invalid field")
        row[#row+1]=field assert(#row<=12,"too many fields")
      end
      rows[#rows+1]=row
    end
  end
  return rows
end
local function series(s, positive)
  local out={} if s=="" then return out end
  assert(s:sub(-1)~="," and s:sub(1,1)~="," and not s:find(",,"),"invalid series")
  for v in s:gmatch("[^,]+") do local n=number(v) assert(#out<12 and (not positive or n>=0 and n==math.floor(n)),"invalid series") out[#out+1]=n end
  return out
end
local function stats_row(r,s)
  if r[1]=="stats" and #r==10 then
    for i=5,9 do optional(r[i]) end
    assert(#r[4]<=8 and not r[4]:find("[^A-Z%-]"),"invalid flag")
    s.tier,s.flag,s.kd,s.winRate,s.wins,s.losses,s.net,s.last=r[3],r[4],r[5],r[6],r[7],r[8],r[9],r[10]
  elseif r[1]=="form" and #r==3 then s.form=series(r[3])
  elseif r[1]=="places" and #r==3 then s.places=series(r[3],true)
  elseif r[1]=="extra" and #r==4 then optional(r[4]) s.peak,s.career=r[3],r[4]
  else return false end
  return true
end
local function board_data(rows)
  local first=rows[1] assert(first and #first==5 and first[1]=="board" and is_mode(first[2]),"invalid board")
  local b={mode=first[2],page=bounded(first[3],0,500),total=bounded(first[4],0,100000),year=bounded(first[5],2000,2200),players={}}
  for i=2,#rows do
    local r=rows[i]
    if r[1]=="player" then
      assert(#r==7 and #b.players<10 and #r[4]>0 and #r[4]<=512,"invalid player")
      optional(r[2]) optional(r[6]) optional(r[7])
      b.players[#b.players+1]={position=r[2],name=r[3],slug=r[4],rank=r[5],rating=r[6],matches=r[7],stats={}}
    else
      local found
      for j=#b.players,1,-1 do if b.players[j].slug==r[2] then found=b.players[j] break end end
      assert(found and stats_row(r,found.stats),"invalid player detail")
    end
  end
  return b
end
local function profile_data(rows)
  local p={ratings={},history={},stats={},matches={},honours={},honourCount=0}
  for _,r in ipairs(rows) do
    local tag=r[1]
    if tag=="identity" and #r==3 and not p.name and r[2]~="" and r[3]~="" and #r[3]<=512 then p.name,p.slug=r[2],r[3]
    elseif tag=="rating" and is_mode(r[2]) and not p.ratings[r[2]] then
      assert(#r==3 and r[3]=="unavailable" or #r==9 and r[3]=="ready","invalid rating")
      optional(r[5]) optional(r[7]) optional(r[8])
      p.ratings[r[2]]={state=r[3],label=r[4],rating=r[5],unit=r[6],position=r[7],matches=r[8],tier=r[9]}
    elseif tag=="history" and #r==3 and is_mode(r[2]) and not p.history[r[2]] then
      assert(r[3]=="ready" or r[3]=="unavailable" or r[3]=="unsupported","invalid history") p.history[r[2]]=r[3]
    elseif tag=="match" and #r==9 and is_mode(r[2]) and #p.matches<36 then
      for i=5,7 do optional(r[i]) end
      p.matches[#p.matches+1]={mode=r[2],id=r[3],date=r[4],place=r[5],score=r[6],delta=r[7],server=r[8],rank=r[9]}
    elseif tag=="identity_extra" and #r==3 and not p.year then
      assert(#r[2]<=8 and not r[2]:find("[^A-Z%-]"),"invalid flag") p.flag,p.year=r[2],bounded(r[3],2000,2200)
    elseif tag=="honours" and #r==3 and not p.honoursState then
      assert(r[2]=="ready" or r[2]=="unavailable","invalid honours") p.honoursState,p.honourCount=r[2],r[3]=="" and 0 or bounded(r[3],0,100000)
    elseif tag=="honour" and (#r==4 or #r==5) and #p.honours<60 then p.honours[#p.honours+1]={title=r[2],date=r[3],team=r[4],series=r[5] or "custom"}
    else
      assert(is_mode(r[2]),"invalid mode") p.stats[r[2]]=p.stats[r[2]] or {}
      assert(stats_row(r,p.stats[r[2]]),"invalid profile detail")
    end
  end
  assert(p.name,"missing identity")
  for _,m in ipairs(modes) do assert(p.ratings[m] and p.history[m],"incomplete profile") end
  return p
end
-- Convert only a display copy to the engine's Latin-1 font. Keep canonical UTF-8
-- bytes for URLs and identity matching; do not let server text inject colours.
local function display(s)
  return (tostring(s or ""):gsub("0x%x%x%x%x%x%x",""):gsub("[\194-\244][\128-\191]*",function(c)
    if #c==2 then local n=(c:byte(1)-192)*64+c:byte(2)-128 if n<=255 then return string.char(n) end end
    return "?"
  end))
end
local function request_board()
  local m,page,q=modes[selected_mode],board_page,search
  service.board_loading=true service.board_error=""
  web.get(HUB.."/api/client/v2/leaderboard?mode="..m.."&page="..page.."&q="..encode(q),function(status,body)
    if m~=modes[selected_mode] or page~=board_page or q~=search then return end
    local ok,b=pcall(function() assert(status==200) return board_data(wire(body)) end)
    service.board_loading=false
    if ok and b.mode==m and b.page==page then service.board=b service.board_error="" service.board_retry=nil
    else service.board_error="leaderboard temporarily unavailable; retrying shortly." service.board_retry=draw.time()+15 end
    menu.refresh()
  end)
end
local function request_profile(slug)
  if slug~="" then service.public_loading=true service.public_error="" else service.loading=true service.next_profile=draw.time()+60 end
  local generation=service.generation
  web.get(HUB..(slug=="" and "/api/client/v2/account" or "/api/client/v2/player?slug="..encode(slug)),function(status,body)
    if slug=="" and generation~=service.generation or slug~="" and slug~=public_slug then return end
    local ok,p=pcall(function() assert(status==200) return profile_data(wire(body)) end)
    if slug=="" then
      service.loading=false
      if status==401 then token=nil credentials.remove("account") service.profile=nil service.connected=false service.message="sign in again to reconnect your profile."
      elseif ok then service.profile=p service.connected=true service.message=service.session_only and "connected for this session; Windows could not save sign-in." or ""
      else service.message=service.connected and "showing your last update; RCL is temporarily unavailable." or "profile temporarily unavailable. choose refresh to retry." end
    else service.public_loading=false if ok then service.public=p service.public_error="" else service.public_error="player profile temporarily unavailable. choose refresh to retry." end end
    menu.refresh()
  end,slug=="" and token or nil)
end
local function cancel()
  service.generation=service.generation+1 service.connecting=false service.code=nil service.message="" request_id,request_secret=nil,nil menu.refresh()
end
local function sign_out()
  local previous=token token=nil service.connected=false service.profile=nil service.loading=false
  local cleared=credentials.remove("account") cancel()
  service.message=cleared and "signed out" or "Windows could not clear saved sign-in; revoke connections on the website."
  if previous then web.delete(HUB.."/api/client/v1/account",function(status) if status~=200 then service.message="signed out here; revoke other connections on the website." end end,previous) end
end
local function sign_in()
  if service.connecting then return end
  cancel() token=nil credentials.remove("account") service.connecting=true service.loading=false service.code="opening..."
  local generation=service.generation
  web.form(HUB.."/api/client/v1/connect",{action="start"},function(status,body)
    if generation~=service.generation then return end
    if game.time() or menu.current().id~="plugin:modern-ui:profile" then cancel() return end
    local ok,r=pcall(function()
      assert(status==200) local rows=wire(body) local r=rows[1]
      assert(#rows==1 and #r==4 and r[1]=="connect" and hex_value(r[2],32) and hex_value(r[3],64) and r[4]==r[2]:sub(1,8):upper()) return r
    end)
    if not ok then cancel() service.message="could not connect to RCL. please try again." return end
    request_id,request_secret,service.code=r[2],r[3],r[4]
    service.deadline,service.next_poll=draw.time()+600,draw.time()+3
    service.message="confirm this code in your browser"
    web.open(HUB.."/client/connect?request="..request_id)
    menu.refresh()
  end)
end
function on_load()
  if old_load_personal then old_load_personal() end
  local saved=credentials.get("account") if saved and hex_value(saved,64) then token=saved end
end
function on_tick()
  if old_tick_personal then old_tick_personal() end
  local page=menu.current().id
  if service.connecting and (game.time() or page~="plugin:modern-ui:profile") then cancel() end
  if game.time() or page=="" then return end
  local now=draw.time()
  if service.connecting and request_id and now>=service.deadline then cancel() service.message="sign-in expired. please try again." end
  if service.connecting and request_id and now>=service.next_poll and not service.polling then
    service.next_poll=now+3 service.polling=true local generation=service.generation
    web.form(HUB.."/api/client/v1/connect",{action="poll",id=request_id,secret=request_secret},function(status,body)
      service.polling=false if generation~=service.generation then return end
      if game.time() or menu.current().id~="plugin:modern-ui:profile" then cancel() return end
      local ok,r=pcall(function() assert(status==200) local rows=wire(body) assert(#rows==1 and #rows[1]==2) return rows[1] end)
      if ok and r[1]=="session" and hex_value(r[2],64) then
        token=r[2] service.session_only=not credentials.put("account",token) service.connecting=false request_id,request_secret=nil,nil service.code=nil service.next_profile=0 request_profile("")
      elseif ok and r[1]=="state" and r[2]=="expired" then cancel() service.message="sign-in expired. please try again."
      elseif not (ok and r[1]=="state" and r[2]=="pending") then service.message="waiting for RCL; you can retry or cancel sign-in." end
      menu.refresh()
    end)
  end
  if token and not service.loading and now>=service.next_profile then request_profile("") end
  if service.board_retry and now>=service.board_retry and menu.current().id:match(":board_") then service.board_retry=nil request_board() end
end

local rendering, button_index, focus, cw, ch, scale, sx, sy, small_font
local function setup(render)
  rendering,button_index,focus=render,0,menu.current().selected
  cw,ch,scale=draw.width(),1080,draw.scale()
  small_font=menu.preset("font")=="small"
  sx,sy=math.min(1,1200/(.87*cw*scale)),math.min(1,840/(ch*scale))
end
local function x(v) return (v*sx+1)*cw/2 end
local function y(v) return (1-v*sy)*ch/2 end
local function text_size(h)
  local px=h>=.075 and 26 or h>=.050 and 18 or h>=.042 and 14 or h>=.035 and 13 or 11
  local responsive=math.max(.85,math.min(1,ch*scale/840))*(small_font and .9 or 1)
  return math.max(11,px*responsive)/(.8*scale)
end
local function ink(xx,yy,h,s,width,col)
  if not rendering then return end
  s=display(s) local size=text_size(h) local room=width*sx*cw/2
  size=size*math.min(1,room/math.max(1,draw.text_width(s,size)))
  draw.text(x(xx),y(yy)-size*.5,s,size,col or white)
end
local function fill(l,b,r,t,col,alpha)
  if rendering then draw.rect(x(l),y(t),x(r)-x(l),y(b)-y(t),col,alpha or 1) end
end
local function panel(l,b,r,t,on)
  fill(l,b,r,t,on and accent or "#383F47",on and .55 or .30)
  fill(l+2/(cw*scale*sx),b+2/(ch*scale*sy),r-2/(cw*scale*sx),t-2/(ch*scale*sy),"#0E1013")
end
local function hit(l,b,r,t,label,fn)
  button_index=button_index+1
  if rendering then menu.region(button_index,x(l),y(t),x(r)-x(l),y(b)-y(t)) else menu.button(label,fn) end
  return focus==button_index
end
local function button(xx,yy,width,label,fn,primary)
  local half=30/(ch*scale*sy) local inset=20/(cw*scale*sx)
  width=math.min(width,draw.text_width(display(label),text_size(.039))*2/(cw*sx)+2*inset)
  local on=hit(xx,yy-half,xx+width,yy+half,label,fn)
  if on or primary then panel(xx,yy-half,xx+width,yy+half,on) end
  ink(xx+inset,yy,.039,label,width-2*inset,(on or primary) and accent or grey)
end
local function heading(title,sub)
  ink(-.87,.84,.085,title,1.48) ink(-.87,.73,.038,sub,1.70,grey) fill(-.87,.67,.87,.67+2/(ch*scale),grey,.25)
end
local function section(xx,yy,title,width) ink(xx,yy,.034,title,width,grey) fill(xx,yy-.04,xx+width,yy-.04+2/(ch*scale),grey,.18) end
local function fmt(raw,decimals,suffix) if not raw or raw=="" then return "--" end return string.format("%."..(decimals or 0).."f",tonumber(raw) or 0)..(suffix or "") end
local function signed(raw) local n=tonumber(raw) or 0 return (n>0 and "+" or "")..fmt(n) end
local function delta(n) n=tonumber(n) or 0 return n>0 and green or n<0 and red or grey end
local function art(path,xx,yy,pixels,aspect,col)
  if rendering then local h=pixels/scale local w=h*(aspect or 1) draw.image("images/"..path..".png",x(xx)-w/2,y(yy)-h/2,w,h,1,col or "#FFFFFF") end
end
local function rank(tier,xx,yy,pixels)
  if not tiers[tier] then return end
  local offset=tier=="master" and 11.5 or tier=="grandmaster" and -1.5 or tier=="legend" and 0 or -15
  art(tier,xx,yy-offset/256*(2*pixels/(ch*scale*sy)),pixels)
end
local function flag(code,xx,yy,pixels)
  if code and code~="" and FLAG_FILES[code] then art("flags/"..code,xx+pixels*1.5/(cw*scale*sx),yy,pixels,1.5) end
end
local function medal(series,xx,yy,pixels) art("medals/"..(MEDAL_FILES[series] and series or "custom"),xx,yy,pixels,128/144) end
local function form(values,xx,yy,width,height)
  values=values or {} if #values==0 then ink(xx,yy,.033,width<.2 and "--" or "no recorded form",width,grey) return end
  local most=1 for _,v in ipairs(values) do most=math.max(most,math.abs(v)) end
  local step=width/#values fill(xx,yy,xx+width,yy+2/(ch*scale),grey,.3)
  for i,v in ipairs(values) do local last=yy+v/most*height*.45 fill(xx+(i-1)*step+step*.16,math.min(yy,last),xx+i*step-step*.16,math.max(yy+2/(ch*scale),last),delta(v),.85) end
end
local function distribution(s,xx,yy,width,height)
  local values=s.places or {} if #values==0 and s.wins and s.wins~="" and s.losses and s.losses~="" then values={tonumber(s.wins),tonumber(s.losses)} end
  local total=0 for _,v in ipairs(values) do total=total+v end fill(xx,yy,xx+width,yy+height,grey,.18) if total<=0 then return end
  local colors={green,"#FFCF4D","#FF8C3B",red} local at=xx
  for i,v in ipairs(values) do local last=at+width*v/total if last>at then fill(at,yy,last,yy+height,#values==2 and (i==1 and green or red) or colors[math.min(i,4)]) end at=last end
end
local function profile() return viewed_slug=="" and service.profile or service.public end
local function matches(p,mode) local out={} for _,m in ipairs(p.matches) do if m.mode==modes[mode] then out[#out+1]=m end end return out end
local function go(page) history_page=0 menu.go(page) end
local function open_public(slug) public_slug,viewed_slug=slug,slug request_profile(slug) go("public") end
local function match_card(m,yy,xx,width,compact)
  local color=m.place=="" and grey or m.place=="1" and green or m.place=="2" and "#FFCF4D" or m.place=="3" and "#FF8C3B" or red
  panel(xx,yy-.054,xx+width,yy+.054) fill(xx,yy-.054,xx+.006,yy+.054,color,.8)
  ink(xx+.027,yy+.017,.039,m.place=="" and "pending" or m.place=="1" and "win" or "#"..m.place,width*.18,color)
  ink(xx+width*.19,yy+.017,.034,m.date:sub(1,10),width*.30)
  ink(xx+width*.53,yy+.017,.034,fmt(m.score).." pts",width*.20,grey)
  ink(xx+width*.78,yy+.017,.043,m.delta=="" and "-- rp" or signed(m.delta).." rp",width*.20,m.delta=="" and grey or delta(m.delta))
  ink(xx+.027,yy-.027,.029,(m.server=="" and mode_labels[selected_mode] or m.server)..((compact or m.rank=="") and "" or "  /  "..m.rank:lower()),width-.05,grey)
end
local function sign_in_panel()
  heading("my profile","rcl account") panel(-.65,-.35,.65,.48) art("account",0,.34,math.max(20,math.min(30,ch*scale/36)),1,accent)
  ink(-.55,.19,.063,service.loading and "loading your profile" or service.connecting and "connect your account" or "sign in with rcl",1.10)
  ink(-.55,.07,.040,service.connecting and "approve the matching code in your browser" or "ranks, performance, match history and honours",1.10,grey)
  if service.connecting then ink(-.55,-.07,.100,service.code or "opening...",1.10,accent) button(-.55,-.25,.36,"cancel",cancel)
  elseif not service.loading then button(-.55,-.16,.53,"continue in browser",sign_in,true) end
  ink(-.65,-.47,.039,service.message,1.30,grey)
end
local function overview(p)
  heading(p.name,"player profile  /  "..(p.year or "current").." season") flag(p.flag,.79,.84,18)
  for i,m in ipairs(modes) do
    local xx,w=-.87+(i-1)*.59,.56 local r,s=p.ratings[m],p.stats[m] or {} local color=tiers[r.tier] or grey
    local on=hit(xx,.12,xx+w,.60,mode_labels[i],function() selected_mode=i go("performance") end)
    panel(xx,.12,xx+w,.60,on) ink(xx+.03,.54,.038,mode_labels[i],w-.10,grey) ink(xx+w-.055,.54,.031,">",.025,on and accent or grey)
    rank(r.tier,xx+w-.075,.40,40) ink(xx+.03,.43,.042,r.state=="ready" and (r.label or ""):lower() or "unavailable",w-.16,color)
    ink(xx+.03,.32,.075,fmt(r.rating),w*.25) ink(xx+w*.30,.32,.031,"rp"..(r.position and r.position~="" and "  /  #"..r.position or ""),w*.48,grey)
    distribution(s,xx+.03,.245,w-.06,.010) ink(xx+.03,.19,.031,fmt(r.matches).." matches",w*.49,grey) ink(xx+w*.54,.19,.031,fmt(s.winRate,1,"%").." wins",w*.43,grey)
  end
  section(-.87,-.01,"recent results / team sumo",1.08) local rows=matches(p,1)
  for i=1,math.min(3,#rows) do match_card(rows[i],-.14-(i-1)*.14,-.87,1.08,true) end
  if #rows==0 then ink(-.84,-.14,.040,p.history.tst=="unavailable" and "results temporarily unavailable" or "no recorded team sumo matches",1.02,grey) end
  section(.28,-.01,"tournament honours",.59) ink(.30,-.14,.075,p.honoursState=="ready" and tostring(p.honourCount) or "--",.50,tiers.gold)
  if #p.honours>0 then local a=p.honours[1] medal(a.series,.80,-.14,36) ink(.30,-.25,.040,a.title,.53) ink(.30,-.32,.032,a.date,.53,grey)
  else ink(.30,-.25,.034,p.honoursState=="ready" and "no recorded titles" or "honours unavailable",.53,grey) end
  button(.28,-.43,.59,"view honours  >",function() go("honours") end)
  button(-.87,-.66,.30,"match history",function() go("history_modes") end) button(-.52,-.66,.30,"leaderboards",function() go("leaderboards") end)
  button(-.17,-.66,.34,"website profile",function() web.open(HUB.."/player/"..encode(p.slug)) end)
  if viewed_slug=="" then button(.60,-.66,.27,"sign out",sign_out) end
end
local function history(p)
  heading("match history",p.name.."  /  "..mode_labels[selected_mode].."  /  recent matches") local rows=matches(p,selected_mode)
  if p.history[modes[selected_mode]]~="ready" then ink(-.84,.43,.045,"match history temporarily unavailable",1.65,grey) return end
  if #rows==0 then ink(-.84,.43,.045,"no recorded matches for this mode",1.65,grey) return end
  for i=1,math.min(8,#rows-history_page*8) do match_card(rows[history_page*8+i],.54-(i-1)*.14,-.87,1.74) end
  if history_page>0 then button(-.87,-.72,.32,"< previous",function() history_page=history_page-1 end) end
  if (history_page+1)*8<#rows then button(.55,-.72,.32,"next >",function() history_page=history_page+1 end) end
  ink(-.24,-.72,.035,#rows.." recent matches / page "..(history_page+1),.76,grey)
end
local function metric(xx,yy,width,label,value,col) ink(xx,yy,.033,label,width,grey) ink(xx,yy-.07,.060,value,width,col) end
local function performance(p)
  local r,s=p.ratings[modes[selected_mode]],p.stats[modes[selected_mode]] or {} local color=tiers[r.tier] or grey
  heading(mode_labels[selected_mode],p.name.."  /  season performance") panel(-.87,.25,-.30,.60) rank(r.tier,-.76,.44,44)
  ink(-.65,.52,.042,(r.label or "unavailable"):lower(),.26,color) ink(-.65,.40,.075,fmt(r.rating),.25) ink(-.65,.30,.031,"rp / "..((not r.position or r.position=="") and "unranked" or "#"..r.position),.26,grey)
  metric(-.24,.53,.34,"matches",fmt(r.matches)) metric(.14,.53,.34,"win rate",fmt(s.winRate,1,"%"),green) metric(.52,.53,.34,"kill / death",fmt(s.kd,2),(not s.kd or s.kd=="") and grey or tonumber(s.kd)>=1 and green or red)
  ink(-.24,.29,.033,"last played  "..(s.last and s.last~="" and s.last:sub(1,10) or "--"),1.08,grey)
  section(-.87,.15,"recent rank-point changes",1.05) form(s.form,-.83,-.045,.97,.23)
  local change=0 for _,v in ipairs(s.form or {}) do change=change+v end
  ink(-.83,-.20,.036,(not s.form or #s.form==0) and "no recorded rating changes" or signed(change).." rp across "..#s.form.." recorded changes",1.01,(not s.form or #s.form==0) and grey or delta(change))
  section(.26,.15,"results distribution",.61) distribution(s,.28,.015,.57,.035)
  if s.places and #s.places>=4 then local colors={green,"#FFCF4D","#FF8C3B",red} local labels={"1st  ","2nd  ","3rd  ","4th+  "}
    for i=1,4 do local value=s.places[i] if i==4 then for j=5,#s.places do value=value+s.places[j] end end ink(.28+((i-1)%2)*.29,-.06-math.floor((i-1)/2)*.065,.033,labels[i]..fmt(value),.27,colors[i]) end
  else ink(.28,-.07,.037,fmt(s.wins).." wins  /  "..fmt(s.losses).." losses",.57) end
  ink(.28,-.21,.031,"net points / match  "..fmt(s.net,1),.57,grey) section(-.87,-.30,"recent matches",1.74)
  local rows=matches(p,selected_mode) for i=1,math.min(2,#rows) do match_card(rows[i],-.42-(i-1)*.13,-.87,1.74) end
  if #rows==0 then ink(-.84,-.43,.041,p.history[modes[selected_mode]]=="ready" and "no recorded matches" or "history temporarily unavailable",1.65,grey) end
  button(-.87,-.73,.49,"match history  >",function() go("history") end) button(-.33,-.73,.49,"leaderboard  >",function() board_page=0 search="" request_board() go("board_"..modes[selected_mode]) end)
  if s.peak and s.peak~="" then ink(.23,-.70,.032,"peak  "..s.peak,.63,color) elseif s.career and s.career~="" then ink(.23,-.70,.032,fmt(s.career).." career matches",.63,grey) end
end
local function honours(p)
  heading("tournament honours",p.name.."  /  "..(p.honoursState=="ready" and p.honourCount.." recorded titles"..(p.honourCount>#p.honours and " / latest "..#p.honours or "") or "honours unavailable"))
  if #p.honours==0 then ink(-.84,.44,.045,p.honoursState=="ready" and "no recorded tournament titles" or "honours temporarily unavailable",1.65,grey) return end
  for i=1,math.min(6,#p.honours-history_page*6) do local a=p.honours[history_page*6+i] local yy=.52-(i-1)*.19 panel(-.87,yy-.075,.87,yy+.075) medal(a.series,-.79,yy,32) ink(-.70,yy+.025,.042,a.title,1.06) ink(-.70,yy-.033,.032,a.team=="" and "tournament winner" or a.team,1.06,grey) ink(.48,yy,.036,a.date,.35,grey) end
  if history_page>0 then button(-.87,-.73,.32,"< previous",function() history_page=history_page-1 end) end
  if (history_page+1)*6<#p.honours then button(.55,-.73,.32,"next >",function() history_page=history_page+1 end) end
  ink(-.28,-.73,.033,"page "..(history_page+1).." / "..math.ceil(#p.honours/6),.56,grey)
end
local function board()
  local b=service.board heading(mode_labels[selected_mode],"leaderboard  /  "..(b.year or "current").." season  /  ranked players")
  button(-.87,.56,.36,"find player",function() settings.set("search",search) menu.go("find_player") end)
  if search~="" then button(-.47,.56,.45,"clear: "..search,function() search="" board_page=0 request_board() end) end
  ink(.20,.56,.034,b.total.." players  /  select a row to view profile",.67,grey)
  if service.board_loading or b.mode~=modes[selected_mode] or b.page~=board_page then ink(-.84,.32,.045,service.board_error=="" and "loading leaderboard..." or service.board_error,1.65,grey) return end
  for _,v in ipairs({{-.85,"rank",.17},{-.60,"player",.40},{-.04,"rp",.14},{.14,"k/d",.14},{.32,"wins",.18},{.54,"games",.15},{.73,"form",.13}}) do ink(v[1],.425,.030,v[2],v[3],grey) end
  for i,p in ipairs(b.players) do
    local yy=.335-(i-1)*.105 local s=p.stats local color=tiers[s.tier] or grey local own=service.connected and service.profile and p.slug==service.profile.slug
    local on=hit(-.87,yy-.048,.87,yy+.048,p.name,function() open_public(p.slug) end)
    if on then panel(-.87,yy-.048,.87,yy+.048,true) else fill(-.87,yy-.048,.87,yy+.048,"#0E1013",i%2==0 and .65 or 1) end
    fill(-.87,yy-.048,-.867,yy+.048,color,.55) local pos=tonumber(p.position)
    ink(-.845,yy,.044,p.position,.10,pos and pos<=3 and ({tiers.gold,tiers.silver,tiers.bronze})[pos] or grey)
    rank(s.tier,-.73,yy,24) flag(s.flag,-.655,yy+.019,12) local nx=(not s.flag or s.flag=="") and -.655 or -.59
    ink(nx,yy+.017,.042,p.name,.53-(nx+.655),own and accent or white) ink(nx,yy-.025,.028,p.rank:lower()..(own and " / you" or ""),.50,grey)
    ink(-.04,yy,.042,fmt(p.rating),.15) ink(.14,yy,.038,fmt(s.kd,2),.15,(not s.kd or s.kd=="") and grey or tonumber(s.kd)>=1 and green or red)
    ink(.32,yy+.012,.038,fmt(s.winRate,1,"%"),.18) distribution(s,.32,yy-.030,.16,.010) ink(.54,yy,.039,fmt(p.matches),.15) form(s.form,.73,yy,.12,.068)
  end
  if #b.players==0 then ink(-.84,.22,.043,search=="" and "no ranked players" or "no players match this search",1.65,grey) end
  if board_page>0 then button(-.87,-.73,.32,"< previous",function() board_page=board_page-1 request_board() end) end
  if (board_page+1)*10<b.total then button(.55,-.73,.32,"next >",function() board_page=board_page+1 request_board() end) end
  ink(-.25,-.73,.034,"page "..(board_page+1).." / "..math.max(1,math.ceil(b.total/10)),.50,grey)
  ink(-.42,-.82,.030,service.board_error,.85,grey)
end
local function personal_page(page,render)
  local is_board=page:match("^board_")
  if not (is_board or page=="profile" or page=="public" or page=="performance" or page=="history" or page=="honours") then return false end
  local cache_key="personal:"..page
  if render and draw.recall(cache_key) then return true end
  setup(render) if not render then menu.canvas() else draw.rect(0,0,draw.width(),1080,"#070808") end
  if is_board then board()
  elseif not profile() or viewed_slug~="" and service.public_loading then
    if viewed_slug=="" then sign_in_panel() else heading("player profile",viewed_slug) ink(-.84,.36,.044,service.public_loading and "loading player profile..." or service.public_error,1.65,grey) end
  elseif page=="profile" or page=="public" then overview(profile())
  elseif page=="performance" then performance(profile())
  elseif page=="history" then history(profile()) else honours(profile()) end
  fill(-.87,-.82,.87,-.82+2/(ch*scale),grey,.20)
  button(-.87,-.91,.29,"< back",function() if service.connecting then cancel() end menu.back() end)
  if not service.connecting then button(.58,-.91,.29,"refresh",function() if is_board then request_board() elseif viewed_slug~="" then request_profile(viewed_slug) elseif token then request_profile("") end end) end
  ink(-.40,-.91,.030,is_board and "enter / view player" or service.loading and viewed_slug=="" and "updating profile..." or "esc / back",.85,grey)
  if profile() and viewed_slug=="" then ink(-.42,-.81,.028,service.message,.84,grey) end
  if render then draw.remember(cache_key) end
  return true
end
function on_menu(page)
  if page=="profile" then viewed_slug="" elseif page=="public" then viewed_slug=public_slug end
  if page:match("^board_") then
    for i,m in ipairs(modes) do if page=="board_"..m then selected_mode=i end end
    if previous_page~=page and not service.board_loading then request_board() end
  end
  previous_page=page
  if page=="leaderboards" or page=="history_modes" then
    menu.heading(page=="leaderboards" and "leaderboards" or "match history")
    for i,label in ipairs(mode_labels) do menu.button(label,function() selected_mode=i board_page=0 history_page=0 search="" if page=="leaderboards" then request_board() menu.go("board_"..modes[i]) else menu.go("history") end end) end
    return
  elseif page=="find_player" then
    menu.heading("find player") menu.input("player name","search",search,80)
    menu.button("search",function() search=settings.get("search","") board_page=0 request_board() menu.back() end)
    return
  end
  if personal_page(page,false) then return end
  old_menu_personal(page)
end
local old_competitive_page=draw_competitive_page
function draw_competitive_page(current)
  if current.id=="main" then
    local size=math.floor(math.max(20,math.min(30,1080*draw.scale()/36))+.5)/draw.scale()
    local xx,yy=draw.width()*.95,1080*.065
    draw.image("images/account.png",math.floor((xx-size/2)*draw.scale()+.5)/draw.scale(),math.floor((yy-size/2)*draw.scale()+.5)/draw.scale(),size,size,1,current.corner and accent or "#B8C2C9")
    if current.corner then draw.text(draw.width()*.725,1080*.065-.037*270,service.connected and "my profile" or "sign in",.037*540,"#8F9EAD") end
  end
  local page=current.id:match("^plugin:modern%-ui:(.+)$")
  if page and personal_page(page,true) then return end
  old_competitive_page(current)
end
