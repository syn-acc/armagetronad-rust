//! One plugin's script and what it can call. The Lua side, with all limits, is ../lua/shim.c.
use super::{json::Json, pack::*};
use std::{cell::RefCell, collections::BTreeMap, ffi::{c_char, c_int, c_void, CStr, CString}, rc::Rc};

fn text_width(s: &str, size: f32, scale: f32) -> f32 {
    if !crate::native_font::enabled() { return crate::text::cells(s)*size*0.5 }
    let scale=if scale>0.0 {scale} else {1.0};
    let pixels=(size*scale*0.8).round().clamp(1.0,96.0) as u8;
    s.chars().map(|c| crate::native_font::measure(if c as u32<=255 {c as u8} else {b'?'},pixels).map_or(0.0,|m| m.advance as f32/scale)).sum()
}

#[repr(C)] pub struct Val { kind: c_int, n: f64, s: *const u8, len: usize }
extern "C" {
    fn rcl_lua_new() -> *mut c_void;
    fn rcl_lua_free(s: *mut c_void);
    fn rcl_lua_define(s: *mut c_void, table: *const c_char, name: *const c_char, id: c_int, value: *const c_char) -> c_int;
    fn rcl_lua_load(s: *mut c_void, code: *const u8, len: usize, name: *const c_char, secs: f64) -> c_int;
    fn rcl_lua_has(s: *mut c_void, name: *const c_char) -> c_int;
    fn rcl_lua_call(s: *mut c_void, name: *const c_char, r: c_int, args: *const Val, n: c_int, secs: f64, out: *mut Val) -> c_int;
    fn rcl_lua_unref(s: *mut c_void, r: c_int);
    fn rcl_lua_reason(s: *mut c_void) -> *const c_char;
    #[cfg(test)] fn rcl_lua_why(s: *mut c_void) -> c_int;
    fn rcl_lua_spent(s: *mut c_void) -> f64;
}

/// Where the script is while it runs: what it may do depends on it.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum At { #[default] Anywhere, Frame, Page, Press, Settings, ReplyPress }
#[derive(Clone)]
pub enum Draw { Gauge(f64, f64, (f64, f64, f64), bool, bool), Text(f32, f32, f32, String, [f32; 4]), Rect([f32; 4], [f32; 4]), Line([f32; 4], f32, [f32; 4]), Image(String, [f32; 4], [f32; 4]), Disc([f32; 3], [f32; 4]) }
pub enum Row { Canvas, Gap, Heading(String), Text(String), Button(String, i32), Page(String, String), Toggle(String, String), Num(String, String, f64, f64, f64), Choice(String, String, Vec<String>), Input(String, String, usize), Key(String) }
/// What a script asks of the client; done once its call is over.
pub enum Ask { Log(String), Web { post: Option<String>, host: String, path: String, token: String, call: i32, kind: u8, gesture: bool }, Open(String), Join(String), Refresh, Play(String, f64), Preset(String, String), Page(String), Back }
#[derive(Clone, Default)]
pub struct Me { pub id: u16, pub team: String, pub name: String, pub alive: bool, pub score: i32, pub ping: f64, pub speed: f64, pub rubber: f64, pub rubber_max: f64, pub brakes: f64 }
#[derive(Clone, Default)]
pub struct Player { pub id: u16, pub life: u16, pub name: String, pub team: String, pub color: [f32; 3], pub score: i32, pub alive: bool, pub own: bool, pub ping: f64 }
#[derive(Clone, Default)]
pub struct Cycle { pub name: String, pub own: bool, pub alive: bool, pub x: f64, pub y: f64, pub dx: f64, pub dy: f64, pub speed: f64 }
#[derive(Clone, Default)]
pub struct Team { pub name: String, pub color: [f32; 3], pub score: i32 }
/// What scripts can see of the game, taken once a frame.
#[derive(Clone, Default)]
pub struct Snap { pub scoreboard: (Vec<crate::hud::Row>, Vec<crate::hud::TeamRow>), pub time: Option<f64>, pub watched: Option<Me>, pub teams: Vec<Team>, pub me: Option<Me>, pub players: Vec<Player>, pub fps: u32, pub address: Option<String>, pub ticket: String, pub cycles: Option<Vec<Cycle>>, pub width: f32, pub running: Vec<String>, pub fastest: (f64, String), pub shows: Vec<&'static str>, pub scores: bool, pub presets: BTreeMap<String, String>, pub clock: f64, pub gauges: [(f64, f64, f64); 2], pub scale: f32, pub menu: String, pub selection_text: String, pub selection: String, pub motion: bool, pub selected: usize, pub corner: bool, pub loading: bool }
#[derive(Default)]
pub struct Host { pub info: Info, pub files: Rc<Files>, pub at: At, pub snap: Rc<Snap>, pub settings: BTreeMap<String, Json>, pub changed: bool, pub draw: Vec<Draw>, pub regions: Vec<(usize, [f32; 4])>, pub rows: Vec<Row>, pub asks: Vec<Ask>, pub replaces: std::collections::BTreeSet<String>, answer: Vec<u8>, line_cache: std::collections::VecDeque<(String, Rc<Vec<[f32; 4]>>)>, ring_cache: Option<([f64;5], Rc<Vec<[f32;4]>>)>, frame_cache: Option<FrameCache> }
struct FrameCache { key: String, menu: String, selected: usize, width: f32, scale: f32, draw: Vec<Draw>, regions: Vec<(usize, [f32; 4])> }

#[derive(Clone, Copy, PartialEq)]
#[repr(i32)]
enum F { Log, Has, Encode, Decode, Width, Height, Text, TextWidth, Rect, Line, Image, Time, Me, Players, Fps, Get, Set, MText, MButton, MPage, MToggle, MNumber, MChoice, MInput, MKey, Refresh, Play, WGet, WPost, WOpen, Address, Ticket, Join, Cycles, Replace, Fastest, Shows, Scores, Clock, Ink, DrawTime, Scale, Current, Disc, Preset, Heading, Gap, Teams, Watched, Canvas, Region, Go, Back, WForm, WDelete, SecretGet, SecretPut, SecretRemove, ResourceGauges, Lines, Ring, Recall, Remember, Scoreboard }
const API_LIST: [(&str, &str, F, &str); 64] = [
    ("game", "scoreboard", F::Scoreboard, "game"),
    ("draw", "recall", F::Recall, "hud"), ("draw", "remember", F::Remember, "hud"),
    ("draw", "ring", F::Ring, "hud"),
    ("draw", "lines", F::Lines, "hud"),
    ("draw", "resource_gauges", F::ResourceGauges, "hud"),
    ("web", "form", F::WForm, "web"), ("web", "delete", F::WDelete, "web"),
    ("credentials", "get", F::SecretGet, "credentials"), ("credentials", "put", F::SecretPut, "credentials"), ("credentials", "remove", F::SecretRemove, "credentials"),
    ("menu", "canvas", F::Canvas, "menu"), ("menu", "region", F::Region, "menu"), ("menu", "go", F::Go, "menu"), ("menu", "back", F::Back, "menu"),
    ("game", "teams", F::Teams, "game"), ("game", "watched", F::Watched, "game"),
    ("menu", "gap", F::Gap, "menu"),
    ("menu", "preset", F::Preset, "menu"), ("menu", "heading", F::Heading, "menu"),
    ("draw", "disc", F::Disc, "hud"),
    ("draw", "time", F::DrawTime, "hud"), ("draw", "scale", F::Scale, "hud"), ("menu", "current", F::Current, "menu"),
    ("draw", "ink", F::Ink, "hud"),
    ("draw", "replace", F::Replace, "hud"), ("game", "fastest", F::Fastest, "game"), ("game", "shows", F::Shows, "game"), ("game", "scores", F::Scores, "game"), ("game", "clock", F::Clock, "game"),
    ("", "log", F::Log, ""), ("plugin", "has", F::Has, ""), ("json", "encode", F::Encode, ""), ("json", "decode", F::Decode, ""),
    ("draw", "width", F::Width, "hud"), ("draw", "height", F::Height, "hud"), ("draw", "text", F::Text, "hud"), ("draw", "text_width", F::TextWidth, "hud"), ("draw", "rect", F::Rect, "hud"), ("draw", "line", F::Line, "hud"), ("draw", "image", F::Image, "hud"),
    ("game", "time", F::Time, "game"), ("game", "me", F::Me, "game"), ("game", "players", F::Players, "game"), ("game", "fps", F::Fps, "game"),
    ("settings", "get", F::Get, "settings"), ("settings", "set", F::Set, "settings"),
    ("menu", "text", F::MText, "menu"), ("menu", "button", F::MButton, "menu"), ("menu", "page", F::MPage, "menu"), ("menu", "toggle", F::MToggle, "menu"), ("menu", "number", F::MNumber, "menu"), ("menu", "choice", F::MChoice, "menu"), ("menu", "input", F::MInput, "menu"), ("menu", "key", F::MKey, "menu"), ("menu", "refresh", F::Refresh, "menu"),
    ("sound", "play", F::Play, "sound"), ("web", "get", F::WGet, "web"), ("web", "post", F::WPost, "web"), ("web", "open", F::WOpen, "web"),
    ("server", "address", F::Address, "server"), ("server", "ticket", F::Ticket, "server"), ("server", "join", F::Join, "join"), ("practice", "cycles", F::Cycles, "practice"),
];
const MOST_DRAWN: usize = 2000;
const MOST_ROWS: usize = 60;

thread_local! { static HOST: RefCell<Host> = RefCell::new(Host::default()); }
#[no_mangle] extern "C" fn rcl_now() -> f64 { thread_local! { static T: std::time::Instant = std::time::Instant::now(); } T.with(|t| t.elapsed().as_secs_f64()) }

fn latin(b: &[u8]) -> String { b.iter().map(|c| *c as char).collect() }
/// The answer's bytes, as shim.c reads them.
#[derive(Default)]
struct Out(Vec<u8>);
impl Out {
    fn num(&mut self, n: f64) -> &mut Self { if n == n.floor() && n.abs() < 1e15 { self.0.push(b'i'); self.0.extend((n as i64).to_le_bytes()) } else { self.0.push(b'd'); self.0.extend(n.to_le_bytes()) } self }
    fn bool(&mut self, b: bool) -> &mut Self { self.0.push(if b { b't' } else { b'f' }); self }
    fn bytes(&mut self, b: impl ExactSizeIterator<Item = u8>) -> &mut Self { self.0.push(b's'); self.0.extend((b.len() as u32).to_le_bytes()); self.0.extend(b); self }
    fn str(&mut self, s: &str) -> &mut Self { let v: Vec<u8> = s.chars().map(|c| if c as u32 > 255 { b'?' } else { c as u8 }).collect(); self.bytes(v.into_iter()) }
    fn op(&mut self, c: u8) -> &mut Self { self.0.push(c); self }
    fn field(&mut self, k: &str, f: impl FnOnce(&mut Self) -> &mut Self) -> &mut Self { self.str(k); f(self); self.op(b'=') }
    fn json(&mut self, j: &Json) -> &mut Self {
        match j {
            Json::Null => self.op(b'n'), Json::Bool(b) => self.bool(*b), Json::Num(n) => self.num(*n), Json::Str(s) => self.str(s),
            // null inside a list would end it early: Lua has no such thing
            Json::List(v) => { self.op(b'{'); for x in v { if *x == Json::Null { self.bool(false); } else { self.json(x); } self.op(b'+'); } self }
            Json::Obj(v) => { self.op(b'{'); for (k, x) in v { if *x != Json::Null { self.field(k, |o| o.json(x)); } } self }
        }
    }
}
struct Args<'a>(&'a [Val]);
impl<'a> Args<'a> {
    fn bytes(&self, i: usize) -> Option<&'a [u8]> { self.0.get(i).filter(|v| v.kind == 3 || v.kind == 5).map(|v| if v.len == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(v.s, v.len) } }) }
    fn kind(&self, i: usize) -> c_int { self.0.get(i).map_or(0, |v| v.kind) }
    fn need(&self, i: usize, what: &str) -> String { format!("argument {} has to be {what}", i + 1) }
    fn num(&self, i: usize) -> Result<f64, String> { self.0.get(i).filter(|v| v.kind == 2 && v.n.abs() <= 1e6).map(|v| v.n).ok_or(self.need(i, "a number of a sensible size")) }
    fn px(&self, i: usize) -> Result<f32, String> { self.num(i).map(|x| x as f32) }
    fn opt(&self, i: usize, d: f64) -> Result<f64, String> { if self.kind(i) == 0 { Ok(d) } else { self.num(i) } }
    /// One line of text; numbers and booleans are written out.
    fn line(&self, i: usize, most: usize) -> Result<String, String> {
        Ok(match self.0.get(i) {
            Some(v) if v.kind == 3 => latin(self.bytes(i).unwrap()).chars().take(most).map(|c| if c.is_control() { ' ' } else { c }).collect(),
            Some(v) if v.kind == 2 => format!("{}", v.n), Some(v) if v.kind == 1 => (v.n != 0.0).to_string(),
            _ => return Err(self.need(i, "a text")),
        })
    }
    fn color(&self, i: usize, a: usize) -> Result<[f32; 4], String> {
        let c = self.bytes(i).and_then(|b| color(&latin(b))).ok_or(self.need(i, "a colour, \"#RRGGBB\""))?;
        Ok([c[0], c[1], c[2], self.opt(a, 1.0)?.clamp(0.0, 1.0) as f32])
    }
    fn key(&self, i: usize) -> Result<String, String> { self.bytes(i).map(latin).filter(|k| key_ok(k)).ok_or(self.need(i, "a name of 1 to 32 of a-z, 0-9 and _")) }
    fn call(&self, i: usize) -> Result<i32, String> { self.0.get(i).filter(|v| v.kind == 4).map(|v| v.n as i32).ok_or(self.need(i, "a function")) }
    fn value(&self, i: usize) -> Result<Json, String> {
        match self.kind(i) {
            1 => Ok(Json::Bool(self.0[i].n != 0.0)), 2 if self.0[i].n.abs() <= 1e15 => Ok(Json::Num(self.0[i].n)),
            3 if self.0[i].len <= 200 => Ok(Json::Str(latin(self.bytes(i).unwrap()))),
            _ => Err(self.need(i, "true, false, a number, or a text of 200 letters at most")),
        }
    }
}

