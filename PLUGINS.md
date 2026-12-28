# Making plugins

With no plugin on, the client is the 0.2.9 game as it always was, plus one entry in the main menu: **Plugins**.
A plugin changes how the game looks, sounds and is set up, or adds pages and things on the screen. It never rides for you.

## Start in two minutes
1. Copy `samples/sample-ui` into a folder `plugins` next to `rcl.exe`, so that there is `plugins/sample-ui/plugin.json`.
2. Start the game, open **Plugins**, choose the sample and switch it on.
3. Change a file, then use **Load Again** on that page. What is wrong with a plugin stands on its page, and in the console.

To share it, `python tools/plugin.py pack plugins/my-plugin` makes `my-plugin.rclp`, one file that goes into the same folder.
`rcl.exe --plugin-check my-plugin.rclp` reads it as the game would and says what is wrong.

## What is in one
Every file but `plugin.json` is optional, and one plugin may have all of them.

| File | What it does |
| --- | --- |
| `plugin.json` | who made it and what it may do |
| `textures/<name>.png` | a picture in place of the game's: `font`, `font_extra`, `font_s`, `floor`, `floor_a`, `floor_b`, `rim_wall`, `dir_wall`, `sky`, `shadow`, `title`, `cycle_body`, `cycle_wheel`. 2048 pixels a side at most |
| `models/<name>.obj` or `.mod` | a bike's `cycle_body`, `cycle_front`, `cycle_rear` in place of the game's |
| `arena.json` | the colours and the light of sky, ground, walls, rim, shadows and zones |
| `sound/<name>.wav` | `engine` (a loop, faster with speed), `turn`, `spark`, `explosion`, and `menu_move`, `menu_choose`, which the game has none of. 8 or 16 bit, 8,000 to 48,000 Hz |
| `menus.txt` | menus in place of the game's menus of the same name. The game's own are in `src/menus.txt`, in the same format; more below |
| `language.txt` | a line `name<tab>text` changes a text. The names are those in `src/lang.txt`; new ones are for your menus |
| `style.json` | menu colours `title`, `text`, `selected`, `help`, `arrows` as `"#RRGGBB"`, and more, below |
| `presets/<name>/` | a choice on the plugin's page. Holds any of: `settings.cfg`, `textures/`, `models/`, `arena.json`, `sound/`, `style.json`. A name like `camera.wide` is `wide` in the group `camera`; the player chooses one of each group |
| `main.lua` | a script |

**A font** is a picture with 16 letters in a row. `python tools/plugin.py font MyFont.ttf plugins/my-plugin` makes all three from a font file
(it needs `pip install pillow`). Letters keep the game's width unless `style.json` says `"proportional": true`; tables always do. Check that its licence lets you share it.

**Walls** are `dir_wall` (the cycles') and `rim_wall` (the arena's). To offer several, put each in a preset of its own.

**A bike** is a Wavefront `.obj` or the game's own `.mod`, 1,000 triangles and 1 MB a file at most. `x` is ahead and `z` up. The original body goes from -0.51 to 2.05,
is 0.78 wide and 1.32 high. Yours has to be between half and double that size, so that nobody rides something the others can hardly see. A wheel may be an empty file.
Where `cycle_body.png` is see-through, the player's colour shows.

**`arena.json`** has any of these; what is not in it stays the original's:

| Name | |
| --- | --- |
| `sky` | steps `[degrees, "#RRGGBB"]` from the horizon, 2 to 20 of them, rising |
| `ground` | the same, with the distance in heights of the eye: `[[0, "#B1C0CD"], [3000, "#D4D3D5"]]` |
| `sun` | `from` and `up` in degrees, `colour`, `glow`, `size`, `on_ground` |
| `walls` | the cycles': `width`, `shade`, `foot`, `top`, `paint` (stronger colours, for a pale ground), `mirror` (in the ground) |
| `shadows` | `colour`, `strength`, `length` |
| `rim`, `zones` | `colour`; `strength` and `height` |
| `ink` | `true`: names, HUD and scores are written dark, for a pale arena |

