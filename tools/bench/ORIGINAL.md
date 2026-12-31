# The original these benchmarks measure against

"The original" is Armagetron Advanced 0.2.9-sty+ct+ap, built by us from its source with the compiler's optimisation on.
It is not the official release file. This page says what we built, everything we changed, and what that may do to the numbers.

## Source
- Repository: https://github.com/ArmagetronAd/armagetronad
- Branch: `hack-0.2.8-sty+ct+ap`
- Commit: `3a04af0ec8fcb4fd8b82e0177badac2ad6b57816` (29 May 2026)
- The branch has two newer commits (September 2026). They change only `ePlayer.cpp`, texts and checks of chat commands.

## Every change
[original.patch](original.patch) is the complete difference: 8 files changed, 1 added. Nothing else is different.

| File | Change | Why | Can it change the speed? |
|---|---|---|---|
| `src/engine/ePath.cpp` | a variable called `open` is called `openHeap` | today's compiler finds two things of that name | no |
| `src/network/nSocket.cpp` | includes two Windows headers; calls `closesocket` by its name | same | no |
| `src/tools/tDirectories.cpp` | includes three Windows headers, undefines `DATADIR` before one | same | no |
| `src/thirdparty/particles/papi.h` | particle functions are part of the program, not of a DLL | it is linked in | no |
| `src/render/rConsoleCout.cpp` | leaves out running scripts with `fork`, which Windows does not have | the test server is built from the same source | no, server only |
| `src/engine/eSound.cpp` | music through SDL_mixer is left out | the library is not needed here; sound is off in the tests | no, sound is off |
| `src/render/refhook.h` (new) | the test hooks: press keys at set times, note times, hold a frame rate | measuring | see below |
| `src/render/rSysdep.cpp` | calls the hooks once per picture | measuring | see below |
| `src/tron/gCycle.cpp` | tells the hooks how often the own bike has turned; writes down where every player is drawn | measuring | see below |

What the hooks do in a test:
- **Frames a second:** once per picture the time is taken. Nothing waits, so this is as in play.
- **Turn key until the finished picture, start, start of a local game:** once per picture `glFinish`, which waits until the card has
  finished the picture. **This does slow the original down:** with it on it made about 1900 frames a second here, without it about
  2450. So the pictures are counted with it off. For the three other numbers both clients wait in the same way, ours in its `--bench` mode.
- **Graphics card, playing online:** the frame limit. The original has none of its own, so the hook waits after each picture until
  the next is due. In these measurements our client's `MAX_FPS` works the same way: wait, then read the keys, then draw.
- **Playing online:** up to 200 times a second one line per player goes to a file. Our client does the same with `--trace`.
- Outside a test each hook is one comparison per picture.

An earlier version of our tests pressed the original's key before its frame limit waited and ours after. That made "turn key until the
turn leaves the PC" look 3 ms better for us than it is. Now the keys come from outside both programs.

## Build
- `tools/bench/build-original.sh` does all of it, also the dedicated server the online tests use, from the same source.
- MSYS2, GCC 16.2.0, 64-bit, `-O2 -std=gnu++14 -fpermissive -w -fno-access-control`, stripped.
- Libraries: sdl12-compat 1.2.74 on SDL2 2.32.10, SDL_image 1.2.12, libxml2 2.15.3, libpng 1.6.58, the system's OpenGL.

**Different from the official Windows release** (looked at: 0.2.9.1.0 of 29 November 2020, and the project file `Armagetron.cbp`):
- The release is a 32-bit program made with a much older GCC (its linker is 2.22), also with `-O2`. Ours is 64-bit from a new GCC.
  That should make ours faster, if anything.
- The release uses the real SDL 1.2.14. Ours uses its replacement sdl12-compat, which passes everything on to SDL2.
  To see what the detour costs we also let the original show its pictures without SDL: 2129 and 1729 frames a second, against 1879 and
  1950 with it. That is no difference we could measure.
- The project file sets `-DDIRTY`, an older way to open the window beside SDL. Ours has only SDL's.
- We have not measured the official file in these tests. The hooks are not in it, so only what can be seen from outside could be compared.

## Settings
Both clients start from the same `player.cfg` (the original's defaults with a player name), the same camera and the lines
`run.py` adds: no vsync, no sound, 1280x720 in a window, original graphics settings. Neither reads anybody's own settings.
They run one after the other, and online at the same time; which one starts changes from run to run. They have a Windows desktop of
their own that is not on the screen. A run counts only if no game was open and nothing was being built on the PC. The table shows the
middle one of the runs; `results.json` has them all.

## How each number is measured
- **Program with its files:** ours is one file. For the original it is the installed folder of the official release 0.2.9.1.0, not our build:
  that brings the libraries of MSYS2 along and has 18 MB.
- **Start:** from the moment Windows is asked to start the program until its first finished picture.
- **Start a local game:** from the last key in the menu until the first picture with a bike in it.
- **Frames a second:** the average from 4.3 to 7.4 seconds after the start of the game, right after the countdown. The arena is large
  (size 2) and the bike turns left and right all the time, so that it is still alive at the end.
- **Turn key until the finished picture:** in the 3 seconds after that. The key is pressed right after a finished picture, about 20
  times; the time ends with the first finished picture in which the bike has turned.
- **Memory:** the most memory Windows ever gave the program (peak working set).
- **Graphics card:** `nvidia-smi`, five readings a second during those 6 seconds. It covers the whole card, not only the client.
- **Server list, joining:** by the test servers and the relay, from outside, so the same clock and the same rule for both.
- **The line** (`relay.py`): a program between client and server. It holds back every packet for half the ping each way plus
  a random bit (exponential with the stated average, at most six times that) and drops the stated share of the packets.
- **Turn key until the turn leaves the PC:** S and L are pressed from outside, as Windows would, at random moments. The time ends
  when the packet with the turn arrives at the relay. At 240 frames a second about 2 ms of it is waiting for the next picture.
- **Lag-o-meter (diamond):** what each client uses to draw it, written down while playing.
- **Drawn off their place:** the distance between where a client draws a player at a game time and where the server says that player was
  at that game time.
- **A lost turn:** the relay drops the first packet with every third turn. The time from that packet until the turn reaches the server.
  Our client sends every turn a second time in the next packet, on purpose, the original does not.

## Repeat it
In an MSYS2 with `base-devel git mingw-w64-x86_64-{gcc,autotools,sdl12-compat,SDL_image,libxml2,libpng,pkgconf}`:

    C:\msys64\usr\bin\bash.exe tools/bench/build-original.sh
    python tools/bench/run.py

`run.py` builds this client from the last commit, needs Python 3 and an NVIDIA card (for the card's rows), and takes about 15 minutes.
With `--rcl path\to\rcl.exe` it measures a file you downloaded.
