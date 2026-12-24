//! Plugins: what is installed, what of it runs, and when it is switched off. The rules are in PLUGINS.md.
//! With none installed nothing in here runs but a look for the folder at the start.
pub mod credentials; pub mod app; pub mod http; pub mod json; pub mod look; pub mod pack; pub mod script;
use crate::cfg::Cfg;
use http::*;
use json::Json;
use pack::*;
use script::*;
use std::{ffi::CStr, path::PathBuf, rc::Rc, sync::mpsc::{channel, Receiver, Sender}};

/// "group.name" in two; most presets have no group.
pub fn group(p: &str) -> (&str, &str) { p.split_once('.').unwrap_or(("", p)) }
#[derive(Default)]
pub struct Plugin {
    pub host: Host, pub files: Rc<Files>, pub sha: String, pub presets: Vec<String>,
    /// a maker's folder, not a package; what is wrong with it; the player wants it; it runs
    pub folder: bool, pub why: String, pub on: bool, pub running: bool, pub failed_hook: String,
    /// stopped until the player switches it on again, or the next start
    failed: bool, script: Option<Script>, frames: u32, spent: f64, waiting: u32, sent: Vec<f64>, turn: i32,
}
impl Plugin {
    /// The presets chosen, one of each group. `camera.wide` is `wide` of the group `camera`.
    pub fn preset<'a>(&self, cfg: &'a Cfg) -> &'a str { cfg.s(&format!("RCL_PLUGIN_PRESET_{}", self.host.info.id.to_uppercase())) }
    pub fn chosen<'a>(&self, cfg: &'a Cfg) -> Vec<&'a str> { self.preset(cfg).split('|').filter(|s| !s.is_empty()).collect() }
    pub fn groups(&self) -> Vec<&str> { let mut v: Vec<&str> = vec![]; for p in &self.presets { let g = group(p).0; if !v.contains(&g) { v.push(g) } } v }
    fn read(id: &str, files: Result<Files, String>, sha: String, folder: bool) -> Plugin {
        let mut p = Plugin { sha, folder, ..Default::default() };
        p.host.info.id = id.into(); p.host.info.name = id.into();
        match files.and_then(|f| { let i = info(&f, id)?; let n = look::check(&f, i.may("config"))?; Ok((f, i, n)) }) { Ok((f, i, n)) => { p.files = Rc::new(f); p.host.files = p.files.clone(); p.host.info = i; p.presets = n } Err(e) => p.why = e }
        p
    }
}
/// Reads a package or a folder as the game would, for makers and reviewers.
pub fn check(path: &str) -> Result<(), String> {
    let p = std::path::Path::new(path);
    let id = p.file_name().map_or(String::new(), |n| n.to_string_lossy().trim_end_matches(".rclp").to_string());
    let f = if p.is_dir() { folder(p) } else { std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| unzip(&b)) };
    let r = Plugin::read(&id, f, String::new(), false);
    if r.why.is_empty() { Ok(()) } else { Err(r.why) }
}
enum News { List(Result<(List, Vec<u8>), String>), Package(Entry, Result<Vec<u8>, String>), Web(String, i32, i32, bool, Option<(u32, Vec<u8>)>) }
/// Where the game stands, for what may run now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place { pub game: bool, pub online: bool, pub level: i32, pub between: bool }
pub struct Plugins {
    pub all: Vec<Plugin>, pub list: List, pub live: bool, pub busy: bool, pub changed: bool, pub relook: bool, pub note: String,
    dir: PathBuf, order: Vec<String>, tx: Sender<News>, rx: Receiver<News>, asked: f64, starting: Option<u32>, turn: i32, pub asks: Vec<(String, Ask)>, pub snap: Rc<Snap>, off_once: bool,
}
const CALL: f64 = 0.008;