**`menus.txt`** may have, beside what the game's own uses: a line `gap` for some room between rows, `! back <text> <help>` for the way back (without one it is added at the end),
`! looks:<your id>` for the presets, `! plug:<your id>:<page>` for a page of your script, and the menu `keys_all` with every key on one page.

**`style.json`** has the colours `title`, `text`, `selected`, `help`, `arrows`, `panel` (behind a menu at the left) and `bar` (behind the selected row),
`"mouse": true`, `"left": true` (menus at the left edge), `"rows": 0.4` to `1.5` (the height of a row) `"proportional": true` (each letter of your font as wide as it is),
`"mark": "#RRGGBB"` (a small corner beside the selected row), `"lower": true` (menus in small letters), `"sliders": true` (numbers can be dragged),
`"heading": 1` to `4` (the size of the main menu's title) and `"edge": 0.02` to `0.4` (how far from the left the menus begin).

**`settings.cfg`** in a preset has lines as in `user.cfg`. Camera, what the HUD shows and where, sparks, sky, floor colours, sounds, and keys as `KEYBOARD` lines are always allowed.
With `"config"` in `permissions`, which players see before they switch it on, it may hold nearly every other setting: window, frame limit, network rates, colours of the cycle, instant chats, practice games.
Never: the player's name, team and logins, stored passwords, bookmarks, friends, the master server, ports, and the settings of plugins themselves.
An instant chat may start with `/me`, `/team`, `/t` or `/shout`, and with no other command.
Choosing another preset, or switching the plugin off, brings the player's own settings back, except what they changed since.

**What stays fair.** A cycle's wall is as solid and as high as in the original, whatever its picture says, and keeps the player's colour. Bikes keep about their size. Plugins bring no native code and no shaders.

**In `menus.txt`**, `! plug:my-plugin a_text a_help` opens your page and `! plug:my-plugin:top a_text a_help` the page `top` of it. **Plugins** stays reachable: it is added to the main menu unless that menu or a direct submenu already contains an unconditional `! plugins` entry.

### plugin.json
| Name | |
| --- | --- |
| `id` | 2 to 40 of `a-z`, `0-9`, `-`; the folder's or file's name |
| `name`, `author`, `licence`, `summary` | what players see; all needed |
| `version` | three numbers, `"1.0.0"` |
| `api` | `2`, `3`, `4`, `5` or `6`; use the version required by the extensions below |
| `permissions` | what the script uses, from the list below. Players see them before they switch it on |
| `hosts` | the sites it talks to, with the permission `web` |
| `needs` | plugins that have to be on too: `["other-plugin 1.2.0"]`, that version or newer |
| `actions` | things a player can put on a key: `[{ "id": "queue", "name": "Join the queue" }]` |

**Packs.** A plugin with only `needs` is a pack: switching it on switches those on. Plugins apply in the order they were switched on;
where two change the same thing, the later one counts.

## Scripts
Lua 5.4, with `string`, `table`, `math` and the basic functions. No files, no programs, no loading of other code. Texts are Latin-1: one byte is one letter.

The game calls these functions if your script has them:

| Function | When |
| --- | --- |
| `on_load()` | it was switched on |
| `on_tick()` | once a second |
| `on_menu(page)` | a page of yours is opened; `""` is the first |
| `on_settings(name)` | the player changed a row of your page |
| `on_action(id)` | a key for one of your actions was pressed |
| `on_round_start()`, `on_round_end()` | |
| `on_death(name, own, player_id, life_id)` | a cycle is gone; `own` is true for the player's. API 2 callbacks can ignore the added arguments |
| `on_session_end()` | the current game was left; clear observations for that session |
| `on_frame_hud()`, `on_frame_menu()` | every frame, over the game or beneath the menu. The only place to draw; needs `hud` |
| `on_line(text)` | a line came into the console, without its colours |
| `on_chat_show(name, line)` | before a chat line is shown. Return `false` to hide it or a text to show instead; needs `chat` |

What a script can call, by permission:

| Permission | Functions |
| --- | --- |
| none | `log(text)`, `plugin.id`, `plugin.version`, `plugin.has(id)`, `json.encode(table)`, `json.decode(text)` (nil if it is not JSON) |
| `hud` | `draw.text(x, y, text, size, colour, alpha, "left"/"centre"/"right")`, `draw.text_width(text, size)`, `draw.rect(x, y, w, h, colour, alpha)`, `draw.line(x1, y1, x2, y2, width, colour, alpha)`, `draw.image(file, x, y, w, h, alpha)`, `draw.width()`, `draw.height()`, `draw.replace("hud"/"scores", true/false)`: your script draws it and the game does not, `draw.ink()`: is the arena a pale one, so that you should write dark |
| `game` | `game.time()`, `game.fps()`, `game.me()` with `name, alive, score, ping, speed, rubber, rubber_max, brakes`, `game.players()` with `name, team, score, alive, own, colour, ping`, `game.fastest()` with `name, speed`, `game.shows("speed")`: does the player want it shown (as in `SHOW_SPEED`), `game.scores()`: is the scoreboard open, `game.clock()` with `hour, minute` |
| `settings` | `settings.get(name, default)`, `settings.set(name, value)`: true, false, numbers and texts, kept between starts |
| `menu` | In `on_menu` only: `menu.text(text)`, `menu.button(text, function)`, `menu.page(text, page)`, `menu.key(action)`. With `settings` too: `menu.toggle(text, name, default)`, `menu.number(text, name, default, min, max, step)`, `menu.choice(text, name, default, list)`, `menu.input(text, name, default, letters)`. Anywhere: `menu.refresh()` builds the open page again |
| `sound` | `sound.play(file, volume)`, a `.wav` of yours |
| `web` | `web.get(address, function(status, body), token)`, `web.post(address, table, function(status, body), token)`, `web.open(address)` |
| `server` | `server.address()`, `server.ticket()` |
| `join` | `server.join("host:port")` |
| `config` | no function; lets presets set more, see `settings.cfg` |
| `practice` | `practice.cycles()` with `name, own, alive, x, y, dx, dy, speed`. Such a plugin is off on servers |

The screen is 1080 high and `draw.width()` wide, from the top left. A colour is `"#RRGGBB"`. `rubber` and `brakes` go from 0 to 1.

**The web.** Only `https://`, only your `hosts`, no redirects. `status` is 0 if there was no answer. A `token` is sent as `Authorization: Bearer`. 60 requests a minute, 4 at a time, 512 KB an answer, 15 seconds.
`server.join` works only when the player presses a button or key of yours. `web.open` also works in the direct response callback of a request started by that press (for browser approval); a later polling response has no such permission.
While you build a site, `localhost:8090` works as a host if the game is started with `RCL_PLUGINS_DEV=1` set. `python tools/plugin.py site` is one for `samples/sample-ranked`.

**Limits.** 8 ms a call (50 for `on_load`), half a millisecond a frame on average, 32 MB of memory, 2,000 things drawn a frame, 60 rows, 64 settings of 200 letters.
A script that goes over them, or has an error, is switched off with the reason on its page. Nobody else's plugin or game is touched.

## API 3 presentation extensions

API 2 packages remain supported. API 3 adds the following generic capabilities;
the aesthetics plugin builds on these capabilities.

### Data files

`font.json` supplies real proportional glyph advances for `font.png` and
`font_extra.png`: `width`, `height`, `cell_aspect`, and exactly 256 `[offset,
advance]` pairs. Each atlas has 16 columns and eight rows; dimensions must agree
with the cell aspect. Width is 256–2048, height 128–2048, offset -2–2 and advance
0–4. Optional `height_scale` (default 1, range .5–4) and `top_offset` (default 0,
range -1–1) express the cell height and upward offset in line-height units.
They allow gutters around the ink without changing the font size or baseline.
Metrics are validated and cleared when the skin is disabled. These two
atlases use mipmapped coverage filtering for small text; the original console
font and saved texture settings retain their existing behaviour.

`sound.json`, including inside a preset, accepts `{"bank":"original"}` or
`{"bank":"silent"}`. This allows a single sound selector to restore original
sounds or silence them without fake replacement files.

`style.json` optionally adds `subtitle`, `layout` and `screens`. `screens` maps
menu IDs to layout overrides and requires a base `layout`. Coordinates use
-1 to 1, with Y upward. Row spacing is independent of text size.

| Layout field | Default | Allowed range |
| --- | --- | --- |
| `left`, `top`, `bottom` | -.55, .60, -.645 | -.95–.3, -.5–.8, -.85–.4; bottom below top |
| `row_gap`, `group_gap` | .078, .04 | .04–.25, 0–.25 |
| `text_size`, `primary_size` | .078, .11 | .025–.15, .025–.25 |
| `title_size`, `title_y` | .0936, .7936 | .03–.3, -.4–.9 |
| `subtitle_size`, `value_column` | .058, .70 | .025–.10, .15–1.2 |
| `help_x`, `help_y`, `help_size` | -.95, -.64, .043 | -.95–.3, -.95–.8, .025–.10 |
| `enter_rate`, `focus_rate`, `enter_offset` | 9, 20, .025 | 1–60, 1–60, 0–.1 |

The main menu's first row can be larger. `pause` addresses the in-game main
menu. Layout menus have horizontal hit bounds, animated focus, a visible Back
row while scrolling and numeric entry with Enter/apply and Esc/cancel.
The native server browser opts into the source-client table presentation when a
layout is installed; the original browser remains the default without one.

Additional `menus.txt` rows use language keys for labels and help:

```text
corner plug:my-plugin:profile account_label account_help !game
p my-plugin sound sound_label sound_help default:modern legacy:legacy off:off
q my-plugin motion motion_label motion_help
v my-plugin meter_style meter_label meter_help modern:modern legacy:legacy
```

`corner` supplies the main-menu account action; the plugin paints its icon.
`p` chooses one of the plugin's preset groups. `q` and `v` edit a Boolean or
choice in that plugin's own settings. Initialize their values in `on_load`.
A plugin cannot target another plugin's settings or presets.

### Script additions

| Permission | Functions/data |
| --- | --- |
| `hud` | `draw.time()` monotonic seconds, `draw.scale()` physical pixels per logical pixel, `draw.disc(x,y,r,colour,alpha)`, `draw.lines(buffer,width,colour,alpha,sx,sy,ox,oy)`, `draw.ring(cx,cy,radius,dash,gap,width,colour,alpha)`, `draw.image(file,x,y,w,h,alpha,colour)` optional tint |
| `hud` + `game` | `draw.resource_gauges(rubber_values,brake_values)` draws the original gauges with optional remaining/maximum labels for the watched rider |
| `game` | `game.watched()` has the same public resource fields as `game.me()`; both add `id, team`. `game.players()` adds stable player `id` and current cycle `life`. `game.teams()` returns authoritative `name, score, colour` |
| `menu` | `menu.current()` returns `id, item, label, selected` (1-based), `motion` and `corner`; `menu.preset(group)` reads the current choice; `menu.preset(group,name)` applies an existing own preset only after a user press or settings change |
| `menu` | `menu.heading(text)`, `menu.gap()` during `on_menu`; `menu.go(page)` and `menu.back()` only after a user press |
| `menu` + `hud` | `menu.canvas()` during `on_menu` selects custom page rendering; `menu.region(row,x,y,w,h)` during `on_frame_menu` registers a positive hit region for an existing 1-based row of the currently open own page |
| `web` | `web.form(url,fields,callback,token)` posts up to 32 bounded string fields as URL-encoded form data; `web.delete(url,callback,token)` uses DELETE. Same host, HTTPS, size and rate limits as GET/POST |
| `credentials` | `credentials.get(key)`, `credentials.put(key,value)`, `credentials.remove(key)` access only `Retrocycles/plugins/<own-id>/<key>` in Windows Credential Manager. Keys use the settings-key rules; values are at most 2,000 printable ASCII bytes. A separate permission shown before enabling |

`draw.remember(key)` retains one frame's validated drawing and canvas hit regions.
`draw.recall(key)` appends them and returns true on a cache hit, false otherwise.
Both require `hud` and a drawing callback. Keys are at most 80 bytes; one saved
frame per plugin is allowed, and recalled commands count against the normal
2,000-command and 60-region frame limits. A changed viewport, menu or selection
misses the cache. Every non-drawing callback invalidates it, including input,
settings, page rebuilds and HTTP replies. Use it for static personal pages;
animated content must change its key when its appearance changes.

`draw.lines` takes whitespace-separated `x1 y1 x2 y2` records in one text
buffer (at most 192,000 bytes). Coordinates must be finite and within ±32768. Every segment
still counts toward the 2,000-draw limit; batching only reduces script-call
overhead. Optional `sx,sy,ox,oy` transform its coordinates (defaults 1,1,0,0).
Cache unchanging buffers between animation samples. `draw.ring` uses the same
line budget and geometry checks; dash and gap are distances along its circumference.

Canvas rows keep their native button/input actions and keyboard navigation;
regions provide spatial navigation, mouse interaction and focus. Render text and
artwork in `on_frame_menu`, using `menu.current().selected` for focus. An input
row still uses the host's text editor. Keep regions within the viewport.

Credentials must not be copied into settings, logs, URLs or packages. This API
does not expose game logins or other applications' records.

Packages allow up to 512 files, still at most 8 MB compressed, 32 MB unpacked and
32 million decoded image pixels. Call, frame, memory and drawing limits are
unchanged. The default client presentation is restored when the skin is off.

## Servers
| What the server sends | |
| --- | --- |
| `RCL_PLUGINS_LEVEL` | 2 all plugins (as without the setting), 1 only reviewed ones, 0 none |
| `RCL_PLUGINS_WANTED` | `rclva 1.0.0, other 2.1.0`: the client tells a player who lacks them |
| `RCL_PLUGINS_TICKET` | a text for `server.ticket()`, different for each player |

A server has to know these to send them, as it does its other game settings. Ordinary 0.2.9 servers do not, so there all plugins work. In the RCL C++ server
`RCL_PLUGINS 0` (or 1, 2) sends the first; the other two have no server yet.

**Verified access has to be decided on the server.** Everything on a player's PC can be changed by that player, this client and its plugins included, and so can what
they say about themselves. So a plugin never says "this one is verified". It hands the server's ticket to your site, with the player's sign-in; the site decides and tells
the server. The two settings above are also only a wish: a changed client can ignore them.


## API 4 native typography and preference parity

API 2 and API 3 packages remain loadable and discoverable. API 4 is required for
`font-native.json`, which contains `{"file":"fonts/manrope.ttf"}`. The file must
be inside `fonts/`, have a `.ttf` extension and be a bounded TrueType/OpenType
font (maximum 4 MiB). DirectWrite rasterizes glyphs at integer pixel sizes;
rounded advances and pixel placement match the C++ client. Coverage is cached
in at most 16 MiB of RGBA texture pages with nearest sampling, and font metrics
are reset when disabled. Existing bitmap-only plugins retain their renderer.

A layout may specify `plain: true`: no row entrance or focus marker, while the
title keeps its source entrance. `menu.current()` includes `plain` and `loading`.
The styled browser uses the original activity trail during server discovery.

`.CAMERA_SMOOTHING_MS` is a virtual numeric menu field (10–1000), backed by
`1000 / CAMERA_CUSTOM_TURN_SPEED`. Camera preference changes update an active
camera without continuously undoing manual camera cycling or zoom. Explicit
camera preset application also reapplies its initial mode/FOV. Server camera
restrictions remain authoritative. `CAMERA_GLANCE_PRESETS` enables the five
optional `CAMERA_GLANCE_*` offset values; its default is off.

`.DISPLAY_FULLSCREEN`, `.DISPLAY_WINDOW_SIZE`, `.DISPLAY_ARMAGETRON_VSYNC` and
`.DISPLAY_MAX_FPS` hold a display draft. Entering Display resets the draft;
`apply` commits it, while leaving it uncommitted preserves live settings. The
resolution field includes desktop and the source's standard resolutions.

Changing a preset group no longer reapplies unrelated groups over manual edits.
`menu.preset(group)` reports a selected preset only while its stored numeric
values still match. Textures retain their supplied alpha, including the source
client's glass wall. Disabling a plugin retains the normal undo safeguards.

The Windows host requests per-monitor DPI awareness, with a fallback for older
systems. Physical Windows DPI, driver performance and input/audio feel still
need target-machine acceptance; a Wine capture does not establish those.

## API 5 scoreboard and sound presentation

API 2–4 packages remain supported. A package using these extensions must declare
`"api": 5` so an earlier executable rejects it before trying to run it.

`game.scoreboard()` (game permission) returns the current native score table as
`{players = {...}, teams = {...}}`. Player rows include `id`, `team_id`, `name`,
`colour`, `score`, `ping` (milliseconds), `alive`, `active` and `own`. Team rows
include `id`, `name`, `colour` and `score`. Away players are included. Team IDs,
not display names, identify membership. This is a snapshot of the currently
synced scores, not a ledger of events since the plugin started. It has no kill
or death totals. Existing `game.players()` behaviour is unchanged.

`draw.replace("explosions", true)` (hud permission) suppresses the visible
explosion geometry while the plugin runs. It does not alter deaths, wall holes,
physics, audio or stored settings. Passing false, stopping or disabling the
plugin restores the original rendering preference.

`sound.json` may select `"bank": "plugin"` to use its WAV files, in addition to
`original` and `silent`. Optional `game_gain` and `watched_turn_gain` numbers
(default 1, range 0–4) control positional game volume and the watched rider's
turn feedback. The turn gain is applied before the existing per-ear limit; game
gain is applied during mixing. Menu and explicit sound.play feedback are not
scaled by game_gain. Removing the bank restores unity gain. Preset sound banks
replace these values, so original/silent presets retain their default behaviour.

## API 6 graphics selectors

Packages using `.FLOOR_STYLE` or `.BIKE_FINISH` in menus.txt must declare
`"api": 6`. Earlier executables reject them before trying to build the menu.
`.FLOOR_STYLE` reads 0 for FLOOR_DETAIL 0 and 1 for every other value; writes
0 (clear) or 2 (textured) to FLOOR_DETAIL. `.BIKE_FINISH` reads 0 for a negative
TEXTURE_MODE_2 and 1 otherwise; writes -1 for solid and restores the positive
filter captured on menu entry for textured. Textured floor also restores its
entry filter. A nonpositive entry filter falls back to 9987, as in the source
graphics menu. Opening the menu does not alter real settings. These proxies
and temporary filter snapshots are not saved to user.cfg.

This companion client also changes the fresh MAX_FPS default to 360. Explicit
saved/imported caps still override it. The package loader and signed-catalogue
reader continue to accept APIs 2–5. See the
[full stock-to-release integration guide](https://github.com/jamie-legg/rcl-plugins/blob/ellis/aesthetics-plugin/docs/aesthetics-client-integration.md).
