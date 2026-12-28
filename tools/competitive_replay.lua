-- The sampler and presentation constants from rClassicMenuReplay.h/rLightUI.cpp.
-- REPLAY_DATA is generated from the pinned, byte-identical public match recording.
local replay_data = REPLAY_DATA
local replay
local replay_clock, replay_last = 6, nil
local segments, heads, raw_segment_count = {}, {}, 0
local colours = {"#7C838B", "#B0B48C", "#989FA1", "#EEFF41"}

local function sample_replay(clock)
  segments, heads, raw_segment_count = {}, {}, 0
  local time = math.min(clock, replay.duration)
  for _, rider in ipairs(replay.riders) do
    local p, death = rider.points, rider.death
    if #p > 0 and time >= p[1][1] and (not death or time < death + replay.wallsStayUp) then
      local at = death and math.min(time, death) or time
      -- upper_bound: a correction with the same timestamp wins, as in C++.
      local lo, hi = 1, #p + 1
      while lo < hi do
        local mid = math.floor((lo + hi) / 2)
        if mid <= #p and p[mid][1] <= at then lo = mid + 1 else hi = mid end
      end
      local index = lo - 1
      local newer = {p[index][1], p[index][2], p[index][3], p[index][4]}
      if index < #p and p[index + 1][4] == 0 and p[index + 1][1] > newer[1] then
        local next = p[index + 1]
        local f = (at - newer[1]) / (next[1] - newer[1])
        newer = {at, newer[2] + (next[2] - newer[2]) * f, newer[3] + (next[3] - newer[3]) * f, 0}
      end
      if not death or time < death then heads[#heads + 1] = {newer[2], newer[3], rider.team} end
      local left = replay.wallsLength
      local function append(newer,older,raw)
        local length=math.abs(newer[2]-older[2])+math.abs(newer[3]-older[3])
        if length>0 then
          local f=math.min(1,left/length)
          local ax,ay,bx,by=newer[2],newer[3],newer[2]+(older[2]-newer[2])*f,newer[3]+(older[3]-newer[3])*f
          raw_segment_count=raw_segment_count+raw
          segments[#segments+1]={rider.team,string.format("%.9g %.9g %.9g %.9g\n",ax,ay,bx,by)}
          left=left-length
        end
      end
      if newer[4]==0 then append(newer,p[index],1) end
      while index>1 and left>0 do
        newer=p[index]
        if newer[4]~=0 then index=index-1
        else
          local j=math.min(index-1,newer[5])
          local older=p[j]
          local raw=newer[6]-older[6]
          local cached=newer[7]
          local length=cached and cached[3] or math.abs(newer[2]-older[2])+math.abs(newer[3]-older[3])
          if length>left then
            local lo,hi=j,index
            local function distance(i) return math.abs(newer[2]-p[i][2])+math.abs(newer[3]-p[i][3]) end
            while lo<hi do local mid=math.floor((lo+hi)/2) if distance(mid)>left then lo=mid+1 else hi=mid end end
            if distance(lo)<left then lo=lo-1 end
            raw=newer[6]-p[lo][6]
          end
          if cached and length<=left then
            segments[#segments+1]=cached raw_segment_count=raw_segment_count+raw left=left-length
          else append(newer,older,raw) end
          index=j
        end
      end
    end
  end
end
local function prepare_replay()
  if not replay then replay=json.decode(replay_data) replay_data=nil sample_replay(replay_clock) end
end
local old_load_replay=on_load
function on_load()
  prepare_replay()
  if old_load_replay then old_load_replay() end
end
local geometry, geometry_clock, geometry_width, geometry_scale = {}, nil, nil, nil

local function draw_replay(current)
  local now = draw.time()
  if not replay_last or not current.motion or not settings.get("motion", true) then replay_last = now
  elseif now - replay_last >= 1 / 24 then
    replay_clock = (replay_clock + math.min(.1, math.max(0, now - replay_last)) * .55) % (replay.duration + 3)
    replay_last = now
    sample_replay(replay_clock)
  end
  local width, scale = draw.width(), draw.scale()
  local zoom, cx, cy = math.min(1080 * .8, width * .5) / 100, width * .70, 1080 * .58
  local function x(v) return cx + (v - replay.zone.x) * zoom end
  local function y(v) return cy - (v - replay.zone.y) * zoom end
  local prominent = current.id == "main" or current.id == "play"
  local opacity = math.max(0, math.min(1, replay_clock / 1.2, (replay.duration + 3 - replay_clock) / 1.5)) * (prominent and 1 or .34)
  local radius = math.max(0, replay.zone.radius - math.min(replay_clock, replay.duration) * replay.zone.shrink) * zoom
  draw.ring(cx,cy,radius,3/scale,9/scale,1/scale,"#858B8D",.27*opacity)
  if geometry_clock~=replay_clock or geometry_width~=width or geometry_scale~=scale then
    geometry_clock,geometry_width,geometry_scale=replay_clock,width,scale
    geometry={}
    local batch,team
    for _,s in ipairs(segments) do
      if team~=s[1] then
        if batch then batch.data=table.concat(batch.data) end
        team=s[1]
        batch={data={},width=(team==3 and 1.35 or 1.05)/scale,colour=colours[team+1],alpha=team==3 and .23 or .17}
        geometry[#geometry+1]=batch
      end
      batch.data[#batch.data+1]=s[2]
    end
    if batch then batch.data=table.concat(batch.data) end
  end
  for _,batch in ipairs(geometry) do draw.lines(batch.data,batch.width,batch.colour,batch.alpha*opacity,zoom,-zoom,cx-replay.zone.x*zoom,cy+replay.zone.y*zoom) end
  for _, h in ipairs(heads) do
    draw.disc(x(h[1]), y(h[2]), math.max(1.7 / scale, 1080 / 400), h[3] == 3 and colours[4] or "#737B80", .68 * opacity)
  end
end

-- Menu backgrounds never sample the live world or run from the driving hook.
function on_frame_menu()
  if game.time() then replay_last = nil return end
  draw.rect(0, 0, draw.width(), 1080, "#070808")
  local current = menu.current()
  local page = current.id:match("^plugin:modern%-ui:(.+)$")
  local plain = current.id == "browser" or page and (page:match("^board_") or page=="profile" or page=="public" or page=="performance" or page=="history" or page=="honours")
  if not plain then draw_replay(current) else replay_last = nil end
  if draw_competitive_page then draw_competitive_page(current) end
end