fn name(e: std::fs::DirEntry) -> String { e.file_name().to_string_lossy().into_owned() }
impl Plugins {
    pub fn new(cfg: &Cfg) -> Plugins { Self::at(std::env::current_exe().unwrap_or_default().with_file_name("plugins"), cfg) }
    fn at(dir: PathBuf, cfg: &Cfg) -> Plugins {
        let (tx, rx) = channel();
        let mut p = Plugins { all: vec![], list: List::default(), live: false, busy: false, changed: false, relook: false, note: String::new(), dir, order: vec![], tx, rx, asked: -1e9, starting: None, turn: 0, asks: vec![], snap: Rc::default(), off_once: false };
        p.scan(cfg);
        if p.all.iter().any(|p| p.on) {
            // the last start did not get as far as sixty pictures: this time without plugins
            if p.dir.join("starting").exists() { p.off_once = true; p.note = "The last start with plugins did not finish, so they are off this time.".into(); let _ = std::fs::remove_file(p.dir.join("starting")); }
            else { let _ = std::fs::write(p.dir.join("starting"), ""); p.starting = Some(60) }
        }
        p
    }
    /// Reads the folder. What runs already is stopped first.
    pub fn scan(&mut self, cfg: &Cfg) {
        for i in 0..self.all.len() { self.stop(i, "") }
        self.all.clear();
        self.order = cfg.s("RCL_PLUGINS_ON").split(' ').filter(|s| id_ok(s)).map(String::from).collect();
        if let Ok(b) = std::fs::read(self.dir.join("list.txt")) { if let Some(l) = List::read(&b) { self.list = l } }
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let (path, n) = (e.path(), name(e));
            if path.is_dir() { if path.join("plugin.json").exists() && id_ok(&n) { let f = folder(&path); self.put(Plugin::read(&n, f, String::new(), true)) } }
            else if let Some(id) = n.strip_suffix(".rclp").filter(|i| id_ok(i)) { self.package(id) }
        }
    }
    fn package(&mut self, id: &str) {
        let b = std::fs::read(self.dir.join(format!("{id}.rclp"))).unwrap_or_default();
        self.put(Plugin::read(id, unzip(&b), sha256(&b).map_or(String::new(), |h| hex(&h)), false))
    }
    /// A maker's folder comes before the package of the same name.
    fn put(&mut self, mut p: Plugin) {
        let id = p.host.info.id.clone();
        if let Some(i) = self.find(&id) { if self.all[i].folder && !p.folder { return } self.stop(i, ""); self.all.remove(i); }
        p.on = self.order.contains(&id);
        self.all.push(p);
        self.all.sort_by_key(|p| p.host.info.name.to_lowercase());
        self.changed = true;
    }
    /// Does a running script draw this part of the screen instead of the game?
    pub fn replaces(&self, what: &str) -> bool { self.live && self.all.iter().any(|p| p.running && p.host.replaces.contains(what)) }
    pub fn find(&self, id: &str) -> Option<usize> { self.all.iter().position(|p| p.host.info.id == id) }
    #[cfg(test)] fn runs(&self, id: &str) -> bool { self.find(id).is_some_and(|i| self.all[i].running) }
    pub fn reviewed(&self, p: &Plugin) -> bool { !p.sha.is_empty() && self.list.all.iter().any(|e| e.reviewed && e.sha == p.sha) }
    pub fn undo_file(&self, id: &str) -> PathBuf { self.dir.join(format!("{id}.undo")) }
    /// The running ones in the order they were switched on.
    pub fn running(&self) -> Vec<&Plugin> { self.order.iter().filter_map(|o| self.find(o)).map(|i| &self.all[i]).filter(|p| p.running).collect() }

    /// Switches a plugin, and with it what it needs, on or off for good.
    pub fn switch(&mut self, id: &str, on: bool, cfg: &mut Cfg) {
        let Some(i) = self.find(id) else { return };
        self.order.retain(|o| o != id || on);
        if on {
            self.off_once = false;
            if !self.order.iter().any(|o| o == id) { self.order.push(id.into()) }
            let p = &mut self.all[i]; p.failed = false; if !p.files.is_empty() { p.why.clear() }
            let was = std::mem::replace(&mut p.on, true);
            for (n, v) in p.host.info.needs.clone() {
                match self.find(&n) { Some(k) if !self.older(k, &v) => if !self.all[k].on && !was { self.switch(&n, true, cfg) }, _ => self.install(&n) }
            }
            if !was { let name = self.all[i].preset(cfg).to_string(); look::choose(&self.all[i], &name, &self.undo_file(id), cfg) }
        } else { self.all[i].on = false; self.stop(i, ""); look::undo(&self.undo_file(id), cfg) }
        cfg.set("RCL_PLUGINS_ON", &self.order.join(" "));
        cfg.save();
        self.changed = true;
    }
    /// Another preset, or none, of one group.
    pub fn choose(&mut self, id: &str, of: &str, preset: &str, cfg: &mut Cfg) {
        let Some(i) = self.find(id) else { return };
        let old = self.all[i].chosen(cfg).join("|");
        let mut all: Vec<String> = self.all[i].chosen(cfg).into_iter().filter(|p| group(p).0 != of).map(String::from).collect();
        if !preset.is_empty() { all.push(preset.into()) }
        let preset = &*all.join("|");
        cfg.set(&format!("RCL_PLUGIN_PRESET_{}", id.to_uppercase()), preset);
        if self.all[i].on { look::choose_group(&self.all[i], &old, preset, of, &self.undo_file(id), cfg) }
        cfg.save();
        self.relook = true;
    }
    fn older(&self, i: usize, v: &str) -> bool { version(&self.all[i].host.info.version) < version(v) }
    fn may_run(&self, i: usize, at: Place) -> bool {
        let p = &self.all[i];
        p.on && !p.failed && !self.off_once && !p.files.is_empty() && !(p.host.info.may("practice") && at.online)
            && (!at.online || at.level >= 2 || at.level == 1 && self.reviewed(p))
    }
    /// Starts and stops what has to be. Off at once; on only where no round is being ridden.
    pub fn settle(&mut self, at: Place) {
        let mut ok: Vec<bool> = (0..self.all.len()).map(|i| self.may_run(i, at)).collect();
        // one that needs another only runs beside it
        for _ in 0..self.all.len() { for i in 0..ok.len() { if ok[i] { ok[i] = self.all[i].host.info.needs.iter().all(|(n, v)| self.find(n).is_some_and(|k| ok[k] && !self.older(k, v))) } } }
        for i in 0..ok.len() { if self.all[i].running && !ok[i] { self.stop(i, "") } }
        if at.game && !at.between { return }
        for id in self.order.clone() { if let Some(i) = self.find(&id) { if ok[i] && !self.all[i].running { self.start(i) } } }
    }
    fn start(&mut self, i: usize) {
        let dir = self.dir.clone();
        let p = &mut self.all[i];
        let id = p.host.info.id.clone();
        p.running = true; p.failed_hook.clear(); p.frames = 0; p.spent = 0.0; p.sent.clear(); p.waiting = 0; self.turn += 1; p.turn = self.turn;
        self.relook = true; self.changed = true; self.live = true;
        let Some(code) = p.files.get("main.lua").cloned() else { return };
        p.host.settings.clear(); p.host.changed = false;
        if let Some(Json::Obj(v)) = std::fs::read(dir.join(format!("{id}.settings"))).ok().and_then(|b| Json::parse(&b)) { for (k, v) in v.into_iter().take(64) { if key_ok(&k) && matches!(&v, Json::Bool(_) | Json::Num(_)) || matches!(&v, Json::Str(s) if s.chars().count() <= 200) { p.host.settings.insert(k, v); } } }
        p.host.snap = self.snap.clone();
        let Some(s) = Script::new(&p.host.info) else { return self.stop(i, "there was no memory for it") };
        let ok = s.load(&mut p.host, &code, 0.05);
        p.script = Some(s);
        if !ok { p.failed_hook = "load".into(); return self.fail(i) }
        self.call(i, At::Anywhere, c"on_load", &[]);
    }
    fn fail(&mut self, i: usize) { let why = self.all[i].script.as_ref().map_or(String::new(), |s| s.reason()); self.all[i].failed = true; self.stop(i, &why) }
    pub fn stop(&mut self, i: usize, why: &str) {
        if !self.all[i].running { return }
        self.save(i);
        let p = &mut self.all[i];
        p.running = false; p.script = None; p.host.replaces.clear(); p.host.draw.clear(); p.host.rows.clear(); p.host.asks.clear();
        if !why.is_empty() { p.why = why.into(); p.failed = true; let s = format!("switched off: {why}"); self.asks.push((p.host.info.id.clone(), Ask::Log(s))) }
        self.live = self.all.iter().any(|p| p.running);
        self.relook = true; self.changed = true;
    }
    fn save(&mut self, i: usize) {
        let p = &mut self.all[i];
        if !std::mem::take(&mut p.host.changed) { return }
        let q = |s: &str| { let mut o = String::from("\""); for c in s.chars() { if c < ' ' || c == '"' || c == '\\' || c > '~' { o += &format!("\\u{:04x}", c as u32) } else { o.push(c) } } o + "\"" };
        let v: Vec<String> = p.host.settings.iter().map(|(k, v)| format!("{}:{}", q(k), match v { Json::Bool(b) => b.to_string(), Json::Num(n) => n.to_string(), v => q(v.str()) })).collect();
        write(&self.dir.join(format!("{}.settings", p.host.info.id)), format!("{{{}}}", v.join(",\n")).as_bytes());
    }
    pub fn save_all(&mut self) { for i in 0..self.all.len() { self.save(i) } }
    fn call(&mut self, i: usize, at: At, f: &CStr, args: &[Arg]) -> Option<Got> { self.call_any(i, at, Some(f), 0, args) }
    fn call_any(&mut self, i: usize, at: At, f: Option<&CStr>, r: i32, args: &[Arg]) -> Option<Got> {
        let p = &mut self.all[i];
        let s = p.script.as_ref()?;
        if f.is_some_and(|f| !s.has(f)) { return Some(Got::Nothing) }
        p.host.snap = self.snap.clone();
        let secs = if f == Some(c"on_load") { 0.05 } else { CALL };
        let got = s.call(&mut p.host, at, f, r, args, secs);
        if got.is_none() { p.failed_hook = f.map_or_else(|| "callback".into(), |f| f.to_string_lossy().into_owned()); }
        let (id, asks) = (p.host.info.id.clone(), std::mem::take(&mut p.host.asks));
        for a in asks { match a { Ask::Web { post, host, path, token, call, kind, gesture } => self.web(i, post, host, path, token, call, kind, gesture), a => if self.asks.len() < 200 { self.asks.push((id.clone(), a)) } } }
        if got.is_none() { self.fail(i) }
        got
    }
    /// Calls a hook of every plugin that has it.
    pub fn every(&mut self, f: &CStr, args: &[Arg]) { for id in self.order.clone() { if let Some(i) = self.find(&id) { self.call(i, At::Anywhere, f, args); } } }
    pub fn setting(&mut self, i: usize, key: &str) { self.call(i, At::Settings, c"on_settings", &[Arg::Str(key)]); }
    /// A line of chat as the plugins want it; None hides it.
    pub fn chat(&mut self, name: &str, line: String) -> Option<String> {
        let mut l = line;
        for id in self.order.clone() { let Some(i) = self.find(&id).filter(|i| self.all[*i].host.info.may("chat")) else { continue }; match self.call(i, At::Anywhere, c"on_chat_show", &[Arg::Str(name), Arg::Str(&l)]) { Some(Got::Bool(false)) => return None, Some(Got::Str(s)) => l = s, _ => {} } }
        Some(l)
    }
    /// What each plugin draws now, first the ones below.
    pub fn draw(&mut self, f: &CStr) -> Vec<(String, Rc<Files>, Vec<Draw>)> {
        let mut o = vec![];
        for id in self.order.clone() { if let Some(i) = self.find(&id).filter(|i| self.all[*i].host.info.may("hud")) {
            self.all[i].host.draw.clear(); self.all[i].host.regions.clear();
            if self.call(i, At::Frame, f, &[]).is_some() { let p = &mut self.all[i]; let d = std::mem::take(&mut p.host.draw); if !d.is_empty() { o.push((id, p.files.clone(), d)) } }
        } }
        o
    }
    /// The rows of a plugin's page, while it runs.
    pub fn page(&mut self, id: &str, page: &str) -> Option<Vec<Row>> {
        let i = self.find(id).filter(|i| self.all[*i].running && self.all[*i].host.info.may("menu"))?;
        for r in std::mem::take(&mut self.all[i].host.rows) { if let (Row::Button(_, f), Some(s)) = (r, &self.all[i].script) { s.unref(f) } }
        self.call(i, At::Page, c"on_menu", &[Arg::Str(page)])?;
        // the functions behind the buttons stay with the host until the page is built again
        Some(self.all[i].host.rows.iter().map(|r| match r { Row::Canvas => Row::Canvas, Row::Gap => Row::Gap, Row::Heading(a) => Row::Heading(a.clone()), Row::Text(a) => Row::Text(a.clone()), Row::Button(a, f) => Row::Button(a.clone(), *f), Row::Page(a, b) => Row::Page(a.clone(), b.clone()), Row::Toggle(a, b) => Row::Toggle(a.clone(), b.clone()), Row::Num(a, b, c, d, e) => Row::Num(a.clone(), b.clone(), *c, *d, *e), Row::Choice(a, b, c) => Row::Choice(a.clone(), b.clone(), c.clone()), Row::Input(a, b, c) => Row::Input(a.clone(), b.clone(), *c), Row::Key(a) => Row::Key(a.clone()) }).collect())
    }
    pub fn press(&mut self, id: &str, f: i32) { if let Some(i) = self.find(id) { if self.all[i].host.rows.iter().any(|r| matches!(r, Row::Button(_, x) if *x == f)) { self.call_any(i, At::Press, None, f, &[]); self.changed = true } } }
    pub fn action(&mut self, id: &str, a: &str) { if let Some(i) = self.find(id) { if self.all[i].host.info.actions.iter().any(|x| x.0 == a) { self.call(i, At::Press, c"on_action", &[Arg::Str(a)]); } } }

    fn web(&mut self, i: usize, post: Option<String>, host: String, path: String, token: String, call: i32, kind: u8, gesture: bool) {
        let p = &mut self.all[i];
        let now = rcl_now_secs();
        p.sent.retain(|t| now - t < 60.0);
        let (tx, id, turn) = (self.tx.clone(), p.host.info.id.clone(), p.turn);
        // too many: answered like a site that is not there
        if p.waiting >= 4 || p.sent.len() >= 60 { p.waiting += 1; let _ = tx.send(News::Web(id, turn, call, gesture, None)); return }
        p.waiting += 1; p.sent.push(now);
        std::thread::spawn(move || { let r = request_kind(&host, &path, post.as_deref(), &token, 512 << 10, 15, kind); let _ = tx.send(News::Web(id, turn, call, gesture, r)); });
    }
    pub fn refresh(&mut self, again: bool) {
        let now = rcl_now_secs();
        if self.busy || !again && now - self.asked < 300.0 { return }
        self.asked = now; self.busy = true; self.changed = true;
        let (tx, serial) = (self.tx.clone(), self.list.serial);
        std::thread::spawn(move || { let _ = tx.send(News::List(List::get(serial))); });
    }
    pub fn install(&mut self, id: &str) {
        let Some(e) = self.list.all.iter().find(|e| e.id == id).cloned() else { self.note = format!("This needs {id}, which is not here and not on the list."); self.changed = true; return };
        if self.busy { self.note = "One download at a time.".into(); self.changed = true; return }
        self.busy = true; self.changed = true; self.note = format!("Getting {}", e.name);
        let tx = self.tx.clone();
        std::thread::spawn(move || { let r = e.get(); let _ = tx.send(News::Package(e, r)); });
    }
    pub fn remove(&mut self, id: &str, cfg: &mut Cfg) {
        self.switch(id, false, cfg);
        if self.find(id).is_some_and(|i| !self.all[i].folder) { for e in ["rclp", "settings"] { let _ = std::fs::remove_file(self.dir.join(format!("{id}.{e}"))); } self.all.retain(|p| p.host.info.id != id) }
        cfg.drop(&format!("RCL_PLUGIN_PRESET_{}", id.to_uppercase()));
        self.changed = true;
    }
    /// Answers of the threads.
    pub fn poll(&mut self) {
        while let Ok(n) = self.rx.try_recv() { match n {
            News::Web(id, turn, call, gesture, r) => if let Some(i) = self.find(&id).filter(|i| self.all[*i].running && self.all[*i].turn == turn) {
                self.all[i].waiting = self.all[i].waiting.saturating_sub(1);
                let (code, body) = r.unwrap_or((0, vec![]));
                self.call_any(i, if gesture { At::ReplyPress } else { At::Anywhere }, None, call, &[Arg::Num(code as f64), Arg::Bytes(&body)]);
                if let Some(s) = &self.all[i].script { s.unref(call) }
            },
            News::List(r) => { self.busy = false; self.changed = true; self.note.clear(); match r { Ok((l, b)) => { self.list = l; let _ = std::fs::create_dir_all(&self.dir); write(&self.dir.join("list.txt"), &b); } Err(e) => self.note = e } }
            News::Package(e, r) => {
                self.busy = false; self.changed = true;
                match r { Ok(b) => { let _ = std::fs::create_dir_all(&self.dir); if write(&self.dir.join(format!("{}.rclp", e.id)), &b) { self.note = format!("{} {} is installed.", e.name, e.version); self.package(&e.id) } else { self.note = "It could not be saved.".into() } } Err(e) => self.note = e }
            }
        } }
    }
    /// Once a drawn picture: what the scripts took over two seconds, and the start that went well.
    pub fn frame(&mut self) {
        if let Some(n) = &mut self.starting { *n -= 1; if *n == 0 { self.quit() } }
        if !self.live { return }
        for i in 0..self.all.len() {
            let p = &mut self.all[i];
            let Some(s) = &p.script else { continue };
            p.frames += 1;
            if p.frames % 120 == 0 { let t = s.spent(); let took = t - std::mem::replace(&mut p.spent, t); if p.frames > 120 && took > 0.06 { self.stop(i, "it took more than half a millisecond a frame") } }
        }
    }
    pub fn quit(&mut self) { if self.starting.take().is_some() { let _ = std::fs::remove_file(self.dir.join("starting")); } }
}
fn rcl_now_secs() -> f64 { thread_local! { static T: std::time::Instant = std::time::Instant::now(); } T.with(|t| t.elapsed().as_secs_f64()) }

