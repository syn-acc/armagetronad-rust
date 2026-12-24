//! The client's settings, under their original names, and the texts of the game.
use std::collections::HashMap;
use std::path::PathBuf;

const DEFAULTS: &str = include_str!("defaults.cfg");
pub struct Cfg { v: HashMap<String, String>, pub binds: Vec<(u16, String)>, pub logins: Vec<crate::login::Kept> }

fn line(l: &str) -> Option<(&str, String)> {
    let l = l.trim_start();
    if l.is_empty() || l.starts_with('#') { return None }
    let (k, v) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
    Some((k, read(v)))
}
/// A value as the original writes it: a backslash before each space, quote and backslash of the text (tString.cpp).
pub fn read(v: &str) -> String {
    let (mut o, mut keep) = (String::new(), 0);
    let mut c = v.trim_start().chars();
    while let Some(x) = c.next() {
        if x != '\\' { o.push(x); if !x.is_whitespace() { keep = o.len() } continue }
        match c.next() { Some('n') => o.push('\n'), Some(x @ (' ' | '"' | '\'' | '\\')) => o.push(x), Some(x) => { o.push('\\'); o.push(x) } None => o.push('\\') }
        keep = o.len();
    }
    // spaces behind the value are only layout, unless they were written as text
    o.truncate(keep);
    o
}
pub fn write(v: &str) -> String {
    let mut o = String::new();
    for c in v.chars() { match c { '\n' => o += "\\n", ' ' | '"' | '\'' | '\\' => { o.push('\\'); o.push(c) } c => o.push(c) } }
    o
}
/// Names that hold text of their own and are kept although they have no default.
fn open_name(k: &str) -> bool { ["INSTANT_CHAT_STRING_1_", "FRIEND_", "BOOKMARK_", "RCL_PLUGIN"].iter().any(|p| k.starts_with(p)) }

/// The number a text starts with, as the original reads it: "20!" is 20.
fn number(s: &str) -> f64 {
    let s = s.trim();
    let n = s.find(|c: char| !matches!(c, '0'..='9' | '.' | '-' | '+' | 'e' | 'E')).unwrap_or(s.len());
    (0..=n).rev().find_map(|n| s[..n].parse().ok()).unwrap_or(0.0)
}

