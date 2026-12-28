//! The original menus: their contents are in menus.txt, this draws them and handles their keys.
use crate::{binds, cfg::*, math::v2, render::*, text::*};

mod skin;
pub use skin::enabled as skinned;
pub fn text_height() -> f32 { skin::layout("").map_or(0.11, |l| l.text_size) }

const TABLE: &str = include_str!("menus.txt");
const TH: f32 = 0.11;
/// What plugins change: menus in place of those of the same name, colours, and a mouse that works in here.
#[derive(Clone, Copy)]
pub struct Dress { title: C4, pub text: [f32; 3], on: [f32; 3], help: [f32; 3], arrows: [f32; 3], pub mouse: bool, panel: Option<[f32; 3]>, bar: Option<[f32; 3]>, left: bool, rows: f32, mark: Option<[f32; 3]>, lower: bool, pub sliders: bool, heading: f32, edge: f32 }
const PLAIN: Dress = Dress { title: WHITE, text: [1.0; 3], on: [0.8, 0.3, 0.3], help: [1.0; 3], arrows: [1.0, 0.2, 0.2], mouse: false, panel: None, bar: None, left: false, rows: 1.0, mark: None, lower: false, sliders: false, heading: 1.0, edge: 0.06 };
thread_local! { static LAID: std::cell::RefCell<std::rc::Rc<str>> = std::cell::RefCell::new(TABLE.into()); static DRESS: std::cell::Cell<Dress> = const { std::cell::Cell::new(PLAIN) }; }
pub fn dressed() -> Dress { DRESS.with(|d| d.get()) }
pub fn dress(s: &crate::plug::pack::Style) {
    skin::install(s);
    let mut d = PLAIN;
    for (k, c) in &s.colors { match &**k { "title" => d.title = [c[0], c[1], c[2], 1.0], "text" => d.text = *c, "selected" => d.on = *c, "help" => d.help = *c, "panel" => d.panel = Some(*c), "bar" => d.bar = Some(*c), "mark" => d.mark = Some(*c), _ => d.arrows = *c } }
    d.mouse = s.mouse == Some(true); d.left = s.left == Some(true); d.rows = s.rows.unwrap_or(1.0);
    d.lower = s.lower == Some(true); d.sliders = s.sliders == Some(true); d.heading = s.heading.unwrap_or(1.0); d.edge = s.edge.unwrap_or(0.06);
    crate::win::MOUSE.store(d.mouse, std::sync::atomic::Ordering::Relaxed);
    DRESS.with(|x| x.set(d))
}
/// Is this menu one of the table?
pub fn laid(id: &str) -> bool { let s = format!("= {id} "); LAID.with(|l| l.borrow().lines().any(|l| l.starts_with(&s))) }
/// Takes the menus of `more` in place of the client's own; the last of a name counts.
pub fn lay(more: &str) {
    let mut all: Vec<(&str, Vec<&str>)> = vec![];
    for l in TABLE.lines().chain(more.lines()) { if let Some(r) = l.strip_prefix("= ") { let id = r.split(' ').next().unwrap_or(""); all.retain(|m| m.0 != id); all.push((id, vec![])) } if let Some(m) = all.last_mut() { m.1.push(l) } }
    let s: Vec<&str> = all.into_iter().flat_map(|m| m.1).collect();
    LAID.with(|x| *x.borrow_mut() = if more.is_empty() { TABLE.into() } else { s.join("\n").into() })
}

pub enum Kind {
    Sub(String), Do(String), Exit, Note,
    Toggle(String), Pick(String, Vec<(String, String, String)>), Num(String, f64, f64, f64), Color(String), Text(String, usize, bool), Key(String),
}
impl Kind {
    /// What a row is about, whatever its place.
    pub fn name(&self) -> &str { match self { Kind::Sub(k) | Kind::Do(k) | Kind::Toggle(k) | Kind::Pick(k, _) | Kind::Num(k, ..) | Kind::Color(k) | Kind::Text(k, ..) | Kind::Key(k) => k, Kind::Exit => "exit", Kind::Note => "" } }
}
pub struct Item { pub kind: Kind, pub text: String, pub help: String, pub gap: bool }
pub struct Menu { pub id: String, pub title: String, pub items: Vec<Item>, pub sel: usize, pub off: f32, pub cur: usize, pub center: f32, pub below: f32, home: bool, entered: Option<f64>, help_changed: Option<(usize,String,f64)>, focus: Option<f32>, pub hits: Vec<(usize, [f32; 4])>, pub canvas: bool, pub corner_focus: bool, corner: Option<String>, corner_hit: [f32; 4] }
/// A page of text that any key closes.
pub struct Page { pub title: String, pub text: String, pub from: usize }


#[derive(Default)]
pub struct Ui {
    pub stack: Vec<Menu>, pub page: Option<Page>, pub grab: Option<String>, rep: Option<(u32, char, f64, f64)>, rail: (f32, f32), pub held: bool, number: Option<(String, String)>, pub frame: u32, pub game: bool, pub net: bool,
}
/// What the program has to do after a key.
#[derive(PartialEq, Debug)]
pub enum Out { None, Closed, Set(String), Do(String) }