impl Host {
    fn drawing(&self) -> Result<(), String> {
        if self.at != At::Frame { return Err("drawing works in on_frame_hud and on_frame_menu only".into()) }
        if self.draw.len() >= MOST_DRAWN { return Err(format!("more than {MOST_DRAWN} draw calls in a frame")) }
        Ok(())
    }
    fn row(&mut self, r: Row) -> Result<(), String> {
        if self.at != At::Page { return Err("a page is built in on_menu only".into()) }
        if self.rows.len() >= MOST_ROWS { return Err(format!("more than {MOST_ROWS} rows")) }
        self.rows.push(r);
        Ok(())
    }
    /// A row that stands for a setting: it is there from now on, at its default if it was not.
    fn keyed(&mut self, a: &Args, kind: fn(&Json) -> bool) -> Result<(String, String), String> {
        if !self.info.may("settings") { return Err("a row with a name needs the permission \"settings\"".into()) }
        let (label, key, v) = (a.line(0, 80)?, a.key(1)?, a.value(2)?);
        if !kind(&v) { return Err(a.need(2, "of the row's own kind")) }
        if !self.settings.get(&key).is_some_and(kind) { self.keep(&key, v)? }
        Ok((label, key))
    }
    pub fn keep(&mut self, k: &str, v: Json) -> Result<(), String> {
        if self.settings.get(k) == Some(&v) { return Ok(()) }
        if self.settings.len() >= 64 && !self.settings.contains_key(k) { return Err("more than 64 settings".into()) }
        self.settings.insert(k.into(), v); self.changed = true;
        Ok(())
    }
    fn ask(&mut self, a: Ask) -> Result<(), String> { if self.asks.len() >= 40 { return Err("too many requests at once".into()) } self.asks.push(a); Ok(()) }
    fn pressed(&self, what: &str) -> Result<(), String> { if self.at == At::Press { Ok(()) } else { Err(format!("{what} works only when the player presses a button or key of this plugin")) } }
    /// The site and the path of an address at one of the plugin's own hosts.
    fn site(&self, a: &Args) -> Result<(String, String), String> {
        let u = a.bytes(0).map(latin).ok_or(a.need(0, "an address"))?;
        let rest = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://").filter(|r| r.starts_with("localhost:"))).ok_or("only https:// addresses work")?;
        let (h, p) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        if !self.info.hosts.iter().any(|x| x == h) { return Err(format!("{} is not in this plugin's hosts", plain(h, 100))) }
        if u.len() > 2000 || !p.bytes().all(|c| c.is_ascii_graphic()) { return Err("the address is too long or has a letter that has to be written as %XX".into()) }
        Ok((h.into(), if p.is_empty() { "/".into() } else { p.into() }))
    }
    fn run(&mut self, f: F, a: &Args, o: &mut Out) -> Result<(), String> {
        let snap = self.snap.clone();
        match f {
            F::Log => { let s = a.line(0, 200)?; if self.asks.len() < 20 { self.asks.push(Ask::Log(s)) } }
            F::Has => { let s = a.line(0, 40)?; o.bool(snap.running.contains(&s)); }
            F::Encode => { if let Some(b) = a.bytes(0).filter(|_| a.kind(0) == 5) { o.bytes(b.iter().copied()); } else { return Err(a.need(0, "a table")) } }
            F::Decode => { if let Some(j) = a.bytes(0).and_then(Json::parse) { o.json(&j); } }
            F::Width => { o.num(snap.width as f64); }
            F::Height => { o.num(1080.0); }
            F::Recall | F::Remember => {
                self.drawing()?;
                let key = a.bytes(0).filter(|b| a.kind(0) == 3 && b.len() <= 80).map(latin).ok_or(a.need(0, "a cache key of at most 80 bytes"))?;
                if f == F::Remember {
                    self.frame_cache = Some(FrameCache { key, menu: snap.menu.clone(), selected: snap.selected, width: snap.width, scale: snap.scale, draw: self.draw.clone(), regions: self.regions.clone() });
                } else if let Some(c) = self.frame_cache.as_ref().filter(|c| c.key == key && c.menu == snap.menu && c.selected == snap.selected && c.width == snap.width && c.scale == snap.scale) {
                    if self.draw.len() + c.draw.len() > MOST_DRAWN || self.regions.len() + c.regions.len() > MOST_ROWS { return Err("cached drawing exceeds the frame limits".into()) }
                    self.draw.extend(c.draw.iter().cloned()); self.regions.extend_from_slice(&c.regions); o.bool(true);
                } else { o.bool(false); }
            }
            F::Text => {
                self.drawing()?;
                let (x, y, s, size, c) = (a.px(0)?, a.px(1)?, a.line(2, 500)?, a.px(3)?.clamp(6.0, 400.0), a.color(4, 5)?);
                let w = text_width(&s,size,snap.scale);
                let x = match a.bytes(6) { None | Some(b"left") => x, Some(b"centre") => x - w * 0.5, Some(b"right") => x - w, _ => return Err(a.need(6, "\"left\", \"centre\" or \"right\"")) };
                self.draw.push(Draw::Text(x, y, size, s, c))
            }
            F::TextWidth => { o.num(text_width(&a.line(0,500)?,a.num(1)?.clamp(6.0,400.0) as f32,snap.scale) as f64); }
            F::Rect => { self.drawing()?; self.draw.push(Draw::Rect([a.px(0)?, a.px(1)?, a.px(2)?, a.px(3)?], a.color(4, 5)?)) }
            F::Line => { self.drawing()?; self.draw.push(Draw::Line([a.px(0)?, a.px(1)?, a.px(2)?, a.px(3)?], a.px(4)?.clamp(0.0, 200.0), a.color(5, 6)?)) }
            F::Lines => {
                self.drawing()?;
                let b = a.bytes(0).filter(|b| a.kind(0) == 3 && b.len() <= 192000).and_then(|b| std::str::from_utf8(b).ok()).ok_or(a.need(0, "a bounded text buffer of line coordinates"))?;
                let (width, colour) = (a.px(1)?.clamp(0.0, 200.0), a.color(2, 3)?);
                let transform = [a.opt(4,1.0)?, a.opt(5,1.0)?, a.opt(6,0.0)?, a.opt(7,0.0)?];
                let points = if let Some((_, points)) = self.line_cache.iter().find(|(key, _)| key == b) { points.clone() } else {
                    let mut points = Vec::new(); let mut p = [0.0; 4]; let mut n = 0;
                    for value in b.split_ascii_whitespace() {
                        let value: f32 = value.parse().map_err(|_| "invalid line coordinate")?;
                        if !value.is_finite() || value.abs() > 32768.0 { return Err("line coordinates must be finite and within 32768".into()) }
                        p[n] = value; n += 1;
                        if n == 4 {
                            if points.len() >= MOST_DRAWN - self.draw.len() { return Err("more than 2000 draw calls in a frame".into()) }
                            points.push(p); n = 0;
                        }
                    }
                    if n != 0 { return Err("a line needs four coordinates".into()) }
                    let points = Rc::new(points);
                    // Cached buffers remain charged against each frame's draw
                    // limit. Bound host-side cache storage as well as Lua memory.
                    while self.line_cache.len() >= 16 || self.line_cache.iter().map(|(k,p)| k.len()+p.len()*16).sum::<usize>() + b.len()+points.len()*16 > 262144 { self.line_cache.pop_front(); }
                    self.line_cache.push_back((b.into(),points.clone())); points
                };
                if points.len() > MOST_DRAWN - self.draw.len() { return Err("more than 2000 draw calls in a frame".into()) }
                let mut lines = Vec::with_capacity(points.len());
                for point in points.iter() {
                    let mut p = *point;
                    for i in 0..4 { p[i] = (p[i] as f64 * transform[i%2] + transform[2+i%2]) as f32; }
                    if p.iter().any(|n| !n.is_finite() || n.abs()>32768.0) { return Err("transformed line coordinates are outside 32768".into()) }
                    lines.push(Draw::Line(p,width,colour));
                }
                self.draw.extend(lines);
            }
            F::Ring => {
                self.drawing()?;
                let (cx,cy,radius,dash,gap) = (a.num(0)?,a.num(1)?,a.num(2)?,a.num(3)?,a.num(4)?);
                if radius<0.0 || radius+cx.abs()>32768.0 || radius+cy.abs()>32768.0 || dash<=0.0 || gap<0.0 || !(dash+gap).is_finite() { return Err("invalid dashed ring geometry".into()) }
                let (width,colour) = (a.px(5)?.clamp(0.0,200.0), a.color(6,7)?);
                if radius>0.0 {
                    let perimeter=radius*std::f64::consts::TAU; let period=dash+gap;
                    let count=(perimeter/period).floor() as usize;
                    if count>=MOST_DRAWN-self.draw.len() { return Err("more than 2000 draw calls in a frame".into()) }
                    let key=[cx,cy,radius,dash,gap];
                    let points=if let Some((_,p))=self.ring_cache.as_ref().filter(|(k,_)| *k==key) { p.clone() } else {
                        let p=Rc::new((0..=count).map(|i| {
                            let a=i as f64*period/radius; let b=(i as f64*period+dash).min(perimeter)/radius;
                            [(cx+a.cos()*radius) as f32,(cy+a.sin()*radius) as f32,(cx+b.cos()*radius) as f32,(cy+b.sin()*radius) as f32]
                        }).collect::<Vec<_>>());
                        self.ring_cache=Some((key,p.clone())); p
                    };
                    self.draw.extend(points.iter().map(|p| Draw::Line(*p,width,colour)));
                }
            }
            F::Image => { self.drawing()?; let p = a.line(0, 100)?; if !p.ends_with(".png") || !self.files.contains_key(&p) { return Err(a.need(0, "a .png of this plugin")) } self.draw.push(Draw::Image(p, [a.px(1)?, a.px(2)?, a.px(3)?, a.px(4)?], if a.kind(6) == 0 { [1.0, 1.0, 1.0, a.opt(5, 1.0)?.clamp(0.0, 1.0) as f32] } else { a.color(6, 5)? })) }
            F::Disc => { self.drawing()?; self.draw.push(Draw::Disc([a.px(0)?, a.px(1)?, a.px(2)?.clamp(0.0, 200.0)], a.color(3, 4)?)); }
            F::DrawTime => { o.num(snap.clock); }
            F::Scale => { o.num(snap.scale.max(0.01) as f64); }
            F::Current => { o.op(b'{').field("id", |o| o.str(&snap.menu)).field("item", |o| o.str(&snap.selection)).field("label", |o| o.str(&snap.selection_text)).field("loading", |o| o.bool(snap.loading)).field("motion", |o| o.bool(snap.motion)).field("plain", |o| o.bool(crate::menu::plain_page(&snap.menu))).field("selected", |o| o.num(snap.selected as f64 + 1.0)).field("corner", |o| o.bool(snap.corner)); }
            F::ResourceGauges => {
                self.drawing()?;
                if !self.info.may("game") { return Err("resource gauges need the game permission".into()) }
                if let Some(m) = &snap.watched {
                    for (i, (name, value, max)) in [("RUBBER", m.rubber * m.rubber_max, m.rubber_max), ("BRAKE", m.brakes, 1.0)].into_iter().enumerate() {
                        if snap.shows.contains(&name) && max > 0.0 { self.draw.push(Draw::Gauge(value, max, snap.gauges[i], i == 1, a.kind(i) == 1 && a.0[i].n != 0.0)); }
                    }
                }
            }
            F::Canvas => self.row(Row::Canvas)?,
            F::Go => { self.pressed("menu.go")?; let page = a.key(0)?; self.ask(Ask::Page(page))?; }
            F::Back => { self.pressed("menu.back")?; self.ask(Ask::Back)?; }
            F::Region => {
                self.drawing()?;
                if !snap.menu.starts_with(&format!("plugin:{}:", self.info.id)) { return Err("regions belong to this plugin's own page".into()) }
                let row = a.num(0)?;
                let count = self.rows.iter().filter(|r| !matches!(r, Row::Canvas | Row::Heading(_) | Row::Gap)).count();
                if row.fract() != 0.0 || row < 1.0 || row > count as f64 || self.regions.len() >= MOST_ROWS { return Err("region needs an existing row".into()) }
                let rect = [a.px(1)?, a.px(2)?, a.px(3)?, a.px(4)?];
                if rect[2] <= 0.0 || rect[3] <= 0.0 { return Err("region needs a positive size".into()) }
                self.regions.push((row as usize - 1, rect));
            }
            F::Time => { if let Some(t) = snap.time { o.num(t); } }
            F::Teams => { o.op(b'{'); for t in &snap.teams { o.op(b'{').field("name", |o| o.str(&t.name)).field("score", |o| o.num(t.score as f64)).field("colour", |o| o.str(&crate::text::hex(t.color).replace("0x", "#"))).op(b'+'); } }
            F::Me | F::Watched => if let Some(m) = if f == F::Me { &snap.me } else { &snap.watched } {
                o.op(b'{').field("id", |o| o.num(m.id as f64)).field("team", |o| o.str(&m.team)).field("name", |o| o.str(&m.name)).field("alive", |o| o.bool(m.alive)).field("score", |o| o.num(m.score as f64)).field("ping", |o| o.num(m.ping));
                if m.alive { for (k, v) in [("speed", m.speed), ("rubber", m.rubber), ("rubber_max", m.rubber_max), ("brakes", m.brakes)] { o.field(k, |o| o.num(v)); } }
            },
            F::Players => { o.op(b'{'); for p in &snap.players { o.op(b'{').field("id", |o| o.num(p.id as f64)).field("life", |o| o.num(p.life as f64)).field("name", |o| o.str(&p.name)).field("team", |o| o.str(&p.team)).field("score", |o| o.num(p.score as f64)).field("alive", |o| o.bool(p.alive)).field("own", |o| o.bool(p.own)).field("ping", |o| o.num(p.ping)).field("colour", |o| o.str(&crate::text::hex(p.color).replace("0x", "#"))).op(b'+'); } }
            F::Scoreboard => {
                // This is the native score table's current state, including away
                // players. Names are labels; numeric IDs determine membership.
                o.op(b'{').field("players", |o| {
                    o.op(b'{');
                    for p in &snap.scoreboard.0 {
                        o.op(b'{').field("id", |o| o.num(p.id as f64))
                            .field("team_id", |o| o.num(p.team as f64))
                            .field("name", |o| o.str(&crate::text::plain(&p.name)))
                            .field("colour", |o| o.str(&crate::text::hex(p.color).replace("0x", "#")))
                            .field("score", |o| o.num(p.score as f64))
                            .field("ping", |o| o.num((p.ping * 1000.0).round()))
                            .field("alive", |o| o.bool(p.alive))
                            .field("active", |o| o.bool(p.active))
                            .field("own", |o| o.bool(p.me)).op(b'+');
                    }
                    o
                }).field("teams", |o| {
                    o.op(b'{');
                    for t in &snap.scoreboard.1 {
                        o.op(b'{').field("id", |o| o.num(t.id as f64))
                            .field("name", |o| o.str(&crate::text::plain(&t.name)))
                            .field("score", |o| o.num(t.score as f64))
                            .field("colour", |o| o.str(&crate::text::hex(t.color).replace("0x", "#"))).op(b'+');
                    }
                    o
                });
            }
            F::Replace => { let s = a.line(0, 20)?; if !["hud", "scores", "explosions"].contains(&s.as_str()) { return Err("only hud, scores and explosions can be replaced".into()) } if a.kind(1) == 1 && a.0[1].n == 0.0 { self.replaces.remove(&s); } else { self.replaces.insert(s); } }
            F::Fastest => if snap.fastest.0 > 0.0 { o.op(b'{').field("name", |o| o.str(&snap.fastest.1)).field("speed", |o| o.num(snap.fastest.0)); }
            F::Shows => { let s = a.line(0, 20)?.to_uppercase(); o.bool(snap.shows.contains(&&*s)); }
            F::Ink => { o.bool(INK.load(std::sync::atomic::Ordering::Relaxed)); }
            F::Scores => { o.bool(snap.scores); }
            F::Clock => { let (h, m) = crate::win::clock(); o.op(b'{').field("hour", |o| o.num(h as f64)).field("minute", |o| o.num(m as f64)); }
            F::Fps => { o.num(snap.fps as f64); }
            F::Get => { let k = a.key(0)?; if let Some(v) = self.settings.get(&k) { o.json(v); } else if a.kind(1) != 0 { o.json(&a.value(1)?); } }
            F::Set => { let k = a.key(0)?; if a.kind(1) == 0 { self.changed |= self.settings.remove(&k).is_some() } else { self.keep(&k, a.value(1)?)? } }
            F::Preset => {
                let group = a.key(0)?;
                if a.0.len() < 2 {
                    o.str(snap.presets.get(&format!("{} {group}", self.info.id)).map_or("", |s| s.as_str()));
                } else {
                    if self.at != At::Press && self.at != At::Settings { return Err("a preset changes only after the player presses a control".into()) }
                    let name = a.key(1)?;
                    let full = format!("{group}.{name}");
                    if !self.files.keys().any(|k| k.starts_with(&format!("presets/{full}/"))) { return Err("no such preset in this plugin".into()) }
                    self.ask(Ask::Preset(group, full))?;
                }
            }
            F::Gap => self.row(Row::Gap)?,
            F::Heading => self.row(Row::Heading(a.line(0, 80)?))?,
            F::MText => self.row(Row::Text(a.line(0, 200)?))?,
            F::MButton => self.row(Row::Button(a.line(0, 80)?, a.call(1)?))?,
            F::MPage => self.row(Row::Page(a.line(0, 80)?, a.key(1)?))?,
            F::MToggle => { let (l, k) = self.keyed(a, |v| matches!(v, Json::Bool(_)))?; self.row(Row::Toggle(l, k))? }
            F::MNumber => {
                let (lo, hi, step) = (a.num(3)?, a.num(4)?, a.opt(5, 1.0)?);
                if lo >= hi || step <= 0.0 { return Err("min has to be below max, and step above 0".into()) }
                let (l, k) = self.keyed(a, |v| matches!(v, Json::Num(_)))?; self.row(Row::Num(l, k, lo, hi, step))?
            }
            F::MChoice => {
                let v: Vec<String> = a.bytes(3).filter(|_| a.kind(3) == 5).and_then(Json::parse).map_or(vec![], |j| j.list().iter().take(60).map(|s| s.str().chars().take(80).collect()).collect());
                if v.is_empty() { return Err(a.need(3, "a list of texts")) }
                let (l, k) = self.keyed(a, |v| matches!(v, Json::Str(_)))?; self.row(Row::Choice(l, k, v))?
            }
            F::MInput => { let most = a.opt(3, 60.0)?.clamp(1.0, 200.0) as usize; let (l, k) = self.keyed(a, |v| matches!(v, Json::Str(_)))?; self.row(Row::Input(l, k, most))? }
            F::MKey => { let k = a.key(0)?; if !self.info.actions.iter().any(|x| x.0 == k) { return Err(a.need(0, "one of the actions in plugin.json")) } self.row(Row::Key(k))? }
            F::Refresh => if !self.asks.iter().any(|a| matches!(a, Ask::Refresh)) { self.ask(Ask::Refresh)? },
            F::Play => { let p = a.line(0, 100)?; if !p.ends_with(".wav") || !self.files.contains_key(&p) { return Err(a.need(0, "a .wav of this plugin")) } let v = a.opt(1, 1.0)?.clamp(0.0, 1.0); self.ask(Ask::Play(p, v))? }
            F::WGet | F::WDelete => { let (host, path) = self.site(a)?; let (call, token) = (a.call(1)?, self.token(a, 2)?); self.ask(Ask::Web { post: None, host, path, token, call, kind: if f == F::WDelete { 3 } else { 0 }, gesture: self.at == At::Press })? }
            F::WPost => {
                let (host, path) = self.site(a)?;
                let body = a.bytes(1).filter(|b| a.kind(1) == 5 && b.len() <= 65536).map(latin).ok_or(a.need(1, "a table, 64 KB at most as JSON"))?;
                let (call, token) = (a.call(2)?, self.token(a, 3)?);
                self.ask(Ask::Web { post: Some(body), host, path, token, call, kind: 1, gesture: self.at == At::Press })?
            }
            F::WForm => {
                let (host, path) = self.site(a)?;
                let j = a.bytes(1).filter(|_| a.kind(1) == 5).and_then(Json::parse).ok_or(a.need(1, "a table of form fields"))?;
                let Json::Obj(fields) = j else { return Err(a.need(1, "a table of form fields")) };
                if fields.len() > 32 { return Err("too many form fields".into()) }
                let mut pairs = Vec::new();
                for (k, v) in fields {
                    let Json::Str(v) = v else { return Err("form values must be strings".into()) };
                    if k.len() > 100 || v.len() > 4000 { return Err("form field is too long".into()) }
                    pairs.push(format!("{}={}", super::credentials::encode(&k), super::credentials::encode(&v)));
                }
                let (call, token) = (a.call(2)?, self.token(a, 3)?);
                self.ask(Ask::Web { post: Some(pairs.join("&")), host, path, token, call, kind: 2, gesture: self.at == At::Press })?;
            }
            F::SecretGet => { let key = a.key(0)?; if let Some(value) = super::credentials::get(&self.info.id, &key) { o.str(&value); } }
            F::SecretPut => { let key = a.key(0)?; let value = self.token(a, 1)?; o.bool(super::credentials::put(&self.info.id, &key, &value)); }
            F::SecretRemove => { let key = a.key(0)?; o.bool(super::credentials::remove(&self.info.id, &key)); }
            F::WOpen => { if self.at != At::ReplyPress { self.pressed("web.open")?; } let (h, p) = self.site(a)?; if h.starts_with("localhost") { return Err("web.open needs a site".into()) } self.ask(Ask::Open(format!("https://{h}{p}")))? }
            F::Address => { if let Some(s) = &snap.address { o.str(s); } }
            F::Ticket => { if snap.address.is_some() && !snap.ticket.is_empty() { o.str(&snap.ticket); } }
            F::Join => {
                self.pressed("server.join")?;
                let s = a.line(0, 100)?;
                if !s.rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && h.bytes().all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c)) && p.parse::<u16>().is_ok_and(|p| p > 0)) { return Err(a.need(0, "an address such as \"play.example.com:4534\"")) }
                self.ask(Ask::Join(s))?
            }
            F::Cycles => {
                let Some(v) = &snap.cycles else { return Err("this works in a local game only".into()) };
                o.op(b'{');
                for c in v { o.op(b'{').field("name", |o| o.str(&c.name)).field("own", |o| o.bool(c.own)).field("alive", |o| o.bool(c.alive)); for (k, v) in [("x", c.x), ("y", c.y), ("dx", c.dx), ("dy", c.dy), ("speed", c.speed)] { o.field(k, |o| o.num(v)); } o.op(b'+'); }
            }
        }
        Ok(())
    }
    fn token(&self, a: &Args, i: usize) -> Result<String, String> { if a.kind(i) == 0 { return Ok(String::new()) } a.bytes(i).map(latin).filter(|t| t.len() <= 2000 && t.bytes().all(|c| c.is_ascii_graphic())).ok_or(a.need(i, "a token of plain letters")) }
}
#[no_mangle]
extern "C" fn rcl_api(id: c_int, args: *const Val, n: c_int, out: *mut *const u8, len: *mut usize) -> c_int {
    HOST.with(|h| {
        let mut h = h.borrow_mut();
        let a = if n > 0 { unsafe { std::slice::from_raw_parts(args, n as usize) } } else { &[] };
        let mut o = Out(std::mem::take(&mut h.answer)); o.0.clear();
        let f = API_LIST.iter().map(|x| x.2).find(|f| *f as c_int == id);
        let r = match f.map_or(Err("?".into()), |f| h.run(f, &Args(a), &mut o)) { Ok(()) => 0, Err(e) => { o.0.clear(); o.0.extend(e.chars().map(|c| if c as u32 > 255 { b'?' } else { c as u8 })); -1 } };
        h.answer = o.0;
        unsafe { *out = h.answer.as_ptr(); *len = h.answer.len(); }
        r
    })
}