impl Cfg {
    pub fn new() -> Cfg { Cfg { v: DEFAULTS.lines().filter_map(line).map(|(k, v)| (k.to_string(), v)).collect(), binds: vec![], logins: vec![] } }
    fn path() -> PathBuf { std::env::current_exe().unwrap_or_default().with_file_name("user.cfg") }
    /// The client's own file; the first time, what Armagetron Experimental has under the same names.
    pub fn load() -> Cfg {
        let mut c = Cfg::new();
        let own = std::fs::read(Self::path());
        let first = own.is_err();
        let theirs = std::env::var_os("APPDATA").and_then(|d| std::fs::read(PathBuf::from(d).join("Armagetron Experimental/config/user_3_1_utf8.cfg")).ok());
        if let Some(t) = own.as_ref().ok().or(theirs.as_ref()) {
            let t = String::from_utf8_lossy(t);
            c.apply(&t);
            // passwords kept by another client stay with it
            if !first { c.logins = t.lines().filter_map(crate::login::Kept::read).collect() }
            if first { for (k, v) in [("FULLSCREEN", "0")] { c.set(k, v) } }
        }
        // versions before this one misread some of the keys' texts
        if !c.b("KEYS_IMPORTED") {
            if let Some(t) = theirs { c.keys(&String::from_utf8_lossy(&t)) }
            c.set("KEYS_IMPORTED", "1");
        }
        c.binds = crate::binds::complete(std::mem::take(&mut c.binds));
        // the camera is not in that file: Experimental reads it from its folder at every start
        if !c.b("CAMERA_IMPORTED") {
            if let Some(d) = std::env::var_os("ProgramFiles(x86)") {
                let d = PathBuf::from(d).join("Armagetron Experimental/config");
                for f in ["settings_visual.cfg", "autoexec.cfg"] { if let Ok(t) = std::fs::read(d.join(f)) { c.camera(&String::from_utf8_lossy(&t)); c.set("CAMERA_IMPORTED", "1") } }
            }
        }
        c
    }
    /// Repairs what versions before this one made of Experimental's keys, and leaves alone what was changed since:
    /// a key for the view nobody asked for, and instant chats with a space or quote at the wrong place.
    fn keys(&mut self, t: &str) {
        let theirs: Vec<_> = t.lines().filter_map(crate::binds::read).collect();
        self.binds.retain(|b| b.0 != 0x2E || b.1 != "SWITCH_VIEW" || theirs.contains(b));
        for l in t.lines().map(str::trim_start).filter(|l| l.starts_with("INSTANT_CHAT_STRING_1_")) {
            let (k, v) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
            if self.s(k) == v.trim().replace("\\ ", " ").replace("\\\\", "\\") { self.set(k, &read(v)) }
        }
    }
    /// Takes the camera's settings and the floor's colour, and nothing else, out of a settings file.
    fn camera(&mut self, t: &str) {
        for l in t.lines() {
            let Some((k, v)) = line(l) else { continue };
            let k = k.to_uppercase();
            if (k.starts_with("CAMERA_") || ["START_FOV_1", "FLOOR_RED", "FLOOR_GREEN", "FLOOR_BLUE"].contains(&&*k)) && self.v.contains_key(&k) { self.set(&k, &number(&v).to_string()) }
        }
    }
    /// Reads `NAME value` lines; returns the names nobody knows.
    pub fn apply(&mut self, t: &str) -> Vec<String> {
        let mut unknown = vec![];
        for l in t.lines() {
            let Some((k, v)) = line(l) else { continue };
            let k = &*k.to_uppercase();
            if k == "KEYBOARD" { if let Some(b) = crate::binds::read(l) { self.binds.push(b) } }
            else if self.v.contains_key(k) || open_name(k) { self.set(k, &v) } else { unknown.push(k.to_string()) }
        }
        unknown
    }
    pub fn save(&self) {
        let mut o = String::new();
        let mut k: Vec<_> = self.v.iter().collect();
        k.sort();
        let base = Cfg::new();
        // names with a dot are notes of an open menu
        for (k, v) in k { if !k.starts_with('.') && !(v.is_empty() && !base.has(k)) { o += &format!("{k} {}\n", write(v)) } }
        for (c, a) in &self.binds { o += &format!("KEYBOARD SCANCODE_{} PLAYER_BIND {a} 1\n", crate::binds::name(*c)) }
        for p in self.logins.iter().filter(|p| p.save) { o += &p.line() }
        let _ = std::fs::write(Self::path(), o);
    }
    pub fn s(&self, k: &str) -> &str {
        match k {
            ".FLOOR_STYLE" => if self.i("FLOOR_DETAIL") == 0 { "0" } else { "1" },
            ".BIKE_FINISH" => if self.i("TEXTURE_MODE_2") < 0 { "0" } else { "1" },
            _ => self.v.get(k).or_else(|| k.strip_prefix(".DISPLAY_").and_then(|k| self.v.get(k))).map_or("", |s| s),
        }
    }
    pub fn has(&self, k: &str) -> bool { [".CAMERA_SMOOTHING_MS", ".FLOOR_STYLE", ".BIKE_FINISH"].contains(&k) || k.strip_prefix(".DISPLAY_").is_some_and(|k| ["FULLSCREEN","WINDOW_SIZE","ARMAGETRON_VSYNC","MAX_FPS"].contains(&k)) || self.v.contains_key(k) }
    pub fn f(&self, k: &str) -> f64 { if k == ".CAMERA_SMOOTHING_MS" { 1000.0 / self.f("CAMERA_CUSTOM_TURN_SPEED").max(1.0) } else { number(self.s(k)) } }
    pub fn i(&self, k: &str) -> i32 { let s = self.s(k); s.parse().unwrap_or_else(|_| number(s) as i32) }
    pub fn b(&self, k: &str) -> bool { self.i(k) != 0 }
    pub fn set(&mut self, k: &str, v: &str) {
        if k == ".CAMERA_SMOOTHING_MS" { self.set("CAMERA_CUSTOM_TURN_SPEED", &(1000.0 / number(v).clamp(10.0, 1000.0)).to_string()); return }
        if k == ".FLOOR_STYLE" {
            self.set("FLOOR_DETAIL", if number(v) == 0.0 { "0" } else { "2" });
            if number(v) != 0.0 { let filter=self.appearance_filter("FLOOR", "TEXTURE_MODE_0"); self.set("TEXTURE_MODE_0", &filter.to_string()); }
            return
        }
        if k == ".BIKE_FINISH" {
            let filter = if number(v) == 0.0 { -1 } else { self.appearance_filter("BIKE", "TEXTURE_MODE_2") };
            self.set("TEXTURE_MODE_2", &filter.to_string());
            return
        }
        self.v.insert(k.into(), v.into());
    }
    /// Source graphics menu: keep the filters from entry, without rewriting the
    /// imported detail/filter values until the player actually changes a choice.
    pub fn begin_appearance(&mut self) {
        for (name, key) in [("FLOOR", "TEXTURE_MODE_0"), ("BIKE", "TEXTURE_MODE_2")] {
            let filter=self.i(key); self.set(&format!(".APPEARANCE_{name}_FILTER"), &if filter > 0 { filter } else { 9987 }.to_string());
        }
    }
    fn appearance_filter(&self, name: &str, key: &str) -> i32 {
        let saved=self.i(&format!(".APPEARANCE_{name}_FILTER"));
        if saved > 0 { saved } else { let current=self.i(key); if current > 0 { current } else { 9987 } }
    }
    pub fn reset_display_draft(&mut self) {
        for k in ["FULLSCREEN","WINDOW_SIZE","ARMAGETRON_VSYNC","MAX_FPS"] { self.v.remove(&format!(".DISPLAY_{k}")); }
    }
    pub fn display_pending(&self) -> bool {
        ["FULLSCREEN","WINDOW_SIZE","ARMAGETRON_VSYNC","MAX_FPS"].iter().any(|k| self.s(&format!(".DISPLAY_{k}"))!=self.s(k))
    }
    pub fn apply_display_draft(&mut self) {
        for k in ["FULLSCREEN","WINDOW_SIZE","ARMAGETRON_VSYNC","MAX_FPS"] { if let Some(v)=self.v.remove(&format!(".DISPLAY_{k}")) { self.set(k,&v); } }
    }
    pub fn drop(&mut self, k: &str) -> String { self.v.remove(k).unwrap_or_default() }
    /// Names that start like `s`, for the console's Tab key.
    pub fn find(&self, s: &str, nth: usize) -> Option<String> {
        let s = s.to_uppercase();
        let mut v: Vec<_> = self.v.keys().filter(|k| k.contains(&s) && !k.starts_with('.')).collect();
        v.sort();
        v.get(nth % v.len().max(1)).map(|s| s.to_string())
    }
    pub fn color(&self) -> [u16; 3] { ["R", "G", "B"].map(|c| self.i(&format!("COLOR_{c}_1")).clamp(0, 15) as u16) }
}