fn both(k: &str) -> String { t(k) }
impl Menu {
    pub fn new(id: &str, title: String) -> Menu { Menu { id: id.into(), title, items: vec![], sel: 0, off: 0.7, cur: 0, center: 0.0, below: 0.4, home: false, entered: None, help_changed: None, focus: None, hits: vec![], canvas: false, corner_focus: false, corner: None, corner_hit: [0.0; 4] } }
    /// Lua callback references are recycled during a refresh; they are not row identities.
    pub fn restore_selection(&mut self, old: &Menu) {
        let first=|m: &Menu| m.items.iter().position(|i| !matches!(i.kind,Kind::Note)).unwrap_or(0);
        let selected=old.items.get(old.sel);
        let same=self.items.iter().position(|i| selected.is_some_and(|previous| {
            if self.id.starts_with("plugin:") { !previous.text.is_empty() && i.text==previous.text }
            else { !previous.kind.name().is_empty() && i.kind.name()==previous.kind.name() }
        }));
        self.sel=same.unwrap_or_else(|| if self.items.len()==old.items.len() {old.sel} else {first(self)});
        if matches!(self.items[self.sel].kind,Kind::Note) {self.sel=first(self);}
        self.keep_presentation(old);
    }
    pub fn add(&mut self, kind: Kind, text: String, help: String) { self.items.push(Item { kind, text, help, gap: false }) }
    pub fn build(id: &str, cfg: &Cfg, game: bool, net: bool) -> Menu {
        let name = cfg.s("PLAYER_1").to_string();
        let mut m = Menu::new(id, String::new());
        let (mut on, mut gap) = (false, false);
        let table = LAID.with(|l| l.borrow().clone());
        for l in table.lines() {
            let mut w: Vec<&str> = l.split(' ').collect();
            if w[0] == "=" {
                on = w[1] == id;
                if on { m.title = say(w[2], if w[2] == "camera_controls" { vec![&*name] } else { vec!["1", &*name] }.as_slice()); m.center = w.get(3).and_then(|c| c.parse().ok()).unwrap_or(0.0) }
                continue;
            }
            if !on { continue }
            if w[0] == "gap" { gap = true; continue }
            let n = m.items.len();
            let ok = match *w.last().unwrap() { "game" => Some(game), "!game" => Some(!game), "local" => Some(game && !net), "net" => Some(net), _ => None };
            if ok == Some(false) { continue }
            if ok.is_some() { w.pop(); }
            let k = w[1].to_string();
            match w[0] {
                ">" => {
                    let title = table.lines().find_map(|l| l.strip_prefix(&format!("= {k} "))).unwrap_or("").split(' ').next().unwrap_or("");
                    let text = match &*k { "keys_player" => t("player_input_text"), "keys_camera" => t("player_camera_input_text"), "keys_global" => t("misc_global_key_text"), "play" if game => t("game_menu_ingame_text"), _ => say(title, &["1"]) };
                    m.add(Kind::Sub(k), text, say(w[2], &["1"]))
                }
                "corner" => { if let Some((id, page)) = k.strip_prefix("plug:").and_then(|s| s.split_once(':')) { if crate::plug::app::shows(id) { m.corner = Some(format!("plug:page {id} {page}")); } } }
                "!" if k.starts_with("plug:") => { let (id, page) = k[5..].split_once(':').unwrap_or((&k[5..], "")); if crate::plug::app::shows(id) { m.add(Kind::Do(format!("plug:page {id} {page}")), t(w[2]), t(w[3])) } }
                "!" if k.starts_with("looks:") => m.add(Kind::Do(format!("plug:looks {}", &k[6..])), t(w[2]), t(w[3])),
                "!" if k == "back" => m.add(Kind::Exit, t(w[2]), t(w[3])),
                "!" => m.add(Kind::Do(k), t(w[2]), t(w[3])),
                "t" => m.add(Kind::Toggle(k), t(w[2]), t(w[3])),
                "c" => m.add(Kind::Color(k), t(w[2]), t(w[3])),
                "x" | "C" => m.add(Kind::Text(k, w[2].parse().unwrap_or(16), w[0] == "C"), t(w[3]), t(w[4])),
                "i" | "r" => { let n = |i: usize| w[i].parse().unwrap_or(0.0); m.add(Kind::Num(k, n(2), n(3), n(4)), t(w[5]), t(w[6])) }
                "q" => m.add(Kind::Toggle(format!(".PLUG:{k}:{}", w[2])), t(w[3]), t(w[4])),
                "v" => {
                    let values = w[5..].iter().filter_map(|v| v.split_once(':')).map(|(v, label)| (v.to_string(), t(label), String::new())).collect();
                    m.add(Kind::Pick(format!(".PLUG:{k}:{}", w[2]), values), t(w[3]), t(w[4]));
                }
                "p" => {
                    let group = w[2];
                    let key = format!(".PLUGPRE:{k}:{group}");
                    let v = w[5..].iter().filter_map(|v| v.split_once(':')).map(|(v, label)| (if v == "default" { String::new() } else { format!("{group}.{v}") }, t(label), String::new())).collect();
                    m.add(Kind::Pick(key, v), t(w[3]), t(w[4]));
                }
                "s" => { let v = w[4..].iter().filter_map(|c| c.split_once(':')).map(|(v, k)| (v.to_string(), both(&format!("{k}_text")), t(&format!("{k}_help")))).map(|(v, a, b)| (v, a, if b.ends_with("_help") { String::new() } else { b })).collect(); m.add(Kind::Pick(k, v), t(w[2]), t(w[3])) }
                "w" => { if k==".DISPLAY_WINDOW_SIZE" {
                    let mut v=vec![("desktop".to_string(),"desktop".to_string(),String::new())];
                    for value in ["1280 x 720","1600 x 900","1920 x 1080","2560 x 1440","3840 x 2160"] {v.push((value.into(),value.into(),String::new()));}
                    if !v.iter().any(|v|v.0==cfg.s(&k)) {v.push((cfg.s(&k).into(),cfg.s(&k).into(),String::new()));}
                    m.add(Kind::Pick(k,v),t(w[2]),t(w[3])); continue
                } let v = ["640 x 480", "800 x 600", "1024 x 768", "1280 x 720", "1280 x 800", "1280 x 1024", "1366 x 768", "1600 x 900", "1680 x 1050", "1920 x 1080", "2560 x 1440"].map(|s| (s.to_string(), s.to_string(), String::new())).to_vec(); m.add(Kind::Pick(k, v), t(w[2]), t(w[3])) }
                _ => {}
            }
            if gap && m.items.len() > n { m.items[n].gap = true; gap = false }
        }
        let out = m.items.iter().any(|i| matches!(&i.kind, Kind::Exit) || matches!(&i.kind, Kind::Do(a) if a == "quit"));
        m.home = id == "main" && !game;
        let text = |k: String| Kind::Text(k, 128, false);
        match id {
            "main" => { if !m.items.iter().any(|i| matches!(&i.kind, Kind::Do(a) if a == "plugins") || match &i.kind {
                Kind::Sub(id) => table.split("\n= ").find(|block| block.starts_with(&format!("{id} "))).is_some_and(|block| block.lines().any(|line| line.starts_with("! plugins ") && !line.ends_with(" game") && !line.ends_with(" net"))), _ => false }) { m.add(Kind::Do("plugins".into()), t("plugins"), t("plugins_help")) } m.title = if game { t("ingame_menu_text") } else { say("main_menu_text", &["0.2.9-r"]) }; if out {} else if game { m.add(Kind::Exit, t("ingame_menu_exit_text"), t("ingame_menu_exit_help")) } else { m.add(Kind::Do("quit".into()), t("main_menu_exit_text"), t("main_menu_exit_help")) } return m }
            "play" if game => m.title = t("game_menu_ingame_text"),
            "keys_player" => keys(&mut m, binds::PLAYER),
            // every key on one page
            "keys_all" => { keys(&mut m, binds::PLAYER); let chat = m.items.split_off(m.items.len() - 26); for l in [binds::CAMERA, binds::GLOBAL] { let n = m.items.len(); keys(&mut m, l); m.items[n].gap = true } let n = m.items.len(); m.items.extend(chat); m.items[n].gap = true },
            "keys_camera" => keys(&mut m, binds::CAMERA),
            "keys_global" => keys(&mut m, binds::GLOBAL),
            "chat" => for i in 1..=25 { m.add(Kind::Text(format!("INSTANT_CHAT_STRING_1_{i}"), 79, false), say("player_chat_chat", &[&i.to_string()]), t("player_chat_chat_help")) },
            "friends" => {
                for i in 1..=10 { m.add(text(format!("FRIEND_{i}")), format!("{} {i}", t("friend_word")), t("friend_help")) }
                m.add(Kind::Toggle("ENABLE_FRIENDS".into()), t("friends_enable"), t("friends_enable_help"));
                m.add(Kind::Toggle("ENABLE_FRIENDS_CASING".into()), t("friends_casing"), t("friends_casing_help"));
            }
            "bookmarks" => {
                for i in 1..=10 { if !cfg.s(&format!("BOOKMARK_{i}_ADDRESS")).is_empty() { m.add(Kind::Do(format!("connect:{i}")), say("bookmarks_menu_connect", &[&title_of(cfg, i)]), t("bookmarks_menu_edit_connect_help")) } }
                m.add(Kind::Sub("bookedit".into()), t("bookmarks_menu_edit"), t("bookmarks_menu_edit_help"));
                return m;
            }
            "bookedit" => for i in 1..=10 { m.add(Kind::Sub(format!("book:{i}")), say("bookmarks_menu_edit_slot", &[&title_of(cfg, i)]), t("bookmarks_menu_edit_help")) },
            _ => if let Some(i) = id.strip_prefix("book:").and_then(|i| i.parse().ok()) {
                m.title = say("bookmarks_menu_edit_slot", &[&title_of(cfg, i)]);
                m.add(text(format!("BOOKMARK_{i}_NAME")), t("bookmarks_menu_name"), t("bookmarks_menu_name_help"));
                m.add(text(format!("BOOKMARK_{i}_ADDRESS")), t("bookmarks_menu_address"), t("bookmarks_menu_address_help"));
                m.add(Kind::Num(format!("BOOKMARK_{i}_PORT"), 0.0, 65535.0, 1.0), t("network_custjoin_port_text"), t("network_custjoin_port_help"));
                m.add(Kind::Do(format!("connect:{i}")), t("bookmarks_menu_edit_connect_text"), t("bookmarks_menu_edit_connect_help"));
            },
        }
        let e = (Kind::Exit, t("menuitem_exit_text"), t("menuitem_exit_help"));
        if out {} else if id.starts_with("keys_") && id != "keys_all" { m.items.insert(0, Item { kind: e.0, text: e.1, help: e.2, gap: false }) } else { m.add(e.0, e.1, e.2) }
        m
    }
    /// The one-line menu the original opens for chat ("Say:") and for the console ("Con:").
    pub fn line(id: &str, label: String, text: &str, cfg: &mut Cfg, most: usize) -> Menu {
        let mut m = Menu::new(id, String::new());
        cfg.set(".LINE", text);
        m.add(Kind::Text(".LINE".into(), most, false), label, String::new());
        m.center = -0.75; m.below = -1.0; m.cur = text.chars().count(); m.off = -0.7;
        m
    }
    pub fn keep_presentation(&mut self, old: &Menu) { self.off = old.off; self.cur = old.cur; self.entered = old.entered; self.focus = old.focus; self.corner_focus = old.corner_focus; }
    pub fn is_line(&self) -> bool { self.below < 0.0 }
    /// How high a row is; plugins may make it smaller.
    fn th(&self) -> f32 { if self.is_line() { TH } else { TH * dressed().rows } }
    pub fn y(&self, i: usize) -> f32 { if !self.is_line() { if let Some(l) = skin::layout(if self.id == "main" && !self.home { "pause" } else { &self.id }) { return self.skin_y(i, l) } } self.off - self.th() * ((i + 1) as f32 + 0.5 * self.items[..=i].iter().filter(|i| i.gap).count() as f32) }
    /// Where the rows begin; under a big heading the first menu starts lower.
    fn top(&self) -> f32 { if self.is_line() { -0.7 } else if self.home && dressed().heading > 1.0 { 0.29 } else { 0.7 } }
    pub fn scroll(&mut self, ts: f32) {
        if !self.is_line() { if let Some(l) = skin::layout(if self.id == "main" && !self.home { "pause" } else { &self.id }) { return self.skin_scroll(l) } }
        let (top, bot) = (self.top(), -1.0 + self.below);
        let by = |off: &mut f32, d: f32| { if ts * 15.0 > 1.0 || d.abs() < 1e-6 { *off += d } else { *off += d * (ts * 6.0 / (10.0 * d.abs().sqrt()).min(1.0)).min(1.0) } };
        let y = self.y(self.sel);
        let d = bot + 0.3 - y; if d > 0.0 { by(&mut self.off, d) }
        let d = top - 0.3 - y; if d < 0.0 { by(&mut self.off, d) }
        if y < bot { self.off += bot - y }
        if y > top - 0.1 { self.off += top - 0.1 - y }
        let last = self.y(self.items.len() - 1); if last > bot + 0.1 { self.off += bot + 0.1 - last }
        let first = self.y(0); if first < top - 0.1 { self.off += top - 0.1 - first }
    }
}
fn title_of(cfg: &Cfg, i: usize) -> String {
    let (n, a) = (cfg.s(&format!("BOOKMARK_{i}_NAME")), cfg.s(&format!("BOOKMARK_{i}_ADDRESS")));
    if !n.is_empty() { n.into() } else if !a.is_empty() { a.into() } else { format!("{i}") }
}
fn keys(m: &mut Menu, list: &str) {
    let more = format!("\n{}", t("input_item_help"));
    for a in list.split(' ') { let k = a.to_lowercase(); m.add(Kind::Key(a.into()), t(&format!("input_{k}_text")), t(&format!("input_{k}_help")) + &more) }
    if list == binds::PLAYER { for i in 1..=26 { m.add(Kind::Key(format!("INSTANT_CHAT_{i}")), say("input_instant_chat_text", &[&i.to_string()]), t("input_instant_chat_help") + &more) } }
}
fn num(x: f64) -> String { let s = format!("{x:.4}"); s.trim_end_matches('0').trim_end_matches('.').to_string() }

