# Retrocycles Aesthetics 0.4.2

The appearance of Ellis's current [Retrocycles client](https://github.com/37715/retrocycles),
without its account, profile, leaderboard, dashboard or queue features.
The plugin ID is `modern-ui`.

## Install and test

This version requires the **API 6 companion Rust client**. The stock API 2 client
and the earlier API 3/4/5 previews cannot render this package. They must not
be used to assess it. The older 0.3.0 and 0.3.1 packages were rejected adaptations.

- [Windows test bundle](https://github.com/jamie-legg/rcl-plugins/releases/download/modern-ui-v0.4.2/Retrocycles-Aesthetics-0.4.2-windows-x86_64.zip): extract into a new folder and run `rcl.exe`. The package is included and enabled.
- [Plugin only: modern-ui.rclp](https://github.com/jamie-legg/rcl-plugins/releases/download/modern-ui-v0.4.2/modern-ui.rclp): place in `plugins/` beside an API 6 `rcl.exe`.

With the skin enabled, plugin management is under **Settings → Plugins**, outside
games. Back and Escape close the current menu and keep the plugin installed.
Disable it with **Use This Plugin: Off**. Restart after replacing its package,
or use **Load Again** to rescan local files. **Find More** searches the signed
online catalogue; it does not scan Downloads. A `plugins/modern-ui/` development
folder takes precedence over `modern-ui.rclp` and should be moved aside when
testing a package.

Syn's signed catalogue still requires maintainer publication. This release does
not bypass catalogue signatures or server plugin restrictions.

## What changed

- Manrope is rasterized by DirectWrite at its actual pixel size. Integer placement
  and unfiltered glyph coverage replace stretched font atlases. The host requests
  per-monitor DPI awareness.
- Menu coordinates, text hierarchy, row/group spacing, entrance and focus timing
  follow the current C++ source. Plain settings pages do not animate their rows.
- The original recorded replay is drawn as geometry with the source sampling,
  ring, line widths and rider markers. No cross-fading trajectory screenshots.
- The source browser layout has search, bookmarks, sorting, server details and
  the original loading trail.
- Sound is one **modern / legacy / off** choice. All supplied sound files are
  existing source-client assets.
- Camera and wall galleries use the original previews, show pending/current
  state and work over a paused game. Applying a camera updates the active FOV
  and camera mode. Custom glance values and smoothing in milliseconds are wired.
- Choosing a sound or wall preset preserves manual camera edits. Display changes
  wait for Apply. HUD controls are under Camera Setup → HUD Settings.

The source is `7eb28e1d69f1f85f46f11c02a709e96c961b15bc` on `og-0.2.9-ui`,
verified on 2026-12-24. Its tree is identical to the previous `8a573fb0` checkout.
`ASSETS.json` records direct-copy asset provenance. The competitive prototype
remains separate under `prototypes/rcl-competitive`.

This is a test release, not a claim of complete client parity. The Rust client's
console retains its native layout with the new font. The
C++ Steam/settings import wizard is not ported. Physical Windows display/DPI,
audio output and mouse feel require testing on the target machine; Wine captures
and native functional tests are recorded separately.

## Build

Edit `src/modern-ui/*.lua`, then run:

```sh
python tools/build_modern_ui.py
python tools/test_aesthetics.py
python tools/rclp.py pack plugins/modern-ui dist
```

The native `--plugin-check` is authoritative for asset validation. The companion
host source is in [jamie-legg/armagetronad-rust](https://github.com/jamie-legg/armagetronad-rust/tree/ellis/aesthetics-parity).

## Changes in 0.4.1

- The source scoreboard replaces the native table, using current server scores,
  team IDs, team colours, ping and player states. Kills/deaths are omitted: the
  protocol does not provide complete match death totals when joining late, and
  points cannot safely be converted into kills across server scoring rules.
- Visual explosions are suppressed while the plugin runs. This does not change
  the simulation, wall holes or server scoring, or overwrite EXPLOSION in user.cfg.
- Menu text is 25% larger than 0.4.0. The main play label keeps its larger size
  in both normal and small font modes; compact row spacing is retained.
- Modern game audio gains 6 dB relative to unchanged menu feedback. The source
  client's fourfold watched-rider turn gain is restored before spatial limiting.
  Legacy and off remain available, and source WAV assets are unchanged.
- Settings → Visuals → Camera setup includes a saved, live minimap toggle.
  Server restrictions on minimaps still apply.

For an existing 0.4.0 or 0.4.1 installation, close the game and replace both rcl.exe and
plugins/modern-ui.rclp from the new bundle. Keep your existing user.cfg and other
settings files. For a friend, send the full bundle and extract into a new folder;
no compiler, libraries or manual host patches are needed to run it.

See [0.4.1 validation](https://github.com/jamie-legg/rcl-plugins/blob/ellis/aesthetics-plugin/docs/aesthetics-0.4.1-validation.md).

## Changes in 0.4.2

- Floor style and bike finish show clear/textured and solid/textured immediately,
  including imported/default detail and filter values. Opening the menu does not
  rewrite those preferences; toggling preserves the source texture-filter rules.
- The companion client's fresh FPS cap is 360, also with the plugin disabled.
  Existing saved/imported caps are preserved. To change an existing profile, use
  Settings → Visuals → Display → Frame rate limit → 360 → Apply.
- API 6 supplies the semantic graphics selectors. Upgrade both executable and
  package from earlier previews; older clients reject the package explicitly.

For Jamie/Syn, the [complete integration guide](https://github.com/jamie-legg/rcl-plugins/blob/ellis/aesthetics-plugin/docs/aesthetics-client-integration.md)
details every cumulative client change, every plugin responsibility, build and
acceptance steps, and signed-catalogue publication. The release includes an
exact stock-to-release patch, full file inventory and corresponding source.
Once that host support is released in the standard client, users need only copy
modern-ui.rclp into plugins/, Load Again and enable it. Stock API 2 has not yet
received those changes. See [0.4.2 validation](https://github.com/jamie-legg/rcl-plugins/blob/ellis/aesthetics-plugin/docs/aesthetics-0.4.2-validation.md).