#[cfg(test)]
mod tests {
    use super::*;
    const MENU: Place = Place { game: false, online: false, level: 2, between: false };
    fn temp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("rcl-plug-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn make(d: &std::path::Path, id: &str, more: &str, files: &[(&str, &str)]) {
        std::fs::create_dir_all(d.join(id)).unwrap();
        std::fs::write(d.join(id).join("plugin.json"), format!("{{\"id\":\"{id}\",\"name\":\"{id}\",\"version\":\"1.0.0\",\"api\":2,\"author\":\"a\",\"licence\":\"MIT\",\"summary\":\"s\"{more}}}")).unwrap();
        for (n, t) in files { std::fs::write(d.join(id).join(n), t).unwrap() }
    }
    fn cfg(on: &str) -> Cfg { let mut c = Cfg::new(); c.set("RCL_PLUGINS_ON", on); c }
    #[test] fn servers_decide_and_needs_hold() { let _one = one();
        let d = temp("place");
        make(&d, "aa", ",\"needs\":[\"bb\"]", &[]); make(&d, "bb", "", &[]); make(&d, "tool", ",\"permissions\":[\"practice\"]", &[("main.lua", "")]); make(&d, "old", ",\"needs\":[\"bb 2.0.0\"]", &[]);
        let mut p = Plugins::at(d.clone(), &cfg("aa bb tool old"));
        let on = |p: &Plugins| p.running().iter().map(|p| p.host.info.id.clone()).collect::<Vec<_>>().join(" ");
        p.settle(MENU); assert_eq!(on(&p), "aa bb tool");
        let net = Place { game: true, online: true, ..MENU };
        p.settle(net); assert_eq!(on(&p), "aa bb");
        p.settle(Place { level: 1, ..net }); assert_eq!(on(&p), "");
        p.settle(net); assert_eq!(on(&p), "", "not in the middle of a round");
        p.settle(Place { between: true, ..net }); assert_eq!(on(&p), "aa bb");
        p.settle(Place { level: 0, ..net }); assert_eq!(on(&p), "");
        p.settle(MENU); assert_eq!(on(&p), "aa bb tool");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test] fn a_start_that_did_not_finish_goes_without() { let _one = one();
        let d = temp("start"); make(&d, "aa", "", &[]);
        let c = cfg("aa");
        let mut p = Plugins::at(d.clone(), &c); p.settle(MENU); assert!(p.runs("aa") && d.join("starting").exists());
        let mut p = Plugins::at(d.clone(), &c); p.settle(MENU); assert!(!p.runs("aa") && !d.join("starting").exists());
        let mut p = Plugins::at(d.clone(), &c); p.settle(MENU); assert!(p.runs("aa"));
        for _ in 0..60 { p.frame() } assert!(!d.join("starting").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test] fn a_script_that_fails_or_is_slow_is_switched_off() { let _one = one();
        let d = temp("bad");
        make(&d, "err", "", &[("main.lua", "function on_tick() error('boom') end")]);
        make(&d, "loop", "", &[("main.lua", "function on_tick() while true do end end")]);
        make(&d, "slow", "", &[("main.lua", "function on_tick() for i = 1, 200000 do end end")]);
        make(&d, "good", ",\"permissions\":[\"settings\",\"chat\"]", &[("main.lua", "function on_load() settings.set('n', settings.get('n', 0) + 1) end function on_chat_show(n, l) if n == 'x' then return false end return '<' .. l .. '>' end")]);
        make(&d, "broken", ",\"permissions\":[\"root\"]", &[("main.lua", "")]);
        let c = cfg("err loop slow good broken");
        for n in 1..3 {
            let mut p = Plugins::at(d.clone(), &c); p.quit();
            p.settle(MENU);
            assert_eq!((p.runs("broken"), p.runs("err"), p.chat("x", "a".into()), p.chat("y", "a".into())), (false, true, None, Some("<a>".into())));
            p.every(c"on_tick", &[]);
            // A slow machine may reject the costly callback immediately; either
            // rejection point is valid, and it must be off after the frame budget.
            assert_eq!((p.runs("err"), p.runs("loop"), p.runs("good")), (false, false, true));
            assert!(p.all[p.find("err").unwrap()].why.contains("main.lua:1: boom"));
            for _ in 0..240 { p.every(c"on_tick", &[]); p.frame() }
            assert!(!p.runs("slow") && p.runs("good"));
            p.settle(MENU); assert!(!p.runs("err"));
            assert_eq!(p.all[p.find("good").unwrap()].host.settings["n"], Json::Num(n as f64));
            p.save_all();
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[cfg(test)] mod aesthetics_acceptance;
