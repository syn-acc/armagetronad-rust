//! What a plugin brings besides a script: pictures, sounds, texts, menus, colours and presets.
use super::{pack::*, Plugin};
use crate::{arena, audio, binds, cfg::{self, Cfg}, menu, render::Renderer};
use std::collections::BTreeSet;

pub const PICTURES: [&str; 13] = ["font", "font_extra", "font_s", "floor", "floor_a", "floor_b", "rim_wall", "dir_wall", "sky", "shadow", "title", "cycle_body", "cycle_wheel"];
pub const SOUNDS: [&str; 6] = ["engine", "turn", "spark", "explosion", "menu_move", "menu_choose"];
const DO: [&str; 19] = ["back", "start", "reset", "leave", "quit", "internet", "lan", "save", "load", "defaults", "apply", "about", "team", "spectate", "auth", "vote", "mute", "kick", "plugins"];

fn number(s: &str) -> Option<f64> { s.parse().ok().filter(|x: &f64| x.is_finite() && x.abs() < 1e6) }
/// Settings a preset may change: how the game looks and sounds, nothing about the player, their net or their window.
fn preset_may(k: &str) -> bool {
    const START: [&str; 13] = ["CAMERA_", "ALLOW_CAM_1_", "TEXTURE_MODE_", "SHOW_", "FLOOR_", "CONSOLE_", "HUD_MAP", "SPEED_GAUGE_", "BRAKE_GAUGE_", "RUBBER_GAUGE_", "SCORE_", "FASTEST_", "ALIVE_"];
    const NAMED: [&str; 23] = ["PING_SIZE", "PING_LOCX", "PING_LOCY", "CM_LOCY", "START_FOV_1", "START_CAM_1", "CAMCENTER_1", "CAMWOBBLE_1", "AUTO_INCAM_1", "SMART_GLANCE_CUSTOM_1", "HIGH_RIM", "UPPER_SKY", "LOWER_SKY", "SKY_WOBBLE", "EXPLOSION", "SPARKS", "INFINITY_PLANE", "RIM_WALL_STRETCH_X", "RIM_WALL_STRETCH_Y", "GRID_SIZE", "WRAP_MENU", "TEXT_OUT", "SOUND_SOURCES"];
    k != "CAMERA_IMPORTED" && (NAMED.contains(&k) || START.iter().any(|p| k.starts_with(p)))
}
/// What no plugin may set, permission or not: who the player is, their logins, whom they trust, their ports, and the rules for plugins.
fn never(k: &str) -> bool {
    const START: [&str; 5] = ["BOOKMARK_", "FRIEND_", "PORT_", "RCL_PLUGIN", "PASSWORD"];
    const NAMED: [&str; 11] = ["PLAYER_1", "TEAMNAME_1", "USER_1", "AUTO_LOGIN_1", "STEALTH_1", "MASTER_SERVER", "LAN_ADDRESS", "CLIENT_PORT", "CAMERA_IMPORTED", "KEYS_IMPORTED", "LANGUAGE_FIRST"];
    NAMED.contains(&k) || START.iter().any(|p| k.starts_with(p))
}
/// An instant chat a plugin brings: words, or one of the few commands that only say something.
fn chat_ok(v: &str) -> bool {
    let w = v.trim_start();
    v.chars().count() <= 150 && !v.chars().any(|c| c.is_control() || c as u32 > 255) && (!w.starts_with('/') || ["/me ", "/team ", "/t ", "/shout "].iter().any(|p| w.starts_with(p)))
}
/// The value a setting gets, if a preset may give it that. The second is whether that needs the permission `config`.
fn value(known: &Cfg, k: &str, v: &str) -> Result<(String, bool), String> {
    let chat = k.strip_prefix("INSTANT_CHAT_STRING_1_").is_some_and(|n| n.parse::<u32>().is_ok_and(|n| (1..=25).contains(&n)));
    if !(known.has(k) || chat) || never(k) { return Err(format!("a preset cannot set {}", plain(k, 40))) }
    if chat { return if chat_ok(v) { Ok((v.into(), true)) } else { Err("this cannot be an instant chat".into()) } }
    if k == "WINDOW_SIZE" { return if v.split_once('x').is_some_and(|(a, b)| [a, b].iter().all(|n| n.trim().parse::<u32>().is_ok_and(|n| (320..=16384).contains(&n)))) { Ok((v.into(), true)) } else { Err("a size is 1280 x 720".into()) } }
    if number(v).is_none() { return Err("the value is not a number".into()) }
    Ok((v.into(), !preset_may(k)))
}
type Preset = (Vec<(String, String)>, Vec<(u16, String)>);
/// `presets/<name>/settings.cfg`: the settings and the keys in it.
fn preset(b: &[u8], config: bool) -> Result<Preset, String> {
    let (known, mut o) = (Cfg::new(), (vec![], vec![]));
    for (i, l) in String::from_utf8_lossy(b).lines().enumerate() {
        let l = l.split('#').next().unwrap_or("").trim();
        if l.is_empty() { continue }
        let bad = |w: &str| format!("line {}: {w}", i + 1);
        if l.starts_with("KEYBOARD ") { o.1.push(binds::read(l).filter(|b| !b.1.starts_with("PLUGIN:")).ok_or(bad("not a key of the game"))?); continue }
        let (k, v) = l.split_once(char::is_whitespace).ok_or(bad("no value"))?;
        let (v, more) = value(&known, k, v.trim()).map_err(|e| bad(&e))?;
        if more && !config { return Err(bad(&format!("{} needs the permission config", plain(k, 40)))) }
        o.0.push((k.into(), v));
    }
    Ok(o)
}
/// menus.txt of a plugin: the client's own format, so every line is held to what the client's reader expects.
fn menus(b: &[u8]) -> Result<String, String> {
    let (known, mut o, mut inside) = (Cfg::new(), String::new(), false);
    for (i, l) in String::from_utf8_lossy(b).lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') { continue }
        let mut w: Vec<&str> = l.split(' ').collect();
        let id = |s: &str| !s.is_empty() && s.len() <= 40 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
        if ["game", "!game", "local", "net"].contains(w.last().unwrap()) { w.pop(); }
        let set = |k: &str| known.has(k);
        let ok = !w.is_empty() && w.iter().all(|x| !x.is_empty()) && (w[0] == "=" || inside) && match (w[0], w.len()) {
            ("=", 3) => id(w[1]) && !w[1].starts_with("plug"), ("=", 4) => id(w[1]) && !w[1].starts_with("plug") && number(w[3]).is_some_and(|x| x.abs() <= 1.0),
            (">", 3) => id(w[1]), ("gap", 1) => true,
            ("corner", 4) => w[1].strip_prefix("plug:").and_then(|p| p.split_once(':')).is_some_and(|(a, b)| id_ok(a) && key_ok(b)),
            ("!", 4) => DO.contains(&w[1]) || w[1].strip_prefix("looks:").is_some_and(id_ok) || w[1].strip_prefix("plug:").is_some_and(|p| { let (a, b) = p.split_once(':').unwrap_or((p, "")); id_ok(a) && (b.is_empty() || key_ok(b)) }),
            ("t", 4) => set(w[1]), ("c", 4) => w[1].starts_with("COLOR_") && set(w[1]), ("w", 4) => ["WINDOW_SIZE",".DISPLAY_WINDOW_SIZE"].contains(&w[1]),
            ("x" | "C", 5) => set(w[1]) && w[2].parse::<usize>().is_ok_and(|n| (1..=1000).contains(&n)),
            ("i" | "r", 7) => set(w[1]) && matches!((number(w[2]), number(w[3]), number(w[4])), (Some(a), Some(b), Some(s)) if a < b && s > 0.0),
            ("q", 5) => id_ok(w[1]) && key_ok(w[2]),
            ("v", 6..=45) => id_ok(w[1]) && key_ok(w[2]) && w[5..].iter().all(|x| x.split_once(':').is_some_and(|(v,k)| key_ok(v) && key_ok(k))),
            ("p", 6..=45) => id_ok(w[1]) && key_ok(w[2]) && w[5..].iter().all(|x| x.split_once(':').is_some_and(|(v, k)| key_ok(v) && key_ok(k))),
            ("s", 5..=60) => set(w[1]) && w[4..].iter().all(|x| x.split_once(':').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())),
            _ => false,
        };
        if !ok { return Err(format!("line {} is not a line of a menu: {}", i + 1, plain(l, 60))) }
        inside = true;
        o += l; o.push('\n');
    }
    Ok(o)
}
/// All that is checked when a plugin is read, beyond pack::info. Returns the names of its presets.
pub fn check(f: &Files, config: bool) -> Result<Vec<String>, String> {
    let mut names = BTreeSet::new();
    for (n, b) in f {
        let of = |e: String| format!("{n}: {e}");
        let base = match n.strip_prefix("presets/") { Some(r) => { let (p, rest) = r.split_once('/').ok_or(of("a preset is a folder".into()))?; if p.len() > 40 { return Err(of("a name of 40 letters at most".into())) } names.insert(p.to_string()); rest } None => n };
        if base == "settings.cfg" && n != base { preset(b, config).map_err(of)?; }
        if n == "menus.txt" { menus(b).map_err(of)?; }
        if let Some(m) = base.strip_prefix("models/") {
            let i = arena::MODELS.iter().position(|n| m.strip_prefix(n).is_some_and(|e| e == ".obj" || e == ".mod")).ok_or(of("the game has no such model".into()))?;
            arena::shape(i, m, b).map_err(of)?;
        }
        // a name with a slip in it would do nothing, without a word
        if base.strip_prefix("textures/").is_some_and(|t| !t.strip_suffix(".png").is_some_and(|t| PICTURES.contains(&t))) || base.strip_prefix("sound/").is_some_and(|t| n != base && !t.strip_suffix(".wav").is_some_and(|t| SOUNDS.contains(&t))) { return Err(of("the game has no such picture or sound".into())) }
    }
    if names.len() > 40 { return Err("it has more than 40 presets".into()) }
    Ok(names.into_iter().collect())
}
/// Which file each part comes from now, to see what changed.
#[derive(Default)]
pub struct Look { from: std::collections::BTreeMap<String, String>, style: Style, own: bool }

