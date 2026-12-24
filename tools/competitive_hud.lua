-- Modern UI: the in-game display, the scoreboard and the pages of its own.
-- Places and sizes are the fractions of the screen, x and y from -1 to 1, heights of 2.
local WHITE, MUTED, DARK = "#E6EDFA", "#ABBACF", "#26303F"
local PEN = WHITE
local kills, deaths = {}, {}

local function X(x) return (x + 1) * draw.width() / 2 end
local function Y(y) return (1 - y) * 540 end
local function text(x, y, h, s, side, colour, alpha)
  draw.text(X(x), Y(y) - h * 270, tostring(s), h * 540, colour or PEN, alpha or 1, side or "left")
end
local function rect(x1, y1, x2, y2, colour, alpha)
  draw.rect(X(x1), Y(y2), X(x2) - X(x1), Y(y1) - Y(y2), colour, alpha or 1)
end
local function cut(s, h, wide)
  if draw.text_width(s, h * 540) * 2 / draw.width() <= wide then return s end
  while #s > 0 and draw.text_width(s .. "...", h * 540) * 2 / draw.width() > wide do s = s:sub(1, -2) end
  return s .. "..."
end

local feed, recent, waiting, round = {}, {}, {}, 0
local resets = {['resetting scores...']=true,['remise a zero des scores...']=true,
  ['inicializando puntuaciones...']=true,['kasowanie wynikow...']=true,
  ['kasowanie wynik\243w...']=true,['setzte punktzahlen zur\252ck...']=true,
  ['kasowanie wynik\195\179w...']=true,['setzte punktzahlen zur\195\188ck...']=true}
