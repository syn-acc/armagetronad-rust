# Armagetron Advanced v0.2.9-r

This branch is the **RCL-525 API 6 aesthetics test host**, based on upstream
`ba14b077`. It supplies the native text and preference support needed by
[Retrocycles Aesthetics 0.4.2](https://github.com/jamie-legg/rcl-plugins).
It is a companion preview, not an upstream client release.
[Complete client/plugin integration handoff](https://github.com/jamie-legg/rcl-plugins/blob/ellis/aesthetics-plugin/docs/aesthetics-client-integration.md).
Fresh profiles default to 360 FPS; saved caps are preserved.

A client for the light-cycle game [Armagetron Advanced](https://www.armagetronad.org), for Windows: the 0.2.9 sty+ct+ap client rebuilt small in Rust (the r).
It plays on the same servers as the original, and alone against computer players. It is one program file without an installer.
A separate project, not made by the Armagetron Advanced team. It is young: expect bugs, and please report them.

[Build it](#build-and-test) · [Plugins](PLUGINS.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Credits and licences](CREDITS.md)

Start `rcl.exe` from a folder of its own; it keeps its files there. Windows may warn about it because it is not signed.

Menus, texts, font, gauges, minimap, console, cameras, arena, cycles, walls and sounds follow the source of
Armagetron Advanced 0.2.9-sty+ct+ap and use its own pictures, models and sounds.

**Settings and keys.** The first start takes the original's defaults (its cursor keys set; the camera is this client's own), then every setting and key of the same name from
`%APPDATA%\Armagetron Experimental\config\user_3_1_utf8.cfg`, if that file exists. It is only read, never changed.
The camera is not in that file, so its settings (back, rise, pitch, field of view, glances) and the floor's colour come once from `settings_visual.cfg` and
`autoexec.cfg` in Experimental's own `config` folder. To read them again, set `CAMERA_IMPORTED 0` in `user.cfg`.
Afterwards the client keeps its own `user.cfg` next to the program. Delete that file to start over.

**Logins.** Players, Player Settings has the global ID and automatic login; Authentication in the in-game menu or `/login` in chat
logs in by hand. Passwords are kept only as you choose in the login menu, as hashes, in this client's own `user.cfg`: do not share
that file once you store one. Passwords stored by another client are not taken over.

`rcl.exe host:port` joins a server straight away.

## Other files, next to the program
- `settings.cfg`: Armagetron settings for local games, such as `CYCLE_RUBBER 5` or `MAP_FILE ...`.
- `maps/`: `.aamap.xml` files in their usual folders. Maps from servers are kept here too.
- `screenshots/`: made by the screenshot key.

- `plugins/`: plugins, one file or folder each. [PLUGINS.md](PLUGINS.md) says how to make them; `samples/` has three. Two come with the game, both off: [Retrocycles Aesthetics](plugins/modern-ui/README.md) (`modern-ui`, API 6) and `rclva`, a preview. With none on, the original appearance is used. The fresh FPS default and DPI handling are client changes described above.

## Not in it
Left out on purpose: split screen with players 2 to 4, and hosting a game for others. Playing alone against computer players stays.

Not there (yet): moviepack, other languages, subcultures, first setup, tooltips,
recordings, controllers, the output rate setting, downloading a server's settings and config files, Linux and Mac.
Screen settings that no longer do anything (colour depth, Z buffer, check errors, resolution switching) are left out of the menu.
The computer players carry the original names and colours but think with simpler rules of their own.

## Size and speed, against the original
The original is 0.2.9-sty+ct+ap, built from source with the compiler's optimisation on. What was changed in it for the tests, and how
each number is measured, is in [tools/bench/ORIGINAL.md](tools/bench/ORIGINAL.md). `python tools/bench/run.py` measures everything again;
[results.json](tools/bench/results.json) has every single run.

<!-- benchmarks -->
Build 877b03d, measured on 2026-12-24, 3 runs each, middle value. PC: Intel Core i9-10900K, RTX 3090, Windows 11 Pro.
"Same" means within 5%, or that the runs of both overlap.

**Speed.** Playing alone against computer players in a large arena, 1280x720, no frame limit, no vsync, no sound.

| | This client | Original | |
|---|---|---|---|
| Program with its files and plugins; original: the official release | 2.7 MB | 7.8 MB | better |
| Start until the first picture | 414 ms | 463 ms | better |
| Start a local game, 1 opponent | 3 ms | 19 ms | better |
| Start a local game, 15 opponents | 11 ms | 23 ms | better |
| Frames a second, 1 opponent | 4892 | 2351 | better |
| Frames a second, 15 opponents | 2638 | 2034 | better |
| Turn key until the finished picture, 1 opponent | 0.34 ms | 0.57 ms | better |
| Turn key until the finished picture, 15 opponents | 0.57 ms | 0.67 ms | better |
| Memory at most | 99 MB | 105 MB | better |

**What the plugin Modern UI costs.** The same, with the plugin Modern UI switched on in this client. The original has no plugins: its numbers are those above.

| | This client | Original | |
|---|---|---|---|
| Start until the first picture | 651 ms | 463 ms | worse |
| Frames a second, 1 opponent | 3506 | 2351 | better |
| Frames a second, 15 opponents | 1980 | 2034 | same |
| Turn key until the finished picture, 1 opponent | 0.44 ms | 0.57 ms | better |
| Memory at most | 123 MB | 105 MB | worse |

**Graphics card.** As under Speed with 1 opponent, both held at 240 frames a second. The card's own readings, five a second, while riding.

| | This client | Original | |
|---|---|---|---|
| Card busy | 15% | 19% | better |
| Card's clock | 210 MHz | 210 MHz |  |
| Power | 26 W | 27 W | same |

**Server list.** A test master server with 110 servers, each answering after 40 ms; one in eleven never answers. Seconds from the first word to the master.

| | This client | Original | |
|---|---|---|---|
| First time: whole list received | 0.5 s | 1.5 s | better |
| First time: every living server shown | 0.8 s | 4.5 s | better |
| Next start: every living server shown | 0.6 s | 4.3 s | better |

**Joining a server.** An empty test server 40 ms away. Seconds from the client's first packet.

| | This client | Original | |
|---|---|---|---|
| Until the whole game is received | 0.3 s | 1.2 s | better |
| Until the bikes are there (the server decides) | 1.9 s | 2.1 s | better |

**Playing online.** Both clients at once on one test server with 7 computer players, each over a line of 105 ms with 4 ms jitter that loses 1% of the packets; 240 frames a second. No verdict on where players are drawn: a few centimetres are about 1 ms of riding, and each client notes its places with code of its own.

| | This client | Original | |
|---|---|---|---|
| Turn key until the turn leaves the PC | 2.5 ms | 2.1 ms | same |
| Same, 9 of 10 are faster than | 3.9 ms | 4.1 ms | same |
| Lag-o-meter (diamond) of the others, in ms of travel | 75 ms | 76 ms | same |
| Others drawn off their place on the server, middle | 0.03 m | 0.06 m |  |
| Same, 9 of 10 are closer than | 0.39 m | 0.35 m |  |
| Same, 99 of 100 are closer than | 2.75 m | 3.04 m |  |
| Own bike drawn off its place, 9 of 10 are closer than | 0.03 m | 0.06 m |  |
| Walls behind the others drawn crooked, share of the time | 0.0% | 0.0% | same |
| Ping shown | 139 ms | 151 ms |  |

**When a turn gets lost.** The same line, but the first packet with every third turn is lost on purpose.

| | This client | Original | |
|---|---|---|---|
| A lost turn reaches the server after | 78 ms | 243 ms | better |
| For comparison: a turn that is not lost | 62 ms | 65 ms | same |
<!-- end of benchmarks -->

A turn is sent a second time in the next packet, about 17 ms later, on purpose: when a packet gets lost the turn is late by that much and
not by the time it takes to notice the loss. The copy has the same message number, so the server uses only the first to arrive.

Plugins made the program bigger: it was 1.65 MB before them. Its speed did not change.

Without a frame limit both clients draw as many pictures as they can, and the graphics card's power then grows with the size of the window.
Read from the card while riding on a local test server, each client by itself, for 18 seconds; two numbers are two rides:

| Window, no limit | This client | Original |
|---|---|---|
| 1280x720 | 41 to 44 W | 41 to 42 W |
| 1920x1200 | 50 and 79 W | 49 W |
| 5120x1440 | 174 and 216 W | 141 W |

At the largest size this client uses more than the original. A limit changes that: at 5120x1440 it used 43 W at 1,000 frames a second, 37 W
at 480 and 30 W at 240. `MAX_FPS 240` in `user.cfg` or the console sets a limit (0: none, as it comes); at 240 a key shows up to 4 ms later.

## Build and test
You need 64-bit Windows and two things:

1. [Rust](https://rustup.rs) with the GNU toolchain: `rustup toolchain install stable-x86_64-pc-windows-gnu`
2. A `gcc` for the plugins' script language, Lua 5.4 in `src/lua`: install [MSYS2](https://www.msys2.org), then in its shell `pacman -S mingw-w64-x86_64-gcc`.
   It is found by itself in `C:\msys64`; name another one by its path in `RCL_CC`.

Then, in this folder:

```
cargo +stable-x86_64-pc-windows-gnu build --release
cargo +stable-x86_64-pc-windows-gnu test --release
```

The program is `target\release\rcl.exe`. It needs no other file. No crates are used, so nothing else is downloaded.

For testing without a window:

`python src/plug/test/packages.py folder`, then the tests with `RCL_PACKAGES=folder`, also reads a few hundred damaged plugins.
`rcl.exe --nettest host:port seconds` rides on a server without a window.
`rcl.exe --shot file.bmp seconds [--menu]` makes a picture without showing a window.
`--script "0.5 k13;0.8 thi"` presses keys on that hidden window, `--trace file` notes where every player is drawn.
`rcl.exe --bench file` rides for a few seconds and writes how long each step took.

## Licence
GPL-2.0-or-later, as a port of Armagetron Advanced; see [COPYING](COPYING) and [CREDITS.md](CREDITS.md).
