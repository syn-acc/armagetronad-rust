# Development log

## 2026-12-24

- **RCL-525:** API 5 supplies the complete native scoreboard snapshot to skins,
  optional explosion-geometry suppression and separate game/turn sound gains.
  Aesthetics 0.4.1 uses these for the source scoreboard without uncertain K/D,
  larger menu text, modern sound balance and a live camera minimap toggle.
  API 2–4 remain supported. Simulation, packets and input timing are unchanged.

- **RCL-525:** Separate aesthetics from competitive functionality. Add API 4
  DirectWrite typography, source layout/motion and loading presentation, live
  camera/glance preferences, display drafts and independent preset application.
  Reference: `37715/retrocycles` at `7eb28e1d`; upstream Rust base: `ba14b077`.
  Native tests and actual executable captures are documented in the standalone
  plugin repository. Windows hardware acceptance and maintainer publication
  remain separate from these checks.

- **RCL-525:** Port Ellis's competitive interface at `8a573fb0` to `modern-ui`,
  with the original assets, replay, typography, menus, galleries, sounds, HUD
  and personal pages. Add opt-in API 3 presentation hooks and package the
  companion Windows client for local review. Validation evidence and remaining
  native Windows acceptance checks are in
  [competitive-ui-validation.md](competitive-ui-validation.md).

## 2026-12-24 — RCL-525 / Aesthetics 0.4.2

API 6 adds source-equivalent floor/bike selectors for existing native values,
without normalizing settings just by opening the menu. Fresh MAX_FPS is 360;
saved caps remain intact. The complete cumulative integration guide and exact
stock-to-release patch/inventory are distributed with plugin release 0.4.2.