/// The arena is a pale one: what is written on it has to be dark.
pub static INK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub enum Arg<'a> { Bool(bool), Num(f64), Str(&'a str), Bytes(&'a [u8]) }
#[derive(PartialEq, Debug)]
pub enum Got { Nothing, Bool(bool), Str(String) }
pub struct Script(*mut c_void);
/// The game runs scripts from one thread; tests that do take turns.
#[cfg(test)] pub fn one() -> std::sync::MutexGuard<'static, ()> { static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); ONE.lock().unwrap_or_else(|e| e.into_inner()) }
impl Drop for Script { fn drop(&mut self) { unsafe { rcl_lua_free(self.0) } } }
impl Script {
    /// The script with the tables its permissions give it; nothing of it has run yet.
    pub fn new(i: &Info) -> Option<Script> {
        let s = Script(unsafe { rcl_lua_new() });
        if s.0.is_null() { return None }
        let c = |s: &str| CString::new(s).unwrap_or_default();
        let def = |t: &str, n: &str, id: i32, v: Option<&str>| { let (t2, n, v) = (c(t), c(n), v.map(c)); unsafe { rcl_lua_define(s.0, if t.is_empty() { std::ptr::null() } else { t2.as_ptr() }, n.as_ptr(), id, v.as_ref().map_or(std::ptr::null(), |v| v.as_ptr())) != 0 } };
        let ok = API_LIST.iter().filter(|a| a.3.is_empty() || i.may(a.3)).all(|a| def(a.0, a.1, a.2 as i32, None)) && def("plugin", "id", 0, Some(&i.id)) && def("plugin", "version", 0, Some(&i.version));
        if ok { Some(s) } else { None }
    }
    pub fn load(&self, h: &mut Host, code: &[u8], secs: f64) -> bool { self.within(h, At::Anywhere, |s| unsafe { rcl_lua_load(s, code.as_ptr(), code.len(), c"=main.lua".as_ptr(), secs) != 0 }) }
    fn within<T>(&self, h: &mut Host, at: At, f: impl FnOnce(*mut c_void) -> T) -> T {
        // A page rebuild, input, settings change or async reply invalidates its
        // saved geometry and hit targets before any new state can be displayed.
        if at != At::Frame { h.frame_cache = None; }
        h.at = at;
        HOST.with(|c| std::mem::swap(&mut *c.borrow_mut(), h));
        let r = f(self.0);
        HOST.with(|c| std::mem::swap(&mut *c.borrow_mut(), h));
        h.at = At::Anywhere;
        r
    }
    pub fn has(&self, name: &CStr) -> bool { unsafe { rcl_lua_has(self.0, name.as_ptr()) != 0 } }
    /// None: the script was stopped, for good.
    pub fn call(&self, h: &mut Host, at: At, name: Option<&CStr>, r: i32, args: &[Arg], secs: f64) -> Option<Got> {
        let text: Vec<Vec<u8>> = args.iter().map(|a| match a { Arg::Str(s) => s.chars().map(|c| if c as u32 > 255 { b'?' } else { c as u8 }).collect(), Arg::Bytes(b) => b.to_vec(), _ => vec![] }).collect();
        let v: Vec<Val> = args.iter().zip(&text).map(|(a, t)| match a { Arg::Bool(b) => Val { kind: 1, n: *b as u8 as f64, s: std::ptr::null(), len: 0 }, Arg::Num(n) => Val { kind: 2, n: *n, s: std::ptr::null(), len: 0 }, _ => Val { kind: 3, n: 0.0, s: t.as_ptr(), len: t.len() } }).collect();
        let mut out = Val { kind: 0, n: 0.0, s: std::ptr::null(), len: 0 };
        if !self.within(h, at, |s| unsafe { rcl_lua_call(s, name.map_or(std::ptr::null(), |n| n.as_ptr()), r, v.as_ptr(), v.len() as c_int, secs, &mut out) != 0 }) { return None }
        Some(match out.kind { 1 => Got::Bool(out.n != 0.0), 3 => Got::Str(latin(unsafe { std::slice::from_raw_parts(out.s, out.len.min(500)) })), _ => Got::Nothing })
    }
    pub fn unref(&self, r: i32) { unsafe { rcl_lua_unref(self.0, r) } }
    pub fn reason(&self) -> String { latin(unsafe { CStr::from_ptr(rcl_lua_reason(self.0)) }.to_bytes()) }
    pub fn spent(&self) -> f64 { unsafe { rcl_lua_spent(self.0) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn competitive_startup_keeps_the_runtime_loading_budget() { let _one = one();
        let files = Rc::new(folder(std::path::Path::new("plugins/modern-ui")).unwrap());
        for attempt in 0..12 {
            let mut info = info(&files, "modern-ui").unwrap();
            // Never read the player's actual plugin account in a test.
            info.id = "competitive-startup-test".into();
            let s = Script::new(&info).unwrap();
            let mut h = Host { info, files: files.clone(), ..Default::default() };
            assert!(s.load(&mut h, &files["main.lua"], 0.05), "load {attempt}: {}", s.reason());
            assert!(s.call(&mut h, At::Anywhere, Some(c"on_load"), 0, &[], 0.05).is_some(), "on_load {attempt}: {}", s.reason());
        }
    }
    #[test]
    fn cached_frames_keep_hit_regions_and_invalidate_on_input_and_viewport_changes() { let _one = one();
        let (ok, why, s, mut h) = run(&all(), r##"
            assert(not pcall(function() draw.remember('page') end))
            function build() menu.canvas() menu.button('row',function() end) end
            function save()
                draw.text(10,20,'saved',20,'#FFFFFF') menu.region(1,10,20,100,30)
                draw.remember('page')
            end
            function recall() return draw.recall('page') end
            function overflow()
                for i=1,2000 do draw.rect(0,0,1,1,'#FFFFFF') end
                assert(not pcall(function() draw.recall('page') end))
            end
            function changed() end
        "##, 0.05);
        assert!(ok, "{why}");
        h.snap = Rc::new(Snap { width: 1920.0, scale: 1.0, menu: "plugin:sample:page".into(), ..Default::default() });
        assert!(s.call(&mut h, At::Page, Some(c"build"), 0, &[], 0.008).is_some());
        assert!(s.call(&mut h, At::Frame, Some(c"save"), 0, &[], 0.008).is_some(), "{}", s.reason());
        h.draw.clear(); h.regions.clear();
        assert_eq!(s.call(&mut h, At::Frame, Some(c"recall"), 0, &[], 0.008), Some(Got::Bool(true)));
        assert!(matches!(&h.draw[0], Draw::Text(_,_,_,text,_) if text == "saved"));
        assert_eq!(h.regions, vec![(0,[10.0,20.0,100.0,30.0])]);
        for snap in [Snap { selected: 1, ..(*h.snap).clone() }, Snap { width: 800.0, ..(*h.snap).clone() }, Snap { scale: 0.5, ..(*h.snap).clone() }, Snap { menu: "other".into(), ..(*h.snap).clone() }] {
            let old = std::mem::replace(&mut h.snap, Rc::new(snap)); h.draw.clear(); h.regions.clear();
            assert_eq!(s.call(&mut h, At::Frame, Some(c"recall"), 0, &[], 0.008), Some(Got::Bool(false)));
            assert!(h.draw.is_empty() && h.regions.is_empty()); h.snap = old;
        }
        assert!(s.call(&mut h, At::Frame, Some(c"overflow"), 0, &[], 0.008).is_some(), "{}", s.reason());
        assert_eq!(h.draw.len(), MOST_DRAWN);
        for at in [At::Page, At::Press, At::Settings, At::ReplyPress, At::Anywhere] {
            h.draw.clear(); h.regions.clear();
            assert!(s.call(&mut h, At::Frame, Some(c"save"), 0, &[], 0.008).is_some());
            assert!(s.call(&mut h, at, Some(c"changed"), 0, &[], 0.008).is_some());
            h.draw.clear(); h.regions.clear();
            assert_eq!(s.call(&mut h, At::Frame, Some(c"recall"), 0, &[], 0.008), Some(Got::Bool(false)));
        }
    }
    #[test]
    fn populated_competitive_boards_stay_within_the_runtime_frame_budget() { let _one = one();
        let files = Rc::new(folder(std::path::Path::new("tools/testdata/competitive-plugin")).unwrap());
        let info = info(&files, "modern-ui").unwrap(); let s = Script::new(&info).unwrap();
        let mut h = Host { info, files: files.clone(), ..Default::default() };
        let mut code = files["main.lua"].clone(); code.extend_from_slice(include_bytes!("../../tools/testdata/competitive-personal.lua"));
        assert!(s.load(&mut h, &code, 0.05), "{}", s.reason());
        for (width, height) in [(800.0,600.0),(1920.0,1080.0)] {
            h.snap = Rc::new(Snap { width: width*1080.0/height, scale: height/1080.0, menu: "plugin:modern-ui:board_tst".into(), ..Default::default() });
            h.rows.clear();
            assert!(s.call(&mut h, At::Page, Some(c"test_full_board"), 0, &[], 0.008).is_some(), "{}", s.reason());
            let mut previous = s.spent();
            for frame in 1..=600 {
                Rc::make_mut(&mut h.snap).clock = frame as f64 / 60.0;
                Rc::make_mut(&mut h.snap).selected = frame / 20 % 10;
                // A live callback may rebuild the page once a second.
                if frame % 60 == 0 { h.rows.clear(); assert!(s.call(&mut h, At::Page, Some(c"test_full_board"), 0, &[], 0.008).is_some()); }
                h.draw.clear(); h.regions.clear();
                assert!(s.call(&mut h, At::Frame, Some(c"on_frame_menu"), 0, &[], 0.008).is_some(), "frame {frame}: {}", s.reason());
                assert!(h.draw.len() > 200 && h.draw.len() < MOST_DRAWN);
                assert!(h.regions.len() >= 14);
                if frame % 120 == 0 {
                    let elapsed = s.spent() - previous; previous = s.spent();
                    assert!(elapsed <= 0.06, "{width}x{height}: 120 board frames used {:.2} ms", elapsed*1000.0);
                }
            }
        }
    }
    #[test]
    fn competitive_replay_matches_the_pinned_cpp_sampler() { let _one = one();
        let files = std::rc::Rc::new(folder(std::path::Path::new("plugins/modern-ui")).unwrap());
        let info = info(&files, "modern-ui").unwrap();
        let s = Script::new(&info).unwrap();
        let mut h = Host { info, files: files.clone(), ..Default::default() };
        let mut code = files["main.lua"].clone();
        code.extend_from_slice(b"\nfunction test_prepare() prepare_replay() end\nfunction test_replay() replay_clock=draw.time() replay_last=draw.time() sample_replay(replay_clock) draw_replay({id='main',motion=false}) return tostring(raw_segment_count) end");
        assert!(s.load(&mut h, &code, 0.05), "{}", s.reason());
        assert!(s.call(&mut h, At::Anywhere, Some(c"test_prepare"), 0, &[], 0.05).is_some(), "{}", s.reason());
        let expected = Json::parse(include_bytes!("../../tools/testdata/competitive-replay.json")).unwrap();
        for row in expected.get("samples").list() {
            let time = row.get("time").num();
            h.snap = std::rc::Rc::new(Snap { width: 1920.0, scale: 1.0, clock: time, menu: "main".into(), ..Default::default() });
            h.draw.clear();
            let result = s.call(&mut h, At::Frame, Some(c"test_replay"), 0, &[], 0.008);
            assert_eq!(result, Some(Got::Str((row.get("segments").num() as usize).to_string())), "{time}: {}", s.reason());
            let lines: Vec<_> = h.draw.iter().filter_map(|d| if let Draw::Line(p, _, _) = d { Some(p) } else { None }).collect();
            let ring = (row.get("radius").num() * 8.64 * std::f64::consts::TAU / 12.0).floor() as usize + 1;
            assert!(lines.len() - ring <= row.get("segments").num() as usize, "at {time}");
            let length: f64 = lines[ring..].iter().map(|p| ((p[0] - p[2]).abs() + (p[1] - p[3]).abs()) as f64 / 8.64).sum();
            assert!((length - row.get("length").num()).abs() < 0.03, "{time}: {length}");
            let heads: Vec<_> = h.draw.iter().filter_map(|d| if let Draw::Disc(p, _) = d { Some(p) } else { None }).collect();
            assert_eq!(heads.len(), row.get("heads").list().len());
            for (head, point) in heads.iter().zip(row.get("heads").list()) {
                let point = point.list();
                assert!((head[0] as f64 - (1344.0 + (point[0].num() - 60.0) * 8.64)).abs() < 0.001);
                assert!((head[1] as f64 - (626.4 - (point[1].num() - 60.0) * 8.64)).abs() < 0.001);
            }
            assert!(h.draw.len() < MOST_DRAWN);
        }
    }
    #[test]
    fn competitive_hud_uses_confirmed_deaths_and_watched_resources() { let _one = one();
        let files = Rc::new(folder(std::path::Path::new("tools/testdata/competitive-plugin")).unwrap());
        let info = info(&files, "modern-ui").unwrap(); let s = Script::new(&info).unwrap();
        let mut h = Host { info, files: files.clone(), ..Default::default() };
        let mut code = files["main.lua"].clone(); code.extend_from_slice(include_bytes!("../../tools/testdata/competitive-hud.lua"));
        assert!(s.load(&mut h, &code, 0.05), "{}", s.reason());
        assert!(s.call(&mut h, At::Anywhere, Some(c"test_ledger"), 0, &[], 0.008).is_some(), "{}", s.reason());
        let own = Me { id: 1, name: "Ellis".into(), score: 17, speed: 42.0, ..Default::default() };
        let watched = Me { id: 2, name: "Other".into(), alive: true, speed: 83.0, rubber: 0.25, rubber_max: 6.0, brakes: 0.75, ping: 35.0, ..Default::default() };
        h.snap = Rc::new(Snap { width: 1920.0, scale: 1.0, me: Some(own), watched: Some(watched), time: Some(4.0), shows: vec!["HUD", "SPEED", "PING", "RUBBER", "BRAKE", "SCORE"], ..Default::default() });
        h.settings.insert("rubber_value".into(), Json::Bool(true));
        assert!(s.call(&mut h, At::Frame, Some(c"on_frame_hud"), 0, &[], 0.008).is_some(), "{}", s.reason());
        let labels: Vec<_> = h.draw.iter().filter_map(|d| if let Draw::Text(_,_,_,s,_) = d { Some(s.as_str()) } else { None }).collect();
        for label in ["83 m/s", "35 ms", "4.5 / 6", "17"] { assert!(labels.contains(&label), "{label}: {labels:?}"); }
        assert!(!labels.contains(&"0.75 / 1"), "meter value toggles are independent");
        h.draw.clear(); h.settings.insert("meter_style".into(), Json::Str("legacy".into()));
        assert!(s.call(&mut h, At::Frame, Some(c"on_frame_hud"), 0, &[], 0.008).is_some());
        assert_eq!(h.draw.iter().filter(|d| matches!(d, Draw::Gauge(..))).count(), 2);
        assert!(h.draw.iter().any(|d| matches!(d, Draw::Text(_,_,_,s,_) if s == "83 m/s")), "legacy gauges keep the competitive HUD");
    }
    #[test]
    fn competitive_replay_stays_within_the_runtime_frame_budget() { let _one = one();
        let files = Rc::new(folder(std::path::Path::new("plugins/modern-ui")).unwrap());
        let info = info(&files, "modern-ui").unwrap(); let s = Script::new(&info).unwrap();
        let mut h = Host { info, files: files.clone(), ..Default::default() };
        let mut code = files["main.lua"].clone(); code.extend_from_slice(b"\nfunction test_prepare() prepare_replay() replay_clock=24 replay_last=0 sample_replay(24) end");
        assert!(s.load(&mut h, &code, 0.05), "{}", s.reason());
        assert!(s.call(&mut h, At::Anywhere, Some(c"test_prepare"), 0, &[], 0.05).is_some(), "{}", s.reason());
        let mut previous = s.spent();
        for frame in 1..=600 {
            h.snap = Rc::new(Snap { width: 1920.0, scale: 1.0, clock: frame as f64 / 60.0, menu: "main".into(), motion: true, ..Default::default() });
            h.draw.clear();
            assert!(s.call(&mut h, At::Frame, Some(c"on_frame_menu"), 0, &[], 0.008).is_some(), "frame {frame}: {}", s.reason());
            if frame % 120 == 0 {
                let elapsed = s.spent() - previous; previous = s.spent();
                assert!(elapsed <= 0.06, "120 frames used {:.2} ms; runtime permits 60 ms", elapsed*1000.0);
            }
        }
    }
    #[test]
    fn competitive_pages_load_and_presets_require_a_user_action() { let _one = one();
        let files = std::rc::Rc::new(folder(std::path::Path::new("plugins/modern-ui")).unwrap());
        let info = info(&files, "modern-ui").unwrap(); let s = Script::new(&info).unwrap();
        let mut h = Host { info, files: files.clone(), snap: std::rc::Rc::new(Snap { width: 1920.0, scale: 1.0, ..Default::default() }), ..Default::default() };
        let mut code = files["main.lua"].clone();
        code.extend_from_slice(b"\nfunction bad_preset() local ok=pcall(function() menu.preset('wall','glass') end) assert(not ok) end\nfunction good_preset() menu.preset('wall','glass') end");
        assert!(s.load(&mut h, &code, 0.05), "{}", s.reason());
        for page in ["help", "cameras", "walls", "meters"] {
            h.rows.clear(); assert!(s.call(&mut h, At::Page, Some(c"on_menu"), 0, &[Arg::Str(page)], 0.008).is_some(), "{page}: {}", s.reason());
            assert!(matches!(h.rows.first(), Some(Row::Heading(_))));
        }
        assert!(s.call(&mut h, At::Anywhere, Some(c"bad_preset"), 0, &[], 0.008).is_some());
        assert!(h.asks.is_empty());
        assert!(s.call(&mut h, At::Press, Some(c"good_preset"), 0, &[], 0.008).is_some());
        assert!(matches!(h.asks.last(), Some(Ask::Preset(g, n)) if g == "wall" && n == "wall.glass"));
        h.snap = std::rc::Rc::new(Snap { width: 1920.0, scale: 1.0, time: Some(10.0), ..Default::default() });
        h.draw.clear(); assert!(s.call(&mut h, At::Frame, Some(c"on_frame_menu"), 0, &[], 0.008).is_some());
        assert!(h.draw.is_empty(), "the replay must not paint over a paused live arena");
        Rc::make_mut(&mut h.snap).menu="plugin:modern-ui:cameras".into();
        h.draw.clear();
        assert!(s.call(&mut h, At::Frame, Some(c"on_frame_menu"), 0, &[], 0.008).is_some(), "{}", s.reason());
        assert!(h.draw.iter().any(|d| matches!(d, Draw::Image(..))), "gallery previews remain visible during a game");
    }
    #[test]
    fn competitive_personal_pages_validate_data_and_keep_controls_in_the_viewport() { let _one = one();
        let files = Rc::new(folder(std::path::Path::new("tools/testdata/competitive-plugin")).unwrap());
        let info = info(&files, "modern-ui").unwrap(); let s = Script::new(&info).unwrap();
        let mut h = Host { info, files: files.clone(), ..Default::default() };
        let mut code = files["main.lua"].clone(); code.extend_from_slice(include_bytes!("../../tools/testdata/competitive-personal.lua"));
        assert!(s.load(&mut h, &code, 0.05), "{}", s.reason());
        h.snap = Rc::new(Snap { width: 1920.0, scale: 1.0, menu: "plugin:modern-ui:profile".into(), ..Default::default() });
        assert!(s.call(&mut h, At::Anywhere, Some(c"test_protocol"), 0, &[], 0.008).is_some(), "{}", s.reason());
        assert!(s.call(&mut h, At::Press, Some(c"test_auth"), 0, &[], 0.008).is_some(), "{}", s.reason());
        for (w, height) in [(800.0,600.0),(1280.0,720.0),(1920.0,1080.0),(2560.0,1080.0)] {
            for page in ["anonymous", "profile", "public", "performance", "history", "honours", "board_tst"] {
                let shown = if page == "anonymous" { "profile" } else { page };
                h.snap = Rc::new(Snap { width: w*1080.0/height, scale: height/1080.0, menu: format!("plugin:modern-ui:{shown}"), ..Default::default() });
                h.rows.clear(); h.draw.clear(); h.regions.clear(); h.asks.clear();
                assert!(s.call(&mut h, At::Page, Some(c"test_fixture"), 0, &[Arg::Str(page)], 0.008).is_some(), "{page}: {}", s.reason());
                assert!(matches!(h.rows.first(), Some(Row::Canvas)));
                assert!(s.call(&mut h, At::Frame, Some(c"on_frame_menu"), 0, &[], 0.008).is_some(), "{page}: {}", s.reason());
                assert!(!h.regions.is_empty(), "{page}");
                for (i, (_, [x,y,ww,hh])) in h.regions.iter().enumerate() {
                    assert!(*x >= 0.0 && *y >= 0.0 && x+ww <= h.snap.width && y+hh <= 1080.0, "{page}: viewport");
                    assert!(ww*h.snap.scale >= 24.0 && hh*h.snap.scale >= 24.0, "{page}: target size");
                    for (_, [a,b,c,d]) in &h.regions[..i] { assert!((x+ww).min(a+c) <= x.max(*a) || (y+hh).min(b+d) <= y.max(*b), "{page}: overlapping controls"); }
                }
            }
        }
    }
    fn all() -> Info { Info { id: "sample".into(), version: "1.0.0".into(), may: MAY.iter().map(|m| m.0.to_string()).collect(), hosts: vec!["example.com".into()], actions: vec![("go".into(), "Go".into())], ..Default::default() } }
    fn run(i: &Info, code: &str, secs: f64) -> (bool, String, Script, Host) { let s = Script::new(i).unwrap(); let mut h = Host { info: i.clone(), ..Default::default() }; let ok = s.load(&mut h, code.as_bytes(), secs); (ok, s.reason(), s, h) }
    #[test] fn presentation_extensions_reject_bad_batches_and_background_actions() { let _one = one();
        let (ok, why, s, mut h) = run(&all(), r##"
            local function refused(f) assert(not pcall(f)) end
            refused(function() menu.go('profile') end)
            refused(function() menu.back() end)
            refused(function() menu.preset('wall','glass') end)
            refused(function() web.form('https://example.com', {bad=12}, function() end) end)
            refused(function() web.form('https://evil.com', {a='b'}, function() end) end)
            function on_frame_menu()
              for _,b in ipairs{'x','0 0 NaN 1','0 0 32769 1','0 1 2',('0 0 1 1 '):rep(2001),(' '):rep(192001)} do
                refused(function() draw.lines(b,1,'#FFFFFF') end)
              end
              draw.lines('0 0 1 1 2 3 4 5',1,'#FFFFFF',.5)
              refused(function() draw.lines('0 0 1 1',1,'#FFFFFF',1,1e308) end)
              refused(function() draw.ring(0,0,-1,3,9,1,'#FFFFFF') end)
              refused(function() draw.ring(0,0,100,1e-9,0,1,'#FFFFFF') end)
              refused(function() draw.ring(0,0,1,1e308,1e308,1,'#FFFFFF') end)
              refused(function() menu.region(1,0,0,10,10) end)
            end
            function press()
              web.form('https://example.com/connect',{name='Ellis & +'},function() end)
              web.delete('https://example.com/account',function() end)
            end
            function reply() web.open('https://example.com/approve') end
        "##, 0.05);
        assert!(ok, "{why}");
        assert!(s.call(&mut h, At::Frame, Some(c"on_frame_menu"), 0, &[], 0.008).is_some(), "{}", s.reason());
        assert_eq!(h.draw.len(), 2, "rejected batches add no geometry");
        assert!(s.call(&mut h, At::Press, Some(c"press"), 0, &[], 0.008).is_some());
        assert!(matches!(&h.asks[0], Ask::Web { post: Some(b), kind: 2, gesture: true, .. } if b == "name=Ellis%20%26%20%2B"));
        assert!(matches!(&h.asks[1], Ask::Web { kind: 3, gesture: true, .. }));
        assert!(s.call(&mut h, At::ReplyPress, Some(c"reply"), 0, &[], 0.008).is_some());
        assert!(matches!(h.asks.last(), Some(Ask::Open(_))));
    }
    /// The cases of the C++ client's sandbox test, in a text file: name, how it has to end, a word of the reason, the script.
    #[test] fn every_attack_is_stopped() { let _one = one();
        let (mut n, mut wrong) = (0, 0);
        for l in include_str!("test/sandbox.txt").lines().filter(|l| !l.is_empty()) {
            let w: Vec<&str> = l.splitn(4, '\t').collect();
            let (memory, code) = (w[1] == "memory" || w[0].contains("garbage"), w[3].replace("\\x1b", "\x1b"));
            let t = rcl_now();
            let (ok, why, s, mut h) = run(&Info::default(), &code, if memory { 5.0 } else { 0.008 });
            let ms = (rcl_now() - t) * 1000.0;
            let got = if ok { "none" } else { match unsafe { rcl_lua_why(s.0) } { 2 => "memory", 3 => "time", _ => "error" } };
            let good = got == w[1] && (w[2] == "-" || why.contains(w[2])) && ms < if memory { 9000.0 } else { 250.0 } && (ok || s.call(&mut h, At::Anywhere, Some(c"f"), 0, &[], 1.0).is_none());
            n += 1; if !good { wrong += 1; println!("{}: {got} {ms:.0} ms {why}", w[0]) }
        }
        println!("{n} scripts"); assert!(n == 33 && wrong == 0);
    }
    #[test] fn permissions_decide_what_exists() { let _one = one();
        let (ok, why, ..) = run(&Info::default(), "for _, k in ipairs{'draw','game','settings','menu','sound','web','server','practice','credentials'} do assert(_G[k] == nil, k) end assert(json and log and plugin.has)", 1.0);
        assert!(ok, "{why}");
        for m in MAY { let (ok, why, ..) = run(&Info { may: vec![m.0.into()], ..Default::default() }, "local n = 0 for _, k in ipairs{'draw','game','settings','menu','sound','web','server','practice','credentials'} do if _G[k] then n = n + 1 end end N = n", 1.0); assert!(ok, "{why}") }
        let (ok, _, ..) = run(&Info { may: vec!["server".into()], ..Default::default() }, "assert(server.join == nil and server.address)", 1.0); assert!(ok);
    }
    #[test] fn values_go_over_and_come_back() { let _one = one();
        let (ok, why, _, h) = run(&all(), r#"
            local t = json.decode(json.encode{ a = 1, b = { true, "x\xE9\"", 2.5 }, c = {} })
            assert(t.a == 1 and t.b[1] == true and t.b[2] == "x\xE9\"" and t.b[3] == 2.5 and #t.c == 0)
            assert(json.decode("{") == nil and math.type(t.a) == "integer")
            settings.set("k", 5) assert(settings.get("k") == 5 and settings.get("n", "d") == "d")
            web.get("https://example.com/a?b=1", function() end) web.post("https://example.com", { q = 1 }, function() end, "tok")
            assert(plugin.id == "sample" and game.me() == nil and #game.players() == 0)
            local e = { game.time, draw.rect, function() menu.text("x") end, function() web.open("https://example.com") end, function() server.join("a:1") end, practice.cycles,
                function() web.get("https://evil.com/", print) end, function() web.get("https://example.com@evil.com/", function() end) end, function() web.get("http://example.com/", function() end) end,
                function() web.get("https://example.com/a b", function() end) end, function() web.get("https://example.com/\r\nX: y", function() end) end, function() web.get("https://example.com", function() end, "a\r\nb") end,
                function() settings.set("K", 1) end, function() settings.set("k", ("a"):rep(201)) end, function() settings.set("k", {}) end, function() local t = {} t[1] = t json.encode(t) end, function() json.encode({ print = log }) end, function() json.encode(("a"):rep(9)) end }
            for i = 2, #e do local ok, why = pcall(e[i]) assert(not ok, i) assert(type(why) == "string") end
        "#, 5.0);
        assert!(ok, "{why}");
        assert!(h.changed && h.settings.len() == 1 && h.asks.len() == 2);
        match &h.asks[1] { Ask::Web { post: Some(b), host, path, token, .. } => assert_eq!((&**b, &**host, &**path, &**token), ("{\"q\":1}", "example.com", "/", "tok")), _ => panic!() }
    }
    #[test] fn calls_have_their_place() { let _one = one();
        let (ok, why, s, mut h) = run(&all(), r##"
            function on_frame_hud() draw.text(1, 2, "hi", 20, "#FF0000") draw.rect(0, 0, 1, 1, "#000000", .5) end
            function on_menu(p) menu.text(p) menu.button("b", function() server.join("a.example.com:4534") end) menu.toggle("t", "t", true) menu.choice("c", "c", "x", { "x", "y" }) menu.key("go") end
            function on_chat_show(n, l) if n == "a" then return false end return l .. "!" end
            function many() for i = 1, 2001 do draw.rect(0, 0, 1, 1, "#000000") end end
        "##, 1.0);
        assert!(ok, "{why}");
        assert_eq!(s.call(&mut h, At::Frame, Some(c"on_frame_hud"), 0, &[], 0.1), Some(Got::Nothing)); assert_eq!(h.draw.len(), 2);
        assert!(s.call(&mut h, At::Page, Some(c"on_menu"), 0, &[Arg::Str("page")], 0.1).is_some()); assert_eq!(h.rows.len(), 5);
        let Row::Button(_, f) = h.rows[1] else { panic!() };
        assert!(s.call(&mut h, At::Press, None, f, &[], 0.1).is_some()); assert!(matches!(&h.asks[0], Ask::Join(a) if a == "a.example.com:4534"));
        assert_eq!(s.call(&mut h, At::Anywhere, Some(c"on_chat_show"), 0, &[Arg::Str("a"), Arg::Str("x")], 0.1), Some(Got::Bool(false)));
        assert_eq!(s.call(&mut h, At::Anywhere, Some(c"on_chat_show"), 0, &[Arg::Str("b"), Arg::Str("x\u{e9}")], 0.1), Some(Got::Str("x\u{e9}!".into())));
        assert!(s.has(c"on_menu") && !s.has(c"on_tick"));
        h.draw.clear(); assert_eq!(s.call(&mut h, At::Frame, Some(c"many"), 0, &[], 0.1), None); assert!(s.reason().contains("2000 draw calls"), "{}", s.reason());
    }
}