/// Later plugins win over earlier ones, and a preset over the rest of its plugin.
pub fn apply(l: &mut Look, all: &[&Plugin], cfg: &Cfg, r: &mut Renderer) {
    let find = |name: &str| all.iter().rev().find_map(|p| {
        p.chosen(cfg).into_iter().rev().map(|c| format!("presets/{c}/{name}")).chain([name.to_string()]).find_map(|n| p.files.get(&n).map(|b| (format!("{} {} {n}", p.host.info.id, p.sha), b)))
    });
    let mut now = std::collections::BTreeMap::new();
    for (i, n) in PICTURES.iter().enumerate() {
        let f = find(&format!("textures/{n}.png"));
        if f.as_ref().map(|f| &f.0) != l.from.get(*n) {
            let p = f.as_ref().and_then(|f| png(f.1).ok());
            // Preserve the provided texture, including the source glass-wall alpha.
            r.skin(i, p)
        }
        if let Some(f) = f { now.insert(n.to_string(), f.0); }
    }
    let bank = find("sound.json");
    let changed_bank = bank.as_ref().map(|f| &f.0) != l.from.get("sound_bank");
    let mode = bank.as_ref().and_then(|f| sound_bank(f.1).ok());
    if changed_bank { audio::balance(mode.map_or(1.0, |m| m.game_gain), mode.map_or(1.0, |m| m.watched_turn_gain)); }
    for (i, n) in SOUNDS.iter().enumerate() {
        let f = find(&format!("sound/{n}.wav"));
        if changed_bank || f.as_ref().map(|f| &f.0) != l.from.get(*n) {
            audio::skin(i, match mode.map(|m|m.kind) { Some("original") => None, Some("silent") => Some((vec![0.0; 32], 22050.0)), _ => f.as_ref().and_then(|f| wav(f.1).ok()) })
        }
        if let Some(f) = f { now.insert(n.to_string(), f.0); }
    }
    if let Some(bank) = bank { now.insert("sound_bank".into(), bank.0); }
    for (i, n) in arena::MODELS.iter().enumerate() {
        let f = [".obj", ".mod"].iter().find_map(|e| find(&format!("models/{n}{e}")));
        if f.as_ref().map(|f| &f.0) != l.from.get(&format!("model {n}")) { r.shape(i, f.as_ref().and_then(|f| arena::shape(i, &f.0, f.1).ok())) }
        if let Some(f) = f { now.insert(format!("model {n}"), f.0); }
    }
    r.arena = find("arena.json").and_then(|f| arena::read(f.1).ok()).map(std::rc::Rc::new);
    l.from = now;
    let mut words = vec![];
    let (mut table, mut style) = (String::new(), Style::default());
    for p in all {
        if let Some(b) = p.files.get("language.txt") { words.extend(language(b).unwrap_or_default()) }
        if let Some(b) = p.files.get("menus.txt") { table += &menus(b).unwrap_or_default() }
        for n in std::iter::once("style.json".to_string()).chain(p.chosen(cfg).into_iter().map(|c| format!("presets/{c}/style.json"))) { if let Some(s) = p.files.get(&n).and_then(|b| super::pack::style(b).ok()) { for (k, c) in s.colors { style.colors.retain(|x| x.0 != k); style.colors.push((k, c)) } style.mouse = s.mouse.or(style.mouse); style.left = s.left.or(style.left); style.proportional = s.proportional.or(style.proportional); style.rows = s.rows.or(style.rows); style.lower = s.lower.or(style.lower); style.sliders = s.sliders.or(style.sliders); style.heading = s.heading.or(style.heading); style.edge = s.edge.or(style.edge); style.layout = s.layout.or(style.layout); style.screens.extend(s.screens); style.subtitle = s.subtitle.or(style.subtitle); } }
    }
    // the letters' widths come from the pictures of the font that counts now
    crate::text::proportional(if style.proportional == Some(true) { r.fonts([0, 1].map(|i| find(&format!("textures/{}.png", PICTURES[i])).and_then(|f| png(f.1).ok()))) } else { None });
    let metrics = if style.proportional == Some(true) { find("font.json").and_then(|f| font_metrics(f.1).ok()) } else { None };
    r.font_sampling(metrics.is_some());
    crate::text::font_metrics(metrics);
    let native=if style.proportional==Some(true) {
        all.iter().rev().find_map(|p| {
            let path=super::pack::native_font(p.files.get("font-native.json")?).ok()?;
            let bytes=p.files.get(&path)?;
            Some((format!("{} {} {path}",p.host.info.id,p.sha),bytes.as_slice()))
        })
    } else {None};
    crate::native_font::install(native.as_ref().map_or("",|f| &f.0),native.as_ref().map(|f| f.1));
    let own = words.is_empty() && table.is_empty() && style == Style::default();
    if own && l.own { return }
    l.own = own;
    cfg::speak(words);
    menu::lay(&table);
    menu::dress(&style);
    l.style = style;
}

