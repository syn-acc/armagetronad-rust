local camera_names = {"legacy", "balanced", "elevated", "fixed", "adaptive"}
local wall_names = {"legacy", "glass", "smooth", "neon"}
local credits = {legacy = "armagetron advanced 0.2.9.3.1", balanced = "camera settings: koala", elevated = "camera settings: ellis", fixed = "camera settings: olive", adaptive = "camera settings: kronkleberry", glass = "wall texture: ellis", smooth = "wall texture: koala", neon = "untextured walls"}
local details = {legacy = "custom camera / 90 fov", balanced = "custom camera / 85 fov", elevated = "custom camera / 50 fov", fixed = "90 fov / distance independent of speed", adaptive = "90 fov / distance increases with speed"}
local pending = {}
local topic = 1
local guides = {
  {"speed & control", "speed & control", "ride parallel to a trail to gain speed. your own trail works too; a narrow gap between two trails can give a stronger boost.\n\nmore speed means less time to react. hold brake to slow down, or use toggle brake. limited brakes recharge when released.", "speed and braking depend on the server."},
  {"turn timing", "turn timing", "a server sets the minimum delay between turns. at higher speeds, you cover more distance during that delay. leave enough room.\n\npractise r-r-r-l or l-l-l-r to reverse alongside your trail and grind for speed. extra turn keys can help; one per direction also works.", "r = right, l = left; relative to your bike."},
  {"rubber", "rubber & wall contact", "rubber can briefly slow your bike near a collision. it buys time to turn, but cannot carry you through a trail.\n\nturn away before it runs out, then let it recover. watch your meter and practise wall contact locally before using it in a match.", "available rubber and recovery vary by server."}
}
local old_menu, old_settings = on_menu, on_settings

local function current_preset(group)
  local name = menu.preset(group)
  -- No chosen preset means the player's own settings, not an invented match.
  return name ~= "" and name or "custom settings"
end

function on_menu(page)
  if page == "help" then
    menu.heading("how to play")
    for i, guide in ipairs(guides) do menu.button(guide[1], function() topic = i end) end
    menu.gap()
    menu.button("game modes", function() web.open("https://retrocyclesleague.com/modes") end)
    menu.button("league tutorials", function() web.open("https://retrocyclesleague.com/resources?section=tutorials") end)
    return
  elseif page == "cameras" or page == "walls" then
    local group = page == "cameras" and "camera" or "wall"
    menu.heading(group == "camera" and "camera presets" or "wall presets")
    local names = group == "camera" and camera_names or wall_names
    local current = current_preset(group)
    for _, name in ipairs(names) do
      menu.button(name, function() pending[group] = name menu.refresh() end)
    end
    menu.gap()
    local wanted = pending[group] or (current ~= "custom settings" and current or names[1])
    menu.button(wanted ~= current and "apply " .. wanted or "applied", function()
      menu.preset(group, wanted)
    end)
    return
  elseif page == "appearance" then
    menu.heading("interface")
    menu.toggle("menu animation", "motion", true)
    return
  end
  menu.heading(({help="how to play",speed="speed & control",turns="turn timing",rubber="rubber & wall contact",meters="hud meters"})[page] or (page == "" and "interface" or page))
  old_menu(page)
end

function on_settings(name)
  old_settings(name)
end