local function normal(s) return s:gsub("[ \t]+"," "):gsub("^ +",""):gsub(" +$","") end
local function notice(raw)
  local line=normal(raw) local names=game.players() local found
  for _,killer in ipairs(names) do
    local name=normal(killer.name)
    if name~="" and line:sub(1,#name)==name then
      for _,pattern in ipairs(NOTICE_PATTERNS) do
        local function ending(rest)
          if pattern[3] then
            if rest:sub(1,#pattern[3])~=pattern[3] then return false end
            local points=rest:sub(#pattern[3]+1):match("^[+-]?%d+")
            if not points or math.abs(tonumber(points))>2147483647 then return false end
            rest=rest:sub(#pattern[3]+#points+1)
          end
          return rest==pattern[4]
        end
        if pattern[1]=="Suicide" then
          if ending(line:sub(#name+1)) then if found then return nil end found={killer=killer,victim=killer,teamkill=false} end
        elseif line:sub(#name+1,#name+#pattern[2])==pattern[2] then
          local rest=line:sub(#name+#pattern[2]+1)
          for _,victim in ipairs(names) do
            local name=normal(victim.name)
            if victim.id~=killer.id and name~="" and rest:sub(1,#name)==name and ending(rest:sub(#name+1)) then
              if found then return nil end found={killer=killer,victim=victim,teamkill=pattern[1]=="Teamkill"}
            end
          end
        end
      end
    end
  end
  return found
end
local function credit(row,n)
  if row.known then return end
  row.known,row.actor,row.suicide,row.teamkill=true,n.killer.name,n.killer.id==n.victim.id,n.teamkill
  if not row.suicide and not row.teamkill then
    kills[n.killer.id]=(kills[n.killer.id] or 0)+1
    if n.killer.own then row.confirmed=draw.time() end
  end
end
function on_line(raw)
  for line in (raw.."\n"):gmatch("([^\n]+)\n") do
    if resets[line:lower()] then kills,deaths,feed,waiting={},{},{},{} for _,row in pairs(recent) do row.known=true end
    else
      local n=notice(line)
      if n then
        local previous=recent[n.victim.id] local now=draw.time()
        if previous and now-previous.when<2 and (n.victim.life==0 or n.victim.life==previous.life) then credit(previous,n)
        elseif not previous or now-previous.when>=2 then waiting[n.victim.id]={notice=n,when=now,life=n.victim.life} end
      end
    end
  end
end
function on_death(name,own,id,life)
  local now=draw.time() local previous=recent[id]
  if previous and previous.life==life and previous.round==round then return end
  deaths[id]=(deaths[id] or 0)+1
  local colour="#A1B5CC" for _,p in ipairs(game.players()) do if p.id==id then colour=p.colour break end end
  local row={victim=name,when=now,life=life,round=round,colour=colour,confirmed=-1e9}
  recent[id]=row table.insert(feed,1,row) if #feed>5 then table.remove(feed) end
  local pending=waiting[id] waiting[id]=nil
  if pending and now-pending.when<=2 and (pending.life==0 or pending.life==life) then credit(row,pending.notice) end
  if menu.preset("sound")=="" then sound.play("sound/hitmarker.wav",1) end
end
function on_round_start() round=round+1 waiting={} end
function on_session_end() kills,deaths,feed,recent,waiting,round={},{},{},{},{},0 end
local function kill_feed()
  local y,now,a=-.50,draw.time(),1080/draw.width()
  local function icon(x,y,h,kind,alpha)
    local function line(ax,ay,bx,by) draw.line(X(x+ax*h*a),Y(y+ay*h),X(x+bx*h*a),Y(y+by*h),.15*h*540,"#A1B5CC",alpha) end
    if kind==0 then line(-.7,-.4,-.05,-.4) line(-.05,-.4,-.05,.45) line(.23,.45,.75,.45) line(.23,-.6,.68,-.08)
    else line(-.7,0,-.12,.58) line(.12,.58,.7,0) line(.7,0,.12,-.58) line(-.12,-.58,-.7,0) if kind==2 then line(-.22,-.22,.22,.22) line(-.22,.22,.22,-.22) end end
  end
  for _,row in ipairs(feed) do
    local age=now-row.when
    if age<=8 then
      local alpha,h=math.min(1,8-age),.034 local pulse=math.max(0,1-(now-row.confirmed)/.85)
      if pulse>0 then rect(-.956,y-.019,-.32,y+.035,"#293B52",pulse*.72) end
      rect(-.949,y-.012,-.943+.012*pulse,y+.012,row.colour,alpha) local x=-.926
      if row.known and not row.suicide then
        local actor=cut(row.actor,h,.25) text(x,y,h,actor,"left",WHITE,alpha) x=x+draw.text_width(actor,h*540)*2/draw.width()+.032*a
        icon(x+.018*a,y,.018*(1+.7*pulse),row.teamkill and 2 or 0,alpha) x=x+.065*a
        text(x,y,h,cut(row.victim,h,.25),"left",WHITE,alpha)
      else
        icon(x+.016*a,y,.018,1,alpha) x=x+.053*a local victim=cut(row.victim,h,.25)
        text(x,y,h,victim,"left",WHITE,alpha) x=x+draw.text_width(victim,h*540)*2/draw.width()+.024*a
        text(x,y,.027,"out","left",MUTED,alpha)
      end
      y=y-.054
    end
  end
end

local function two(n) return (string.format("%.2f", n):gsub("%.?0+$", "")) end
-- what is left fades to red
local function bar(x, y, w, h, left, r, g, b)
  left = math.max(0, math.min(1, left))
  local k = left * left * (3 - 2 * left)
  local function mix(a, c) return math.floor((c + (a - c) * k) * 255 + 0.5) end
  rect(x, y, x + w, y + h, DARK)
  if left > 0 then rect(x, y, x + w * left, y + h, string.format("#%02X%02X%02X", mix(r, .98), mix(g, .24), mix(b, .28))) end
end

local function display(me)
  local watched = game.watched() or me
  local base, value = -.923, -.86
  if game.shows("speed") then text(-.90, value, .049, watched.speed and math.floor(watched.speed) .. " m/s" or "- m/s") end
  local net = {}
  if game.shows("ping") then net[1] = math.floor(watched.ping or me.ping) .. " ms" end
  if game.shows("fps") then net[#net + 1] = game.fps() .. " fps" end
  text(-.90, base, .028, table.concat(net, "  /  "))
  local k = ({small=.75,normal=1,large=1.5,extra=2})[settings.get("meter_size", "normal")] or settings.get("size", 1)
  local w, y = .18 * k, base + .043 * k
  local at = .02 - w - .04
  if settings.get("meter_style", "modern") == "legacy" then
    draw.resource_gauges(settings.get("rubber_value", false), settings.get("brake_value", false))
  else
  if game.shows("rubber") then
    local left, most = watched.rubber and 1 - watched.rubber or 0, watched.rubber_max or 0
    bar(at, y, w, .008 * k, left, .28, .82, .52)
    text(at, base, .028 * k, "rubber")
    if settings.get("rubber_value", false) then text(at + w, y + .034 * k, .030 * k, two(left * most) .. " / " .. two(most), "right") end
  end
  at = at + w + .08
  if game.shows("brake") then
    bar(at, y, w, .008 * k, watched.brakes or 0, .42, .57, 1)
    text(at, base, .028 * k, "brake")
    if settings.get("brake_value", false) then text(at + w, y + .034 * k, .030 * k, two(watched.brakes or 0) .. " / 1", "right") end
  end
  end
  if game.shows("score") then
    for i, v in ipairs { { me.score, "score" }, { kills[me.id] or 0, "kills" }, { deaths[me.id] or 0, "deaths" } } do
      local x = .91 - (4 - i) * .12
      text(x, value, .049, v[1])
      text(x, base, .028, v[2])
    end
  end
  if game.shows("fastest") then
    local f = game.fastest()
    if f then text(.55, -.693, .027, cut("fastest: " .. f.name .. "  " .. math.floor(f.speed) .. " m/s", .027, .40)) end
  end
  if game.shows("alive") then
    local friends, enemies, team = 0, 0, nil
    local all = game.players()
    for _, p in ipairs(all) do if p.id == watched.id then team = p.team end end
    for _, p in ipairs(all) do if p.alive then
      if p.team == team then friends = friends + 1 else enemies = enemies + 1 end
    end end
    text(.55, -.745, .027, "enemies: " .. enemies .. "  friends: " .. friends)
  end
end

local function corner()
  if game.shows("time") then
    local c = game.clock()
    local s = game.shows("time_24") and string.format("%02d:%02d", c.hour, c.minute)
      or string.format("%d:%02d %s", (c.hour + 11) % 12 + 1, c.minute, c.hour >= 12 and "pm" or "am")
    text(.93, .93, .030, s, "right")
  end
  if settings.get("hint", true) then text(.93, .875, .030, "esc / menu", "right") end
end

local function scoreboard()
  local all, teams, order = game.players(), {}, {}
  table.sort(all, function(a, b) if a.score ~= b.score then return a.score > b.score end return a.name < b.name end)
  for _, team in ipairs(game.teams()) do
    teams[team.name] = team
    order[#order + 1] = team
  end
  table.sort(order, function(a, b) if a.score ~= b.score then return a.score > b.score end return a.name < b.name end)
  -- as wide as on a screen of 4 to 3, in the middle
  local a = math.min(1, 1440 / draw.width())
  local total=#all
  if #all>20 then local own for _,p in ipairs(all) do if p.own then own=p end end while #all>20 do table.remove(all) end if own then local included=false for _,p in ipairs(all) do if p.own then included=true end end if not included then all[20]=own end end end
  local rows = #all
  local rh, th = math.min(.064, 1.08 / math.max(1, rows)), math.min(.078, 1.08 / math.max(1, #order))
  local low = .46 - math.max(rh * rows, th * #order) - .10
  local l = -.84 * a
  rect(l - .05 * a, low - .02, .90 * a, .83, "#030508", .90)
  text(l, .76, .060, "scoreboard")
  text(l, .693, .027, "this match", "left", MUTED)
  local cols = { -.84, -.30, .04, .19, .34, .51, .69 }
  if #order > 0 then
    cols = { -.33, .025, .25, .37, .49, .62, .75 }
    text(l, .55, .028, "teams", "left", MUTED)
    text(-.48 * a, .55, .028, "score", "left", MUTED)
    rect(-.385 * a, low + .10, -.384 * a, .58, "#546678", .25)
    for i, t in ipairs(order) do
      local y, h = .46 - (i - 1) * th, math.min(.035, th * .65)
      rect(l - .012 * a, y - .012, l - .006 * a, y + .012, t.colour)
      text(l, y, h, cut(t.name, h, .32 * a), "left", t.colour)
      text(-.415 * a, y, h, t.score, "right", t.colour)
    end
  end
  for i, n in ipairs { "rider", "team", "kills", "deaths", "score", "ping", "state" } do text(cols[i] * a, .55, .028, n, "left", MUTED) end
  for i = 1, rows do
    local p, y, x = all[i], .46 - (i - 1) * rh, cols[1] * a
    if p.own then rect(x - .025 * a, y - .030, x - .020 * a, y + .030, "#82ADCC") end
    rect(x - .012 * a, y - .010, x - .006 * a, y + .010, p.colour)
    text(x, y, .037, cut(p.name, .037, (#order > 0 and .31 or .49) * a), "left", p.colour)
    text(cols[2] * a, y, .030, p.team ~= "" and cut(p.team, .030, .19 * a) or "-", "left", teams[p.team] and teams[p.team].colour)
    text(cols[3] * a, y, .037, kills[p.id] or 0)
    text(cols[4] * a, y, .037, deaths[p.id] or 0)
    text(cols[5] * a, y, .037, p.score)
    text(cols[6] * a, y, .032, math.floor(p.ping), "left", MUTED)
    text(cols[7] * a, y, .029, p.alive and "riding" or "out", "left", MUTED)
  end
  text(l, low + .04, .026, total .. " riders  /  ping in ms", "left", MUTED)
end

function on_load()
  for key,default in pairs({rubber_value=false,brake_value=false,meter_style="modern",meter_size="normal",hint=true,motion=true}) do settings.set(key,settings.get(key,default)) end
  on_settings()
end
function on_settings()
  draw.replace("hud", true)
  draw.replace("scores", true)
end
function on_frame_hud()
  PEN = WHITE
  if game.scores() then return scoreboard() end
  if draw.ink() then PEN = "#1C2430" end
  local me = game.me()
  if not me then return end
  if game.shows("hud") then display(me) corner() kill_feed() end
end
-- outside a game the menus stand on a calm dark ground; over a game the client darkens the picture itself
function on_frame_menu()
  if not game.time() then draw.rect(0, 0, draw.width(), 1080, "#070808") end
end

function on_menu(page)
  if page == "meters" or page == "" then
    menu.toggle("rubber value", "rubber_value", false)
    menu.toggle("brake value", "brake_value", false)
    menu.choice("meter style", "meter_style", "modern", {"modern", "legacy"})
    menu.choice("meter size", "meter_size", "normal", {"small", "normal", "large", "extra"})
    menu.toggle("menu hint", "hint", true)
    menu.toggle("menu animation", "motion", true)
  end
end