// ---- presets: the settings of the one chosen, and how it was before ----
fn list(b: &[(u16, String)]) -> String { b.iter().map(|(c, a)| format!("{c}={a}")).collect::<Vec<_>>().join(",") }
/// Puts back what the plugin's preset changed, except what the player has changed again since.
pub fn undo(file: &std::path::Path, cfg: &mut Cfg) {
    let Ok(t) = std::fs::read_to_string(file) else { return };
    for l in t.lines() {
        let w: Vec<&str> = l.split('\t').collect();
        let [k, old, new] = w[..] else { continue };
        if k == "KEYBOARD" { if list(&cfg.binds) == new { cfg.binds = old.split(',').filter_map(|b| b.split_once('=')).filter_map(|(c, a)| Some((c.parse().ok()?, a.to_string()))).collect() } }
        else if !never(k) && cfg.s(k) == cfg::read(new) { cfg.set(k, &cfg::read(old)) }
    }
    let _ = std::fs::remove_file(file);
}
/// A selected preset is current only while its numeric settings still match.
pub fn matches(p: &Plugin, name: &str, cfg: &Cfg) -> bool {
    p.files.get(&format!("presets/{name}/settings.cfg")).and_then(|b| preset(b,p.host.info.may("config")).ok()).is_none_or(|(set,keys)| {
        set.iter().all(|(k,v)| number(v).zip(number(cfg.s(k))).is_some_and(|(a,b)| (a-b).abs()<0.00001) || cfg.s(k)==v)
            && keys.iter().all(|b| cfg.binds.contains(b))
    })
}
/// Change one group without reapplying other groups over the player's edits.
pub fn choose_group(p: &Plugin, old: &str, new: &str, group: &str, file: &std::path::Path, cfg: &mut Cfg) {
    let changed: BTreeSet<String> = old.split('|').chain(new.split('|')).filter(|n| super::group(n).0==group)
        .filter_map(|n| p.files.get(&format!("presets/{n}/settings.cfg")))
        .filter_map(|b| preset(b,p.host.info.may("config")).ok())
        .flat_map(|(s,k)| s.into_iter().map(|(k,_)| k).chain((!k.is_empty()).then(|| "KEYBOARD".to_string()))).collect();
    let log=std::fs::read_to_string(file).unwrap_or_default();
    let (affected,unaffected): (Vec<_>,Vec<_>)=log.lines().partition(|l| l.split('\t').next().is_some_and(|k| changed.contains(k)));
    let _=std::fs::write(file,affected.join("\n"));
    let selected=new.split('|').filter(|n| super::group(n).0==group).collect::<Vec<_>>().join("|");
    choose(p,&selected,file,cfg);
    let next=std::fs::read_to_string(file).unwrap_or_default();
    let log=unaffected.into_iter().chain(next.lines()).collect::<Vec<_>>().join("\n");
    if log.is_empty() { let _=std::fs::remove_file(file); } else { let _=std::fs::write(file,log+"\n"); }
}
pub fn choose(p: &Plugin, name: &str, file: &std::path::Path, cfg: &mut Cfg) {
    undo(file, cfg);
    let (mut set, mut keys) = (vec![], vec![]);
    for n in name.split('|') { if let Some((s, k)) = p.files.get(&format!("presets/{n}/settings.cfg")).and_then(|b| preset(b, p.host.info.may("config")).ok()) { set.extend(s); keys.extend(k) } }
    let mut o = String::new();
    for (k, v) in set { let old = cfg.s(&k).to_string(); if old != v && !old.contains('\t') { cfg.set(&k, &v); o += &format!("{k}\t{}\t{}\n", cfg::write(&old), cfg::write(&v)) } }
    if !keys.is_empty() {
        let old = list(&cfg.binds);
        // the preset says where its actions are; keys it does not speak of stay
        cfg.binds.retain(|b| !keys.iter().any(|k| k.0 == b.0 || k.1 == b.1));
        cfg.binds.extend(keys);
        cfg.binds = binds::complete(std::mem::take(&mut cfg.binds));
        o += &format!("KEYBOARD\t{old}\t{}\n", list(&cfg.binds));
    }
    if !o.is_empty() { let _ = std::fs::write(file, o); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_games_own_menus_pass_and_bad_ones_do_not() {
        let own: String = include_str!("../menus.txt").lines().filter(|l| !l.starts_with("! connect:")).map(|l| l.to_string() + "\n").collect();
        assert_eq!(menus(own.as_bytes()).unwrap(), own);
        for l in ["> play x", "= main", "= a b\n!", "= a b\n! connect:1 a b", "= a b\nt NOBODY a b", "= a b\ni SPARKS 2 1 1 a b", "= a b\ni SPARKS 0 nan 1 a b", "= a b\ni SPARKS 0 9 0 a b", "= a b\ns SPARKS a b", "= a b\ns SPARKS a b c", "= a b\nt  SPARKS a b", "= a b\nw SPARKS a b", "= plugins b", "= a b c", "= a b\n! plug:X a b", "= a b\nt SPARKS a game", "game", "= game"] { assert!(menus(l.as_bytes()).is_err(), "{l}") }
        assert!(menus(b"= main t\n! plug:my-ui:page a b\n! plugins a b net\n").is_ok());
    }
    #[test] fn preset_groups_preserve_manual_edits_and_restore_independently() {
        let mut p=Plugin::default();
        p.files=std::rc::Rc::new([
            ("presets/camera.high/settings.cfg".into(),b"START_FOV_1 50\nCAMERA_CUSTOM_RISE 34\n".to_vec()),
            ("presets/wall.neon/settings.cfg".into(),b"TEXTURE_MODE_1 -1\n".to_vec())].into());
        let file=std::env::temp_dir().join(format!("rcl-group-undo-{}",std::process::id()));
        let mut cfg=Cfg::new(); let original=cfg.s("TEXTURE_MODE_1").to_string();
        choose_group(&p,"","camera.high","camera",&file,&mut cfg);
        assert!(matches(&p,"camera.high",&cfg));
        cfg.set("START_FOV_1","105"); assert!(!matches(&p,"camera.high",&cfg));
        choose_group(&p,"camera.high","camera.high|wall.neon","wall",&file,&mut cfg);
        assert_eq!(cfg.f("START_FOV_1"),105.0); assert_eq!(cfg.i("TEXTURE_MODE_1"),-1);
        undo(&file,&mut cfg);
        assert_eq!(cfg.f("START_FOV_1"),105.0); assert_eq!(cfg.s("TEXTURE_MODE_1"),original);
    }
    #[test] fn a_preset_comes_and_goes() {
        for l in ["PLAYER_1 1", "PASSWORD_STORAGE 1", "MASTER_SERVER 1", "BOOKMARK_0_PORT 1", "PORT_MIN 2000", "RCL_PLUGINS_ON 1", "INSTANT_CHAT_STRING_1_1 /login x", "INSTANT_CHAT_STRING_1_99 x", "WINDOW_SIZE 1 x 1", "MAX_FPS fast", "NOBODY 1"] { assert!(preset(l.as_bytes(), true).is_err(), "{l}") }
        for l in ["MAX_FPS 240", "WINDOW_SIZE 1920 x 1080", "FULLSCREEN 1", "INSTANT_CHAT_STRING_1_1 good game", "INSTANT_CHAT_STRING_1_2 /team left", "SILENCE_ENEMIES 1", "COLOR_R_1 3"] { assert!(preset(l.as_bytes(), true).is_ok() && preset(l.as_bytes(), false).is_err(), "{l}") }
        for l in ["PLAYER_1 x", "USER_1 a@b", "FULLSCREEN 1", "WINDOW_SIZE 1", "CLIENT_PORT 1", "CAMERA_IMPORTED 0", "SPARKS on", "SPARKS", "PING_CHARITY 1", "KEYBOARD SCANCODE_A PLAYER_BIND QUIT 1", "RCL_PLUGINS_ON x"] { assert!(preset(l.as_bytes(), false).is_err(), "{l}") }
        let mut p = Plugin::default();
        p.files = std::rc::Rc::new([("presets/a/settings.cfg".to_string(), b"START_FOV_1 110 # wide\nSPARKS 0\nKEYBOARD SCANCODE_A PLAYER_BIND CYCLE_TURN_LEFT 1\n".to_vec()), ("presets/b/settings.cfg".into(), b"START_FOV_1 70\n".to_vec())].into());
        let f = std::env::temp_dir().join(format!("rcl-undo-{}", std::process::id()));
        let mut c = Cfg::new(); c.binds = binds::complete(vec![]);
        let before = c.binds.clone();
        choose(&p, "a", &f, &mut c);
        assert_eq!((c.i("START_FOV_1"), c.i("SPARKS"), c.binds.iter().filter(|b| b.1 == "CYCLE_TURN_LEFT").count()), (110, 0, 1));
        // one of each group at a time
        choose(&p, "a|b", &f, &mut c); assert_eq!((c.i("START_FOV_1"), c.i("SPARKS")), (70, 0)); choose(&p, "a", &f, &mut c);
        c.set("SPARKS", "1"); c.set("SPARKS", "0");
        choose(&p, "b", &f, &mut c);
        assert_eq!((c.i("START_FOV_1"), c.i("SPARKS"), &c.binds), (70, 1, &before));
        // texts with spaces and line ends come back as they were
        let mut q = Plugin::default();
        q.host.info.may = vec!["config".into()];
        q.files = std::rc::Rc::new([("presets/a/settings.cfg".to_string(), b"INSTANT_CHAT_STRING_1_1 good game\nWINDOW_SIZE 1920 x 1080\n".to_vec())].into());
        let g = f.with_extension("2");
        c.set("INSTANT_CHAT_STRING_1_1", "a \\ \"b\"\n c "); let size = c.s("WINDOW_SIZE").to_string();
        choose(&q, "a", &g, &mut c); assert_eq!((c.s("INSTANT_CHAT_STRING_1_1"), c.s("WINDOW_SIZE")), ("good game", "1920 x 1080"));
        undo(&g, &mut c); assert_eq!((c.s("INSTANT_CHAT_STRING_1_1"), c.s("WINDOW_SIZE")), ("a \\ \"b\"\n c ", &*size));
        c.set("START_FOV_1", "85"); undo(&f, &mut c);
        assert_eq!((c.i("START_FOV_1"), f.exists()), (85, false));
    }
}
