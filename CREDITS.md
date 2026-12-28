# Credits and licences

This client is a port of **Armagetron Advanced** 0.2.9 with the sty+ct+ap changes, and as a whole is under the
**GNU General Public License, version 2 or (at your option) any later version**; see [COPYING](COPYING). It comes without any warranty.

It is a separate project, not made or endorsed by the Armagetron Advanced team.

## Armagetron Advanced
Copyright (C) 2000 and later Manuel Moos and the Armagetron Advanced team; [AUTHORS](AUTHORS) is their list, unchanged.
Source: https://github.com/ArmagetronAd/armagetronad, branch `hack-0.2.8-sty+ct+ap`. The changes in that branch are by, among others,
Armanelgtron, Voodoo and Kyle, going by its commits.

Game rules, protocol, menus, texts and default settings were rewritten in Rust or converted from that source in 2026.

These files are taken over byte for byte, under the same licence:

| Here | There |
|---|---|
| `src/models/*.mod` | `models/` |
| `src/tex/*` | `textures/` |
| `src/snd/*` | `sound/` |

## Plugins that come with it
`plugins/modern-ui`: the aesthetics of Ellis's client at `7eb28e1d`, including its original artwork, recordings, replay and preset captures; [full credits](plugins/modern-ui/CREDITS.txt) and [asset manifest](plugins/modern-ui/ASSETS.json). Its font is Manrope, SIL Open Font License 1.1 ([OFL.txt](plugins/modern-ui/OFL.txt)).
Its sound effects are copied from the pinned source client; their source hashes and attribution are retained in the plugin.

## Lua 5.4.9
`src/lua`, Copyright (C) 1994-2026 Lua.org, PUC-Rio, MIT licence; the text is at the end of [src/lua/lua.h](src/lua/lua.h).
[src/lua/README.txt](src/lua/README.txt) lists what was left out and changed. `shim.c` is part of this client.

## Rust
The program contains the Rust standard library (MIT or Apache-2.0) and MinGW-w64's runtime parts (their own permissive licences).

Native font rasterization and aesthetics presentation are adapted from
37715/retrocycles (`7eb28e1d`), GPL-2.0-or-later. Bundled Manrope is under
OFL-1.1; the font licence and direct asset provenance are in plugins/modern-ui.