function draw_competitive_page(current)
  if current.id == "plugin:modern-ui:help" then
    for i, guide in ipairs(guides) do if current.label == guide[1] then topic = i end end
    local guide = guides[topic]
    local w, scale = draw.width(), draw.scale()
    local function x(v) return (v + 1) * w / 2 end
    local function y(v) return (1 - v) * 540 end
    local function words(xx, yy, height, value, colour)
      draw.text(x(xx), y(yy) - height * 270, value, height * 540, colour or WHITE)
    end
    local function line(ax, ay, bx, by, colour)
      draw.line(x(ax), y(ay), x(bx), y(by), 2 / scale, colour or "#42C7D4")
    end
    local function arrow(ax, ay, dx, dy)
      line(ax, ay, ax - dx * .025 + dy * .012, ay - dy * .025 - dx * .012, WHITE)
      line(ax, ay, ax - dx * .025 - dy * .012, ay - dy * .025 + dx * .012, WHITE)
    end
    local h = menu.preset("font") == "small" and .05 or .078
    words(.02, .51, h, guide[2])
    local top, row = .39, ""
    for paragraph in (guide[3] .. "\n"):gmatch("(.-)\n") do
      for word in paragraph:gmatch("%S+") do
        local next = row == "" and word or row .. " " .. word
        if row ~= "" and draw.text_width(next, h * .8 * 540) > w * .435 then
          words(.02, top, h * .8, row) top = top - h * .8 * 1.30 row = word
        else row = next end
      end
      words(.02, top, h * .8, row) top = top - h * .8 * 1.30 row = ""
    end
    words(.02, -.39, .034, guide[4], MUTED)
    if topic == 1 then
      line(.02, -.53, .88, -.53) line(.02, -.68, .88, -.68)
      line(.10, -.605, .78, -.605, WHITE) arrow(.78, -.605, 1, 0)
      words(.02, -.78, .036, "follow a trail; keep space to turn.", MUTED)
    elseif topic == 2 then
      for side = 0, 1 do
        local ax, ay, sign = .02 + .46 * side, side == 1 and -.70 or -.49, side == 1 and 1 or -1
        local points = {{ax,ay},{ax+.34,ay},{ax+.34,ay+sign*.19},{ax+.19,ay+sign*.19},{ax+.19,ay+sign*.045},{ax+.03,ay+sign*.045}}
        for i = 1, #points - 1 do line(points[i][1], points[i][2], points[i+1][1], points[i+1][2]) end
        arrow(points[6][1], points[6][2], -1, 0)
        for i = 2, 5 do words(points[i][1]+.006, points[i][2]+(i==2 and .025 or -sign*.027), .027, tostring(i-1)) end
        words(ax, -.79, .037, side == 1 and "l-l-l-r" or "r-r-r-l", MUTED)
      end
    else
      line(.70, -.48, .70, -.72) line(.04, -.64, .62, -.64, WHITE) line(.62, -.64, .62, -.49, WHITE) arrow(.62, -.49, 0, 1)
      draw.rect(x(.05), y(-.73), x(.45)-x(.05), y(-.74)-y(-.73), "#242E38")
      draw.rect(x(.05), y(-.73), x(.32)-x(.05), y(-.74)-y(-.73), "#45CC80")
      words(.02, -.81, .036, "turn away while rubber remains.", MUTED)
    end
    return
  end
  local group = current.id == "plugin:modern-ui:cameras" and "camera" or current.id == "plugin:modern-ui:walls" and "wall" or nil
  if group then
    -- The source's native gallery: labels on the left, the actual captured arena on the right.
    local names = group == "camera" and camera_names or wall_names
    local selected = pending[group] or menu.preset(group)
    for _, name in ipairs(names) do if current.label == name then selected = name end end
    if not selected or selected == "" then selected = names[1] end
    local w = draw.width()
    local x, y, wide, high = w * .545, 1080 * .30, w * .405, 1080 * .415
    text(.09,.53,.064,selected)
    rect(.082,-.439,.908,.409,"#1F2B45")
    rect(.09,-.43,.90,.40,"#060910")
    local image_wide=math.min(wide,high*16/9)
    local image_high=image_wide*9/16
    draw.image("images/" .. group .. "-" .. selected .. ".png", x+(wide-image_wide)/2, y+(high-image_high)/2, image_wide, image_high)
    text(.09,-.47,.035,group == "camera" and details[selected] or (selected == "neon" and "untextured walls" or "wall texture"))
    text(.09,-.55,.026,credits[selected],"left",MUTED)
    if current_preset(group)=="custom settings" then text(.09,-.62,.027,"current: custom settings","left",MUTED) end
    for i, name in ipairs(names) do
      local state = name == menu.preset(group) and "current" or name == pending[group] and "pending" or ""
      text(-.40,.42-(i-1)*.078,.040,state,"left",MUTED)
    end
  end
end