impl Ui {
    pub fn open(&self) -> bool { !self.stack.is_empty() || self.page.is_some() }
    /// Whether letters are written where we are, and Space is one of them.
    pub fn writes(&self) -> bool { self.number.is_some() || self.page.is_none() && self.grab.is_none() && self.stack.last().is_some_and(|m| matches!(m.items[m.sel].kind, Kind::Text(..))) }
    pub fn typing(&self) -> bool { self.stack.last().is_some_and(|m| m.is_line()) }
    pub fn enter(&mut self, id: &str, cfg: &mut Cfg) {
        let m = Menu::build(id, cfg, self.game, self.net);
        if m.items.iter().any(|i| [".FLOOR_STYLE", ".BIKE_FINISH"].contains(&i.kind.name())) { cfg.begin_appearance(); }
        self.push(m)
    }
    pub fn push(&mut self, mut m: Menu) { self.rep = None; if !m.is_line() && skin::layout(if m.id == "main" && !m.home { "pause" } else { &m.id }).is_some() { m.off = 0.0 } if let Kind::Text(k, ..) = &m.items[m.sel].kind { if !m.is_line() { m.cur = cfg_len(k) } } self.stack.push(m) }
    pub fn close(&mut self) { self.stack.clear(); self.page = None; self.grab = None; self.rep = None; self.number = None }
    pub fn up(&mut self) { self.rep = None }
    /// Which row of which menu is chosen.
    pub fn at(&self) -> (usize, usize) { (self.stack.len(), self.stack.last().map_or(0, |m| m.sel)) }
    /// A held key acts again, faster and faster.
    pub fn repeat(&mut self, cfg: &mut Cfg, now: f64) -> Out {
        let Some((k, c, at, rate)) = self.rep else { return Out::None };
        if now < at || self.page.is_some() { return Out::None }
        let o = self.act(k, c, cfg);
        if self.rep.is_some() { self.rep = Some((k, c, now + rate, (rate * 0.71).max(0.05))) }
        o
    }
    pub fn key(&mut self, k: u32, c: char, scan: u16, cfg: &mut Cfg, now: f64) -> Out {
        if let Some(p) = &mut self.page {
            let n = p.text.lines().count();
            match k { 0x26 => p.from = p.from.saturating_sub(1), 0x28 => p.from = (p.from + 1).min(n.saturating_sub(1)), _ => { self.page = None; if self.stack.is_empty() { return Out::Closed } } }
            return Out::None;
        }
        if let Some(a) = self.grab.take() {
            if k == 27 || scan == 0 { return Out::None }
            let own = cfg.binds.iter().any(|b| b.0 == scan && b.1 == a);
            cfg.binds.retain(|b| b.0 != scan);
            if !own { cfg.binds.push((scan, a)) }
            return Out::Set("KEYBOARD".into());
        }
        self.rep = Some((k, c, now + 0.2, 0.2 * 0.71));
        self.act(k, c, cfg)
    }
    fn act(&mut self, k: u32, c: char, cfg: &mut Cfg) -> Out {
        if let Some((key, draft)) = &mut self.number {
            match k {
                27 => { self.number = None; self.rep = None; }
                13 => {
                    let value = draft.parse::<f64>().ok().filter(|n| n.is_finite());
                    if let Some(Kind::Num(_, lo, hi, _)) = self.stack.last().and_then(|m| m.items.get(m.sel)).map(|i| &i.kind) {
                        if let Some(n) = value { let key = key.clone(); cfg.set(&key, &num(n.clamp(*lo, *hi))); self.number = None; self.rep = None; return Out::Set(key) }
                    }
                }
                8 => { draft.pop(); }
                _ if c.is_ascii_digit() || matches!(c, '.' | '-' | '+') => { if draft.len() < 24 { draft.push(c); } }
                _ => {}
            }
            return Out::None
        }
        let Some(m) = self.stack.last_mut() else { return Out::None };
        let n = m.items.len();
        if let Kind::Text(key, max, colored) = &m.items[m.sel].kind {
            let (key, max, colored) = (key.clone(), *max, *colored);
            let mut s: Vec<char> = cfg.s(&key).chars().collect();
            let before = s.clone();
            m.cur = m.cur.min(s.len());
            let word = |s: &[char], mut i: usize, d: i32| { let at = |i: usize| s[if d < 0 { i - 1 } else { i }] == ' '; let end = |i: usize| if d < 0 { i == 0 } else { i == s.len() }; while !end(i) && at(i) { i = (i as i32 + d) as usize } while !end(i) && !at(i) { i = (i as i32 + d) as usize } i };
            let ctrl = crate::win::ctrl();
            let mut used = true;
            match k {
                0x25 => m.cur = if ctrl { word(&s, m.cur, -1) } else { m.cur.saturating_sub(1) },
                0x27 => m.cur = if ctrl { word(&s, m.cur, 1) } else { (m.cur + 1).min(s.len()) },
                0x24 => m.cur = 0,
                0x23 => m.cur = s.len(),
                0x41 if ctrl => m.cur = 0,
                0x45 if ctrl => m.cur = s.len(),
                0x4B if ctrl => s.truncate(m.cur),
                0x2E => { let e = if ctrl { word(&s, m.cur, 1) } else { (m.cur + 1).min(s.len()) }; s.drain(m.cur..e); }
                8 => { let b = if ctrl { word(&s, m.cur, -1) } else { m.cur.saturating_sub(1) }; s.drain(b..m.cur); m.cur = b }
                0x56 if ctrl => for c in crate::win::paste().chars() { if (c as u32) < 256 && s.len() < max { s.insert(m.cur, c); m.cur += 1 } },
                13 | 27 => used = false,
                _ if c >= ' ' && (c as u32) < 256 => {
                    let all: String = s.iter().collect();
                    if (if colored { len(&all) } else { s.len() }) < max { s.insert(m.cur, c); m.cur += 1 }
                }
                _ => used = false,
            }
            if used { return if s == before { Out::None } else { cfg.set(&key, &s.iter().collect::<String>()); if m.is_line() { Out::None } else { Out::Set(key) } } }
        }
        if m.canvas && matches!(k, 9 | 0x25..=0x28) {
            if k == 9 { m.sel = (m.sel + if unsafe { crate::win::GetKeyState(0x10) < 0 } { n - 1 } else { 1 }) % n; }
            else if let Some((_, [l, b, r, t])) = m.hits.iter().find(|(i, _)| *i == m.sel) {
                let (x, y) = ((l+r)*0.5, (b+t)*0.5);
                let mut best = f32::MAX;
                for &(i, [l,b,r,t]) in &m.hits {
                    let (dx,dy) = ((l+r)*0.5-x, (b+t)*0.5-y);
                    let (along,across) = match k { 0x25 => (-dx,dy), 0x27 => (dx,dy), 0x26 => (dy,dx), _ => (-dy,dx) };
                    let cost = along*along + across*across*4.0;
                    if along > 0.001 && cost < best { best = cost; m.sel = i; }
                }
            }
            return Out::None
        }
        if let Some(action) = &m.corner {
            if k == 9 { m.corner_focus = !m.corner_focus; return Out::None }
            if m.corner_focus {
                if k == 13 || k == 32 { self.rep = None; return Out::Do(action.clone()) }
                m.corner_focus = false;
                if k == 27 { return Out::None }
            }
        }
        let wrap = cfg.b("WRAP_MENU");
        let step = |sel: usize, d: i32| { let i = sel as i32 + d; if i < 0 { if wrap { n - 1 } else { 0 } } else if i as usize >= n { if wrap { 0 } else { n - 1 } } else { i as usize } };
        match k {
            // in the login menu Enter goes from the name to the password, and from there in
            13 if m.id == "login" && matches!(m.items[m.sel].kind, Kind::Text(..)) => {
                self.rep = None;
                if m.sel + 1 < n { m.sel += 1; m.cur = 9999 } else { self.stack.pop(); return Out::Do("login".into()) }
            }
            27 => { self.rep = None; self.stack.pop(); if self.stack.is_empty() { return Out::Closed } }
            0x26 | 0x28 => {
                let d = if k == 0x26 { -1 } else { 1 };
                // plain information is passed over
                for _ in 0..m.items.len() { m.sel = step(m.sel, d); if !matches!(m.items[m.sel].kind, Kind::Note) { break } }
                if let Kind::Text(k, ..) = &m.items[m.sel].kind { m.cur = cfg.s(k).chars().count() }
            }
            0x21 | 0x22 | 0x24 | 0x23 if skin::layout(if m.id == "main" && !m.home { "pause" } else { &m.id }).is_some() => {
                let l = skin::layout(if m.id == "main" && !m.home { "pause" } else { &m.id }).unwrap();
                let page = ((l.top - l.bottom) / l.row_gap).floor().max(1.0) as usize;
                m.sel = match k { 0x24 => 0, 0x23 => n - 1, 0x21 => m.sel.saturating_sub(page), _ => (m.sel + page).min(n - 1) };
                let d = if k == 0x21 || k == 0x24 { 1 } else { -1 };
                for _ in 0..n { if !matches!(m.items[m.sel].kind, Kind::Note) { break } m.sel = step(m.sel, d); }
            }
            0x25 | 0x27 => { let d = if k == 0x25 { -1 } else { 1 }; return change(&m.items[m.sel].kind, d, cfg) }
            8 | 0x2E => if let Kind::Key(a) = &m.items[m.sel].kind { let a = a.clone(); cfg.binds.retain(|b| b.1 != a); return Out::Set("KEYBOARD".into()) },
            // the key itself writes nothing; its letter comes separately
            32 if matches!(m.items[m.sel].kind, Kind::Text(..)) => {}
            13 | 32 => {
                self.rep = None;
                match &m.items[m.sel].kind {
                    Kind::Exit => { self.stack.pop(); if self.stack.is_empty() { return Out::Closed } }
                    Kind::Sub(id) => { let id = id.clone(); if id=="display" {cfg.reset_display_draft();} self.enter(&id, cfg) }
                    Kind::Do(a) => return Out::Do(a.clone()),
                    Kind::Key(a) => self.grab = Some(a.clone()),
                    Kind::Toggle(_) | Kind::Pick(..) => return change(&m.items[m.sel].kind, 1, cfg),
                    Kind::Num(key, ..) if skin::layout(&m.id).is_some() => self.number = Some((key.clone(), num(cfg.f(key)))),
                    Kind::Text(..) if m.is_line() => { let id = m.id.clone(); self.stack.pop(); return Out::Do(id) }
                    _ => {}
                }
            }
            _ => {}
        }
        Out::None
    }
    /// The entry under the mouse, if it can be chosen.
    fn under(m: &Menu, y: f32) -> Option<usize> { (0..m.items.len()).find(|i| (m.y(*i) - y).abs() < m.th() * 0.5 && !matches!(m.items[*i].kind, Kind::Note)) }
    /// The mouse moved: what it is on is chosen. Only for plugins that ask for it.
    pub fn point(&mut self, x: f32, y: f32, cfg: &Cfg) {
        if self.page.is_some() || self.grab.is_some() || self.typing() { return }
        if let Some(m) = self.stack.last_mut() {
            let [l,b,r,t] = m.corner_hit;
            m.corner_focus = m.corner.is_some() && x >= l && x <= r && y >= b && y <= t;
            if m.corner_focus { return }
            if let Some(i) = if m.canvas || skin::layout(if m.id == "main" && !m.home { "pause" } else { &m.id }).is_some() { m.skin_under(x, y) } else { Self::under(m, y) } { if i != m.sel { m.sel = i; if let Kind::Text(k, ..) = &m.items[i].kind { m.cur = cfg.s(k).chars().count() } } } }
    }
    /// The mouse pulls the slider it went down on.
    pub fn slide(&mut self, x: f32, cfg: &mut Cfg) -> Out {
        let Some(Kind::Num(k, lo, hi, s)) = self.stack.last().map(|m| &m.items[m.sel].kind) else { self.held = false; return Out::None };
        let f = ((x - self.rail.0) / (self.rail.1 - self.rail.0).max(1e-6)).clamp(0.0, 1.0) as f64;
        let v = num((lo + (f * (hi - lo) / s).round() * s).clamp(*lo, *hi));
        if num(cfg.f(k)) == v { return Out::None }
        let k = k.clone();
        cfg.set(&k, &v);
        Out::Set(k)
    }
    /// Is the mouse on the slider of the chosen row?
    pub fn grips(&self, x: f32, y: f32) -> bool { dressed().sliders && self.page.is_none() && x > self.rail.0 - 0.02 && x < self.rail.1 + 0.02 && self.stack.last().is_some_and(|m| matches!(m.items[m.sel].kind, Kind::Num(..)) && Self::under(m, y) == Some(m.sel)) }
    /// A mouse button in a menu as the key it stands for: left chooses, right goes back, or down for a value; the wheel moves.
    pub fn click(&self, b: u16, x: f32, y: f32) -> u32 {
        if self.page.is_some() { return if b == 0x204 { 0x26 } else if b == 0x205 { 0x28 } else { 13 } }
        let Some(m) = self.stack.last() else { return 0 };
        if b == 0x201 && m.corner_focus { return 13 }
        let value = matches!(m.items[m.sel].kind, Kind::Num(..) | Kind::Pick(..) | Kind::Color(_));
        let on = (if m.canvas || skin::layout(if m.id == "main" && !m.home { "pause" } else { &m.id }).is_some() { m.skin_under(x, y) } else { Self::under(m, y) }) == Some(m.sel);
        match b { 0x201 if on => if value && !(skinned() && matches!(m.items[m.sel].kind, Kind::Num(..))) { 0x27 } else { 13 }, 0x203 if on && value => 0x25, 0x203 => 27, 0x204 => 0x26, 0x205 => 0x28, _ => 0 }
    }
    pub fn draw(&mut self, r: &mut Renderer, cfg: &Cfg, now: f64, ts: f32) {
        self.frame = self.frame.wrapping_add(1);
        let asp = aspect_w(r.size);
        if let Some(p) = &self.page {
            let (thin, n) = (r.size.1 as f32 / r.size.0 as f32, p.title.chars().count() as f32 + 1.0);
            let k = (1.8 / (0.1 * thin * n)).min(1.0);
            r.text(0.0, 0.8, 0.1 * thin * k, 0.17 * k, &p.title, 0, WHITE, None, Codes::Use);
            let mut f = Field::new(r.size, -0.8, 0.6, thin / 30.0, 0.06);
            for l in p.text.lines().skip(p.from) { if f.bottom() < -1.0 { break } r.write(&mut f, l, Codes::Use); r.write(&mut f, "0xRESETT\n", Codes::Use) }
            return;
        }
        if self.stack.last().is_some_and(|m| m.canvas) { return }
        if self.draw_skin(r, cfg, now, ts) { return }
        let Some(m) = self.stack.last_mut() else { return };
        m.scroll(ts);
        let w = 0.05 * r.size.1 as f32 / r.size.0 as f32 * 4.0 / 3.0;
        let (top, bot) = (m.top(), -1.0 + m.below);
        if let Kind::Color(_) = m.items[m.sel].kind { let c = crate::scene::valid(cfg.color().map(|c| c as f32 / 15.0), 1.0); r.rect(0.8, -0.98, 0.98, -0.8, [c[0], c[1], c[2], 1.0]) }
        let d = dressed();
        // a menu at the left: names from one edge, values from a second one, on a panel as wide as they need
        let left = d.left && !m.is_line();
        let (th, one) = (m.th(), r.size.1 as f32 / r.size.0 as f32 * 16.0 / 9.0);
        let wide = m.items.iter().any(|i| !matches!(i.kind, Kind::Sub(_) | Kind::Do(_) | Kind::Exit)) || m.id.starts_with("plug");
        let (w, edge, end) = (if proportional_on() { th * 0.5 * r.size.1 as f32 / r.size.0 as f32 } else { w * d.rows }, d.edge * one - 1.0, ((d.edge + if wide { 1.09 } else { 0.36 }) * one - 1.0).min(1.0));
        if left { if let Some(c) = d.panel { r.rect(-1.0, -1.0, end, 1.0, [c[0], c[1], c[2], 0.96]) } }
        let fit = |s: &str, x: f32, to: f32| (((to - x) / (w * if proportional_on() { cells(&plain(s)) } else { len(s) as f32 }.max(1.0))).min(1.0), x);
        let low = |s: &str| if d.lower && !s.contains("0x") { s.to_lowercase() } else { s.into() };
        let glow = if d.bar.is_some() || d.mark.is_some() { 1.0 } else { 1.0 + 0.3 * (now * 10.0).sin() as f32 };
        for (i, it) in m.items.iter().enumerate() {
            let (y, on) = (m.y(i), i == m.sel);
            let mut a = 1.0;
            if !on { if y <= bot || y >= top { continue } if y < bot + 0.1 { a = (y - bot) / 0.1 } if y > top - 0.1 { a = (top - y) / 0.1 } }
            let c = if on { [d.on[0] * glow, d.on[1] * glow, d.on[2] * glow, 1.0] } else { [d.text[0], d.text[1], d.text[2], a] };
            if let Some(b) = d.bar.filter(|_| on && !matches!(it.kind, Kind::Note)) { let (a, e) = if left { (edge - 0.02 * one, end - 0.03 * one) } else { (-0.95, 0.95) }; r.rect(a, y - th * 0.46, e, y + th * 0.46, [b[0], b[1], b[2], 1.0]) }
            if let Some(b) = d.mark.filter(|_| on && left) { let c = [b[0], b[1], b[2], 1.0]; let (x, px) = (edge - 0.03 * one, 2.0 / r.size.1 as f32); r.rect(x, y - th * 0.25, x + 0.004 * one, y + th * 0.25, c); r.rect(x, y - th * 0.25, x + 0.014 * one, y - th * 0.25 + 3.0 * px, c) }
            let name = low(&it.text);
            let mut cur = None;
            let mut codes = Codes::Use;
            let v = match &it.kind {
                Kind::Sub(_) | Kind::Do(_) | Kind::Exit | Kind::Note => { if left { let (k, x) = fit(&name, edge, end - 0.03 * one); r.text(x, y, w * k, th * k, &name, -1, c, None, Codes::Use) } else { r.text(m.center, y, w, th, &it.text, 0, c, None, Codes::Use) } continue }
                Kind::Toggle(k) => t(if cfg.b(k) { "menuitem_toggle_on" } else { "menuitem_toggle_off" }),
                Kind::Pick(k, v) => pick(cfg, k, v).map_or(cfg.s(k).to_string(), |i| v[i].1.clone()),
                Kind::Num(k, ..) => num(cfg.f(k)),
                Kind::Color(k) => cfg.i(k).to_string(),
                Kind::Text(k, ..) => {
                    if on { cur = Some((if self.frame & 32 != 0 { 2 } else { 1 }, m.cur)); codes = Codes::Show }
                    if k == "USER_1" || k == ".USER" { codes = Codes::Ignore }
                    if k == ".PASS" { "*".repeat(cfg.s(k).chars().count()) } else { cfg.s(k).to_string() }
                }
                Kind::Key(a) => if on && self.grab.is_some() { t("input_press_any_key") } else {
                    let k: Vec<String> = cfg.binds.iter().filter(|b| b.1 == *a).map(|b| binds::shown(b.0)).collect();
                    if k.is_empty() { t("input_items_unbound") } else { k.join(", ") }
                },
            };
            if left {
                let mid = edge + (end - edge) * 0.55;
                let (k, x) = fit(&name, edge, mid - 0.02 * one); r.text(x, y, w * k, th * k, &name, -1, c, None, Codes::Use);
                let mut mid = mid;
                if let (true, Kind::Num(n, lo, hi, _)) = (d.sliders, &it.kind) {
                    // a line to pull along, and the number behind it
                    let (a, b, px) = (mid, mid + 0.3 * one, 2.0 / r.size.1 as f32);
                    let at = a + (b - a) * ((cfg.f(n) - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
                    let [q, g, h] = d.text;
                    r.rect(a, y - px, b, y + px, [q, g, h, 0.25 * c[3]]); r.rect(a, y - px, at, y + px, [q, g, h, 0.6 * c[3]]); r.rect(at - 0.004 * one, y - th * 0.2, at + 0.004 * one, y + th * 0.2, [q, g, h, c[3]]);
                    if on { self.rail = (a, b) }
                    mid = b + 0.04 * one;
                }
                let v = if matches!(it.kind, Kind::Toggle(_) | Kind::Pick(..) | Kind::Key(_)) { low(&v) } else { v };
                let (k, x) = fit(&v, mid, end - 0.04 * one); r.text(x, y, w * k, th * k, &v, -1, c, cur, codes);
                continue
            }
            r.text(m.center - 0.02, y, w, th, &it.text, 1, c, None, Codes::Use);
            r.text(m.center + 0.02, y, w, th, &v, -1, c, cur, codes);
        }
        if left { let big = if m.home { 1.2 * d.heading } else { 1.2 }; let title = low(&m.title); let (k, x) = if m.home && d.heading > 1.0 { (1.0, edge) } else { fit(&title, edge, edge + (end - 0.03 * one - edge) / big) }; let k = k * big; r.text(x, top + TH * big.max(1.7) / 1.7, w * k, th * k, &title, -1, d.title, None, Codes::Use) }
        else { r.text(0.0, top + TH * 1.2, 0.05 * 1.2 * asp, TH * 1.2, &m.title, 0, d.title, None, Codes::Use) }
        if m.is_line() { return }
        if !left { arrows(r, m.y(m.items.len() - 1) < bot + 0.1, m.y(0) > top, top, bot, now) }
        let it = &m.items[m.sel];
        let mut help = it.help.clone();
        if let Kind::Pick(k, v) = &it.kind { if let Some(i) = pick(cfg, k, v) { help = format!("{help}\n{}", v[i].2) } }
        let mut f = Field::new(r.size, -0.95, bot - 0.04, CW * asp, CH).color(d.help, 1.0); let k = if crate::text::proportional_on() { 0.8 } else { 0.62 };
        if left { f = Field::new(r.size, edge, bot - 0.04, CW * asp * k, CH * k).color(d.help, 1.0); f.width = ((end - 0.03 * one - edge) / f.cw) as i32 } else {
        f.width = (if matches!(it.kind, Kind::Color(_)) { 1.7 } else { 1.9 } / f.cw) as i32 }
        if left { help = low(&help) }
        r.write(&mut f.own(r.size), &help, Codes::Use);
    }
}
fn cfg_len(_: &str) -> usize { 9999 }
pub fn arrows(r: &mut Renderer, down: bool, up: bool, top: f32, bot: f32, now: f64) {
    let mut arrow = |y: f32, d: f32| {
        const S: f32 = 0.05;
        let p = [(0.0, 2.0 * d), (1.0, 0.0), (0.3, 0.0), (0.3, -2.0 * d), (-0.3, -2.0 * d), (-0.3, 0.0), (-1.0, 0.0)].map(|(x, k)| [0.9 + x * S, y + k * S, 0.0]);
        let c = dressed().arrows; let c = [c[0], c[1], c[2], 0.5];
        r.flat(T::None);
        for i in 0..7 { r.line(p[i], p[(i + 1) % 7], c, c, false) }
    };
    if down && now as i64 % 2 != 0 { arrow(bot + 0.1, -1.0) }
    if up && now as i64 % 2 == 0 { arrow(top, 1.0) }
}
fn pick(cfg: &Cfg, k: &str, v: &[(String, String, String)]) -> Option<usize> { v.iter().position(|c| c.0 == cfg.s(k)).or_else(|| { let x: f64 = cfg.s(k).parse().ok()?; v.iter().position(|c| c.0.parse() == Ok(x)) }) }
fn change(k: &Kind, d: i32, cfg: &mut Cfg) -> Out {
    let (k, v) = match k {
        Kind::Toggle(k) => (k, if cfg.b(k) { "0".into() } else { "1".to_string() }),
        Kind::Pick(k, v) => (k, v[(pick(cfg, k, v).unwrap_or(0) as i32 + d).rem_euclid(v.len() as i32) as usize].0.clone()),
        Kind::Num(k, lo, hi, s) => (k, num((cfg.f(k) + s * d as f64).clamp(*lo, *hi))),
        Kind::Color(k) => (k, (cfg.i(k) + d).clamp(0, 15).to_string()),
        _ => return Out::None,
    };
    let k = k.clone();
    cfg.set(&k, &v);
    Out::Set(k)
}
/// The slowly drifting grid behind the menus, or a plugin's sky and ground from a slowly turning place.
pub fn backdrop(r: &mut Renderer, now: f64, c: C4, m: &mut [f32; 16]) {
    if let Some(a) = r.arena.clone().filter(|a| !a.sky.is_empty() && !a.ground.is_empty()) {
        let (s, c) = (2.2 + now * 0.01).sin_cos();
        let y = 0.55;
        *m = crate::camera::matrix(v2(0.0, 0.0), 12.0, v2(c, s), -0.12, v2(0.0, 0.0), y * r.size.0 as f64 / r.size.1 as f64, y, 0.1);
        r.arena_ground(&a, v2(0.0, 0.0), 12.0);
        return;
    }
    let s = r.size.0 as f64 * 3.0 / (r.size.1 as f64 * 4.0);
    let m = [[0.8 * s, 0.2 * s], [-0.2, 0.8]];
    let (x1, y1) = (now / 3.0, now / 5.0);
    let (x2, y2) = ((x1 * m[0][0] + y1 * m[1][0]).fract(), (x1 * m[0][1] + y1 * m[1][1]).fract());
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    let (x, y) = ((x2 * m[1][1] - y2 * m[1][0]) / det, (y2 * m[0][0] - x2 * m[0][1]) / det);
    let at = |u: f64, v: f64| ((u * m[0][0] + v * m[1][0]) as f32, (u * m[0][1] + v * m[1][1]) as f32);
    r.flat(T::Floor);
    let q = [(-1.0, -1.0, at(x, y)), (1.0, -1.0, at(x + 16.0, y)), (1.0, 1.0, at(x + 16.0, y - 12.0)), (-1.0, 1.0, at(x, y - 12.0))].map(|(a, b, t)| [a, b, 0.0, t.0, t.1]);
    r.quad(q, c);
}
pub fn title(r: &mut Renderer, a: f32) { r.flat(T::Title); r.quad([[-1.0, -1.0, 0.0, 0.0, 1.0], [1.0, -1.0, 0.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0, 0.0], [-1.0, 1.0, 0.0, 0.0, 0.0]], [1.0, 1.0, 1.0, a]) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_menu_has_its_texts() {
        let cfg = Cfg::new();
        let ids: Vec<&str> = TABLE.lines().filter_map(|l| l.strip_prefix("= ")).map(|l| l.split(' ').next().unwrap()).collect();
        for id in &ids { for (g, n) in [(false, false), (true, false), (true, true)] {
            let m = Menu::build(id, &cfg, g, n);
            assert!(!m.items.is_empty(), "{id}");
            for s in m.items.iter().flat_map(|i| [&i.text, &i.help]).chain([&m.title]) { assert!(!(s.contains('_') && !s.contains(' ')), "{id}: no text for {s}") }
            for i in &m.items { if let Kind::Pick(k, v) = &i.kind { for o in v { assert!(!o.1.contains('_') && o.2 != format!("{}_help", o.1), "{k}: no text for {}", o.1) } } match &i.kind { Kind::Sub(k) => assert!(ids.contains(&&**k) || k.starts_with("book"), "{k}"), Kind::Toggle(k) | Kind::Pick(k, _) | Kind::Color(k) | Kind::Num(k, ..) => assert!(cfg.has(k), "{k}"), _ => {} } }
        } }
    }
    #[test] fn appearance_choices_name_imported_modes_and_preserve_filters() {
        lay("= appearance appearance\ns .FLOOR_STYLE floor help 0:clear 1:textured\ns .BIKE_FINISH bike help 0:solid 1:textured\n! back back help\n");
        for detail in 0..=3 { for filter in [-1, 0, 9728, 9729, 9984, 9987] {
            let mut cfg=Cfg::new();
            cfg.set("FLOOR_DETAIL",&detail.to_string());
            for k in ["TEXTURE_MODE_0", "TEXTURE_MODE_2"] { cfg.set(k,&filter.to_string()); }
            let mut ui=Ui::default(); ui.enter("appearance",&mut cfg);
            let selected=|ui:&Ui,cfg:&Cfg,n:usize| match &ui.stack.last().unwrap().items[n].kind {Kind::Pick(k,v)=>pick(cfg,k,v).unwrap(),_=>panic!()};
            assert_eq!(selected(&ui,&cfg,0),usize::from(detail!=0));
            assert_eq!(selected(&ui,&cfg,1),usize::from(filter>=0));
            assert_eq!((cfg.i("FLOOR_DETAIL"),cfg.i("TEXTURE_MODE_0"),cfg.i("TEXTURE_MODE_2")),(detail,filter,filter),"opening must not change real preferences");
            let expected=if filter>0 {filter} else {9987};
            for _ in 0..4 {
                let textured=selected(&ui,&cfg,0)==0;
                ui.key(0x27,'\0',0,&mut cfg,0.0); ui.up();
                assert_eq!(cfg.i("FLOOR_DETAIL"),if textured {2} else {0});
                if textured {assert_eq!(cfg.i("TEXTURE_MODE_0"),expected);}
            }
            ui.stack.last_mut().unwrap().sel=1;
            for _ in 0..4 {
                let textured=selected(&ui,&cfg,1)==0;
                ui.key(0x27,'\0',0,&mut cfg,0.0); ui.up();
                assert_eq!(cfg.i("TEXTURE_MODE_2"),if textured {expected} else {-1});
            }
            cfg.set(".BIKE_FINISH","0"); ui.close(); ui.enter("appearance",&mut cfg);
            assert_eq!(selected(&ui,&cfg,1),0);
            ui.stack.last_mut().unwrap().sel=1;
            ui.key(13,'\0',0,&mut cfg,0.0);
            assert_eq!(cfg.i("TEXTURE_MODE_2"),9987,"reopening with solid uses the source fallback filter");
        } }
        lay("");
    }
    #[test] fn a_plugins_menu_has_gaps_a_way_back_and_sliders() {
        lay("= main a\n> play x\ngap net\ngap\n! back a b game\n! quit a b !game\n= sound a\nr CAMERA_CUSTOM_RISE 0 100 .5 a b\n= keys_all a\n! back a b\n");
        let cfg = Cfg::new();
        for (g, n) in [(false, 2), (true, 2)] { let m = Menu::build("main", &cfg, g, false); let k: Vec<bool> = m.items.iter().filter(|i| !matches!(&i.kind, Kind::Do(a) if a == "plugins")).map(|i| i.gap).collect(); assert_eq!((k.len(), k.last()), (n, Some(&true)), "{g}"); }
        let m = Menu::build("keys_all", &cfg, false, false);
        assert_eq!((m.items.iter().filter(|i| matches!(i.kind, Kind::Exit)).count(), m.items.iter().filter(|i| i.gap).count()), (1, 3)); assert!(matches!(&m.items[1].kind, Kind::Key(k) if k.contains("TURN")), "the driving keys come first");
        let (mut u, mut c) = (Ui::default(), Cfg::new());
        u.enter("sound", &mut c); u.rail = (0.0, 1.0);
        assert_eq!(u.slide(0.252, &mut c), Out::Set("CAMERA_CUSTOM_RISE".into())); assert_eq!(c.f("CAMERA_CUSTOM_RISE"), 25.0);
        assert_eq!(u.slide(0.251, &mut c), Out::None); u.slide(9.0, &mut c); assert_eq!(c.f("CAMERA_CUSTOM_RISE"), 100.0);
        lay("");
    }
    #[test] fn a_space_is_a_letter_where_text_is_written() {
        let mut cfg = Cfg::new(); let mut u = Ui::default();
        u.push(Menu::line("say", "Say:".into(), "hi", &mut cfg, 80));
        assert!(u.writes());
        assert_eq!(u.key(0, ' ', 0, &mut cfg, 0.0), Out::None);
        assert_eq!(u.key(0, 'x', 0, &mut cfg, 0.0), Out::None);
        assert_eq!(cfg.s(".LINE"), "hi x");
        assert_eq!(u.key(32, '\0', 57, &mut cfg, 0.0), Out::None);
        assert!(u.typing());
        assert_eq!(u.key(13, '\0', 28, &mut cfg, 0.0), Out::Do("say".into()));
        u.enter("camera", &mut cfg);
        assert!(!u.writes());
    }
    #[test] fn keys_move_and_change() {
        let mut cfg = Cfg::new(); let mut u = Ui::default();
        u.enter("camera", &mut cfg);
        let mut k = |u: &mut Ui, k: u32, c: char| u.key(k, c, 0, &mut cfg, 0.0);
        k(&mut u, 0x28, '\0'); assert_eq!(k(&mut u, 0x27, '\0'), Out::Set("START_FOV_1".into()));
        k(&mut u, 0x26, '\0'); k(&mut u, 0x26, '\0'); assert_eq!(k(&mut u, 13, '\0'), Out::Closed);
        u.enter("player", &mut Cfg::new()); k(&mut u, 'x' as u32, 'x'); k(&mut u, 8, '\0'); k(&mut u, 8, '\0');
        assert_eq!((cfg.i("START_FOV_1"), cfg.s("PLAYER_1")), (90, "Player "));
    }
}

/// Whether a styled page suppresses its decorative background and row motion.
pub fn plain_page(id: &str) -> bool { skin::layout(id).is_some_and(|l| l.plain) }