thread_local! { static WORDS: HashMap<&'static str, &'static str> = include_str!("lang.txt").lines().filter_map(|l| l.split_once('\t')).collect(); }
thread_local! { static OTHER: std::cell::RefCell<HashMap<String, String>> = std::cell::RefCell::default(); }
/// Texts of plugins, in place of the original's.
pub fn speak(w: Vec<(String, String)>) { OTHER.with(|o| *o.borrow_mut() = w.into_iter().collect()) }
/// The original's text for a key, with its parameters \1 to \3 filled in.
pub fn say(k: &str, p: &[&str]) -> String {
    let mut s = OTHER.with(|o| o.borrow().get(k).cloned()).unwrap_or_else(|| WORDS.with(|w| w.get(k).map_or_else(|| k.to_string(), |s| s.to_string()))).replace("\\n", "\n").replace("\\g", "Armagetron Advanced");
    for (i, p) in p.iter().enumerate() { s = s.replace(&format!("\\{}", i + 1), p) }
    s
}
pub fn t(k: &str) -> String { say(k, &[]) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn fresh_fps_cap_is_360_and_saved_choices_win() {
        let mut cfg=Cfg::new();
        assert_eq!(cfg.i("MAX_FPS"),360);
        assert_eq!(cfg.i(".DISPLAY_MAX_FPS"),360);
        for cap in [0, 60, 144, 240, 500] {
            assert!(cfg.apply(&format!("MAX_FPS {cap}\n")).is_empty());
            assert_eq!(cfg.i("MAX_FPS"),cap);
        }
    }
    #[test] fn display_changes_wait_for_apply_and_back_discards_the_draft() {
        let mut cfg=Cfg::new(); let before=cfg.s("FULLSCREEN").to_string();
        cfg.set(".DISPLAY_FULLSCREEN",if before=="0" {"1"} else {"0"});
        assert_eq!(cfg.s("FULLSCREEN"),before); assert!(cfg.display_pending());
        cfg.reset_display_draft(); assert!(!cfg.display_pending());
        cfg.set(".DISPLAY_MAX_FPS","144"); cfg.apply_display_draft();
        assert_eq!(cfg.i("MAX_FPS"),144); assert!(!cfg.display_pending());
    }
    #[test] fn reads_the_original_format() {
        let mut c = Cfg::new();
        let u = c.apply(" PLAYER_1 a\\ b\nSTART_FOV_1 85\nADMIN_PASS secret\nKEYBOARD SCANCODE_J PLAYER_BIND CYCLE_TURN_RIGHT 1\n# x\n");
        assert_eq!((c.s("PLAYER_1"), c.i("START_FOV_1"), u), ("a b", 85, vec!["ADMIN_PASS".to_string()]));
        assert_eq!(c.binds, vec![(0x24, "CYCLE_TURN_RIGHT".to_string())]);
        assert!(!c.has("ADMIN_PASS"));
    }
    #[test] fn texts_keep_their_spaces_and_quotes() {
        // a space at the end is sent with the text; a lone backslash there would open the chat line instead
        for (l, v) in [(r"hi\ all\ ", "hi all "), (r"it\'s", "it's"), (r#"\"a\"  "#, "\"a\""), (r"open\\", "open\\"), (r"x\ty", r"x\ty"), (r"a\nb", "a\nb"), ("", "")] { assert_eq!(read(l), v, "{l}"); assert_eq!(read(&write(v)), v) }
    }
    #[test] fn repairs_the_keys_and_nothing_else() {
        let theirs = "KEYBOARD SCANCODE_J PLAYER_BIND CYCLE_TURN_RIGHT 1\nINSTANT_CHAT_STRING_1_4 hi\\ you\\ \nINSTANT_CHAT_STRING_1_5 it\\'s\nINSTANT_CHAT_STRING_1_6 theirs\n";
        let mut c = Cfg::new();
        // as the version before wrote it, then with a key and a text changed by the player
        c.apply("KEYBOARD SCANCODE_J PLAYER_BIND CYCLE_TURN_RIGHT 1\nKEYBOARD SCANCODE_A PLAYER_BIND GLANCE_LEFT 1\nKEYBOARD SCANCODE_C PLAYER_BIND SWITCH_VIEW 1\nINSTANT_CHAT_STRING_1_4 hi you\\\\\nINSTANT_CHAT_STRING_1_5 it\\\\'s\nINSTANT_CHAT_STRING_1_6 mine\n");
        c.keys(theirs);
        assert_eq!(c.binds, vec![(0x24, "CYCLE_TURN_RIGHT".to_string()), (0x1E, "GLANCE_LEFT".to_string())]);
        assert_eq!([4, 5, 6].map(|n| c.s(&format!("INSTANT_CHAT_STRING_1_{n}")).to_string()), ["hi you ", "it's", "mine"]);
        c.binds.push((0x2E, "SWITCH_VIEW".into()));
        c.keys("KEYBOARD SCANCODE_C PLAYER_BIND SWITCH_VIEW 1\n");
        assert_eq!(c.binds.len(), 3);
    }
    #[test] fn takes_the_camera_as_the_original_reads_it() {
        let mut c = Cfg::new();
        c.camera("CAMERA_CUSTOM_BACK 6 # far\ncamera_custom_rise 19.5\ncamera_custom_back 20!\ncamera_custom_pitch -0.75\nstart_fov_1 85\nfloor_red 0\nCYCLE_SPEED 7\nCAMERA_NOBODY 1\n");
        assert_eq!(["CAMERA_CUSTOM_BACK", "CAMERA_CUSTOM_RISE", "CAMERA_CUSTOM_PITCH", "START_FOV_1", "FLOOR_RED"].map(|k| c.f(k)), [20.0, 19.5, -0.75, 85.0, 0.0]);
        assert!(!c.has("CYCLE_SPEED"));
        assert!(!c.has("CAMERA_NOBODY"));
    }
}
