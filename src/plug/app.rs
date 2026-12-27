//! Where plugins meet the game: what they see each frame, what they draw, and their pages in the menu.
use super::{http, json::Json, look, pack::*, script::*, Place, Plugins};
use crate::{audio, cfg::*, menu::*, render::{Renderer, T}, text, App, Game};
use std::{collections::BTreeMap, ffi::CStr, rc::Rc};

thread_local! { static PAGES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) }; }
/// Is there a page of this plugin to go to? A plugin's menus.txt may link one of a plugin that is off.
pub fn shows(id: &str) -> bool { PAGES.with(|p| p.borrow().iter().any(|x| x == id)) }

/// What was so in the last frame, to tell plugins what is new.
#[derive(Default)]
pub struct Track { pub mouse: (f32, f32), look: look::Look, players: BTreeMap<u16, (String, bool)>, round: Option<u32>, second: f64, wanted: String, page: String }

/// Draws what the plugins want in this frame. Their picture is 1080 high, and as wide as the window makes it.
pub fn plug_draw(p: &mut Plugins, r: &mut Renderer, hook: &CStr) {
    let (sx, sy) = (2.0 / p.snap.width.max(1.0), 2.0 / 1080.0);
    let (x, y) = (|v: f32| v * sx - 1.0, |v: f32| 1.0 - v * sy);
    let c4 = |c: [f32; 4]| c;
    for (id, files, all) in p.draw(hook) {
        for d in all { match d {
            Draw::Text(a, b, size, s, c) => r.letters(x(a), y(b), size * 0.5 * sx, size * sy, &s, c4(c)),
            Draw::Rect([a, b, w, h], c) => r.rect(x(a), y(b + h), x(a + w), y(b), c4(c)),
            Draw::Line([a, b, c, d], w, col) => {
                let (dx, dy) = (c - a, d - b);
                let l = (dx * dx + dy * dy).sqrt();
                if l < 1e-3 { continue }
                let (nx, ny) = (-dy / l * w * 0.5, dx / l * w * 0.5);
                r.flat(T::None);
                r.quad([[a + nx, b + ny], [c + nx, d + ny], [c - nx, d - ny], [a - nx, b - ny]].map(|q| [x(q[0]), y(q[1]), 0.0, 0.0, 0.0]), c4(col));
            }
            Draw::Image(n, [a, b, w, h], alpha) => {
                let t = files.get(&n).map_or(0, |f| r.picture(&id, &n, f));
                if t == 0 { continue }
                r.flat(T::None); r.mode.tex = t;
                r.quad([[x(a), y(b + h), 0.0, 0.0, 1.0], [x(a + w), y(b + h), 0.0, 1.0, 1.0], [x(a + w), y(b), 0.0, 1.0, 0.0], [x(a), y(b), 0.0, 0.0, 0.0]], [1.0, 1.0, 1.0, alpha]);
            }
        } }
    }
}
/// Text on one line of a menu.
fn cut(s: &str) -> String { plain(s, 80) }
fn note(m: &mut Menu, s: &str) {
    // the menu does not break its lines
    let mut l = String::new();
    for w in s.split(' ') { if !l.is_empty() && l.chars().count() + w.chars().count() > 58 { m.add(Kind::Note, std::mem::take(&mut l), String::new()) } if !l.is_empty() { l.push(' ') } l += w }
    if !l.is_empty() { m.add(Kind::Note, l, String::new()) }
}

impl App {
    /// Once a frame, after the game.
    pub fn plugins(&mut self, dt: f64) {
        self.plug.poll();
        if self.plug.all.is_empty() && self.plug.asks.is_empty() && !self.plug.changed { return self.plug_wanted() }
        let place = self.plug_place();
        self.plug.settle(place);
        if self.plug.live {
            self.plug_see(place);
            self.plug_tell(place);
            self.plug_at.second += dt;
            if self.plug_at.second >= 1.0 { self.plug_at.second = 0.0; self.plug.every(c"on_tick", &[]); self.plug.save_all() }
        }
        self.plug_wanted();
        for (id, a) in std::mem::take(&mut self.plug.asks) { match a {
            // a script's own lines are for the one who makes it
            Ask::Log(s) => if s.starts_with("switched off: ") || self.plug.find(&id).is_some_and(|i| self.plug.all[i].folder) { self.con.print(&format!("{id}: {}\n", plain(&s, 300)), self.clock) },
            Ask::Open(u) => http::browse(&u),
            Ask::Join(a) => self.join(&a, &a),
            Ask::Refresh => self.plug.changed = true,
            Ask::Play(n, loud) => if let Some(s) = self.plug.find(&id).and_then(|i| self.plug.all[i].files.get(&n)).and_then(|b| wav(b).ok()) { audio::play(s, loud) },
            Ask::Web { .. } => {}
        } }
        // two pages of one script share its rows: the one on top has to be the one built last
        let top = self.ui.stack.last().map_or(String::new(), |m| m.id.clone());
        if top != self.plug_at.page { if top.starts_with("plugin:") { self.plug.changed = true } self.plug_at.page = top }
        if std::mem::take(&mut self.plug.changed) { self.plug_menus() }
    }
    fn plug_place(&self) -> Place {
        let Some(g) = &self.game else { return Place { game: false, online: false, level: 2, between: true } };
        let (w, online) = (g.world(), matches!(g, Game::N(_)));
        Place { game: true, online, level: w.set.plugins, between: g.now() <= 0.0 || !g.me().and_then(|i| w.cyc.get(i)).is_some_and(|c| c.alive) }
    }
    /// The picture of the game that scripts get to see.
    fn plug_see(&mut self, at: Place) {
        let (w, h) = self.size;
        let mut s = Snap { fps: self.fps, width: 1080.0 * w.max(1) as f32 / h.max(1) as f32, running: self.plug.all.iter().filter(|p| p.running).map(|p| p.host.info.id.clone()).collect(), ..Default::default() };
        if let Some(g) = &self.game {
            let (w, name) = (g.world(), |n: &str| text::plain(n));
            s.time = Some(g.now());
            let own = g.me().and_then(|i| w.cyc.get(i)).filter(|c| c.alive);
            s.players = self.rows.0.iter().filter(|r| r.active).map(|r| Player { name: name(&r.name), team: self.rows.1.iter().find(|t| t.id == r.team).map_or(String::new(), |t| name(&t.name)), color: r.color, score: r.score, alive: r.alive, own: r.me, ping: (r.ping * 1000.0).round() }).collect();
            s.me = self.rows.0.iter().find(|r| r.me).map(|r| Me { name: name(&r.name), alive: own.is_some(), score: r.score, ping: (r.ping * 1000.0).round(), speed: own.map_or(0.0, |c| c.speed()), rubber_max: w.set.rubber, rubber: own.map_or(0.0, |c| (c.rubber / w.set.rubber.max(0.01)).clamp(0.0, 1.0)), brakes: own.map_or(0.0, |c| c.brake_res.clamp(0.0, 1.0)) });
            if let Game::N(c) = g { s.address = Some(c.address()); s.ticket = w.set.plugins_ticket.chars().take(500).collect() }
            if !at.online { let me = g.me(); s.cycles = Some(w.cyc.iter().enumerate().map(|(i, c)| Cycle { name: name(&c.name), own: Some(i) == me, alive: c.alive, x: c.pos.x, y: c.pos.y, dx: c.dir.x, dy: c.dir.y, speed: c.speed() }).collect()) }
        }
        s.fastest = self.fastest.clone(); s.scores = self.scores;
        s.shows = ["HUD", "SPEED", "RUBBER", "BRAKE", "SCORE", "FASTEST", "ALIVE", "PING", "FPS", "TIME", "TIME_24"].into_iter().filter(|k| self.cfg.b(&format!("SHOW_{k}"))).collect();
        self.plug.snap = Rc::new(s);
    }
    /// Rounds and deaths, as they happen.
    fn plug_tell(&mut self, _: Place) {
        let (mut round, mut now) = (None, BTreeMap::new());
        if let Some(g) = &self.game {
            let (w, me) = (g.world(), g.me());
            now = w.cyc.iter().enumerate().filter(|(_, c)| c.alive).map(|(i, c)| (c.id, (text::plain(&c.name), Some(i) == me))).collect();
            if !w.cyc.is_empty() { round = Some(self.round.0) }
        }
        let k = &mut self.plug_at;
        let (was, before) = (std::mem::replace(&mut k.round, round), std::mem::replace(&mut k.players, now.clone()));
        if was != round {
            if was.is_some() { self.plug.every(c"on_round_end", &[]) }
            if round.is_some() { self.plug.every(c"on_round_start", &[]) }
        } else { for (id, (n, own)) in before { if !now.contains_key(&id) { self.plug.every(c"on_death", &[Arg::Str(&n), Arg::Bool(own)]) } } }
    }
    /// A server may say which plugins it asks for. The client only says so: what it means is up to the server.
    fn plug_wanted(&mut self) {
        let s = match &self.game { Some(Game::N(c)) => c.world.set.plugins_wanted.as_str(), _ => "" };
        if s == self.plug_at.wanted { return }
        self.plug_at.wanted = s.to_string();
        for (id, v) in wants(&self.plug_at.wanted).into_iter().take(5) {
            let have = self.plug.find(&id).map(|i| &self.plug.all[i]).filter(|p| p.on && version(&p.host.info.version) >= version(&v));
            if have.is_none() { self.con.print(&say("plugins_wanted", &[&id, &v]), self.clock) }
        }
    }
    /// Pictures, sounds, texts and menus of the running plugins.
    pub fn plug_look(&mut self, r: &mut Renderer) {
        self.plug.relook = false;
        r.forget();
        look::apply(&mut self.plug_at.look, &self.plug.running(), &self.cfg, r);
        PAGES.with(|p| *p.borrow_mut() = self.plug.running().iter().filter(|p| p.host.info.may("menu")).map(|p| p.host.info.id.clone()).collect());
        self.plug.changed = true;
    }
    /// Builds the open menus that plugins have to do with again, each with its entry still chosen.
    fn plug_menus(&mut self) {
        for i in 0..self.ui.stack.len() {
            let id = self.ui.stack[i].id.clone();
            let m = if id.starts_with("plug") { if id.starts_with("plugin:") && i + 1 < self.ui.stack.len() { continue } self.plug_menu(&id) } else if laid(&id) { Some(Menu::build(&id, &self.cfg, self.ui.game, self.ui.net)) } else { None };
            let old = &mut self.ui.stack[i];
            if let Some(mut m) = m { let n = old.items.get(old.sel).map_or("", |i| i.kind.name()); m.sel = m.items.iter().position(|i| !n.is_empty() && i.kind.name() == n).unwrap_or(if m.items.len() == old.items.len() { old.sel } else { first(&m) }); m.off = old.off; m.cur = old.cur; if matches!(m.items[m.sel].kind, Kind::Note) { m.sel = first(&m) } *old = m }
        }
    }
    fn plug_menu(&mut self, id: &str) -> Option<Menu> {
        let mut m = Menu::new(id, t("plugins"));
        if id == "plugins" {
            for p in &self.plug.all { let i = &p.host.info; let state = if !p.why.is_empty() { t("plugins_wrong") } else if p.running { t("plugins_on") } else if p.on { t("plugins_waits") } else { t("plugins_off") }; m.add(Kind::Do(format!("plug:show {}", i.id)), format!("{}  {state}", cut(&i.name)), cut(&i.summary)) }
            m.add(Kind::Do("plug:find".into()), t("plugins_find"), t("plugins_find_help"));
            m.add(Kind::Do("plug:again".into()), t("plugins_again"), t("plugins_again_help"));
            note(&mut m, &self.plug.note);
        } else if id == "plugfind" {
            m.title = t("plugins_find");
            for e in self.plug.list.all.iter() {
                let have = self.plug.find(&e.id).map(|i| self.plug.all[i].host.info.version.clone());
                let state = match have { None => String::new(), Some(v) if version(&v) < version(&e.version) => t("plugins_newer"), Some(_) => t("plugins_have") };
                m.add(Kind::Do(format!("plug:get {}", e.id)), format!("{} {}  {state}", cut(&e.name), e.version), format!("{} ({}, {})", cut(&e.summary), cut(&e.author), t(if e.reviewed { "plugins_reviewed" } else { "plugins_unreviewed" })))
            }
            if self.plug.list.all.is_empty() && !self.plug.busy { m.add(Kind::Note, t("plugins_none"), String::new()) }
            if self.plug.busy && self.plug.note.is_empty() { m.add(Kind::Note, t("plugins_busy"), String::new()) }
            note(&mut m, &self.plug.note);
        } else if let Some(id) = id.strip_prefix("plugshow:") {
            let p = &self.plug.all[self.plug.find(id)?];
            let i = &p.host.info;
            m.title = cut(&i.name);
            self.cfg.set(&format!(".PLUGON:{id}"), if p.on { "1" } else { "0" });
            if !p.files.is_empty() {
                m.add(Kind::Toggle(format!(".PLUGON:{id}")), t("plugins_use"), t("plugins_use_help"));
                presets(p, &mut m, &mut self.cfg);
                if p.running && i.may("menu") { m.add(Kind::Do(format!("plug:page {id} ")), t("plugins_page"), t("plugins_page_help")) }
                for (a, n) in &i.actions { m.add(Kind::Key(format!("PLUGIN:{id}:{a}")), cut(n), t("plugins_key_help")) }
            }
            if !p.folder { m.add(Kind::Do(format!("plug:drop {id}")), t("plugins_remove"), t("plugins_remove_help")) }
            m.add(Kind::Note, String::new(), String::new());
            if !p.why.is_empty() { note(&mut m, &plain(&format!("{}: {}", t("plugins_wrong"), p.why), 300)) }
            if !i.version.is_empty() {
                note(&mut m, &cut(&i.summary));
                note(&mut m, &format!("{} {}, {}, {}", i.version, cut(&i.author), cut(&i.licence), t(if self.plug.reviewed(p) { "plugins_reviewed" } else { "plugins_unreviewed" })));
                for (k, words) in MAY { if i.may(k) { note(&mut m, &if k == "web" { format!("It may talk to {}.", i.hosts.join(", ")) } else { format!("It may {words}.") }) } }
                if !i.needs.is_empty() { note(&mut m, &format!("It needs {}.", i.needs.iter().map(|n| n.0.clone()).collect::<Vec<_>>().join(", "))) }
            }
        } else if let Some(id) = id.strip_prefix("plugdrop:") {
            // the way back comes first, so that pressing enter twice keeps the plugin
            m.title = format!("{} {}?", t("plugins_remove"), cut(&self.plug.all[self.plug.find(id)?].host.info.name));
            m.add(Kind::Exit, t("plugins_keep"), String::new());
            m.add(Kind::Do(format!("plug:remove {id}")), t("plugins_remove"), t("plugins_remove_help"));
            m.add(Kind::Note, String::new(), String::new());
            note(&mut m, &t("plugins_remove_help"));
            if !self.plug.list.all.iter().any(|e| e.id == id) { note(&mut m, &t("plugins_remove_gone")) }
            m.sel = first(&m);
            return Some(m);
        } else if let Some(id) = id.strip_prefix("pluglook:") {
            let p = &self.plug.all[self.plug.find(id)?];
            m.title = cut(&p.host.info.name);
            presets(p, &mut m, &mut self.cfg);
        } else if let Some((id, page)) = id.strip_prefix("plugin:").and_then(|r| r.split_once(':')) {
            m.title = self.plug.find(id).map_or(String::new(), |i| cut(&self.plug.all[i].host.info.name));
            for r in self.plug.page(id, page).unwrap_or_default() {
                let key = |k: &str| format!(".PLUG:{id}:{k}");
                let host = &self.plug.all[self.plug.find(id)?].host;
                let v = |k: &str| match host.settings.get(k) { Some(Json::Bool(b)) => (*b as u8).to_string(), Some(Json::Num(n)) => n.to_string(), Some(Json::Str(s)) => s.clone(), _ => String::new() };
                match r {
                    Row::Text(s) => m.add(Kind::Note, plain(&s, 200), String::new()),
                    Row::Button(s, f) => m.add(Kind::Do(format!("plug:press {id} {f}")), cut(&s), String::new()),
                    Row::Page(s, p) => m.add(Kind::Do(format!("plug:page {id} {p}")), cut(&s), String::new()),
                    Row::Toggle(s, k) => { self.cfg.set(&key(&k), &v(&k)); m.add(Kind::Toggle(key(&k)), cut(&s), String::new()) }
                    Row::Num(s, k, a, b, c) => { self.cfg.set(&key(&k), &v(&k)); m.add(Kind::Num(key(&k), a, b, c), cut(&s), String::new()) }
                    Row::Choice(s, k, all) => { self.cfg.set(&key(&k), &v(&k)); m.add(Kind::Pick(key(&k), all.into_iter().map(|a| (a.clone(), cut(&a), String::new())).collect()), cut(&s), String::new()) }
                    Row::Input(s, k, most) => { self.cfg.set(&key(&k), &v(&k)); m.add(Kind::Text(key(&k), most, false), cut(&s), String::new()) }
                    Row::Key(a) => { let n = host.info.actions.iter().find(|x| x.0 == a).map_or(String::new(), |x| cut(&x.1)); m.add(Kind::Key(format!("PLUGIN:{id}:{a}")), n, String::new()) }
                }
            }
        } else { return None }
        m.add(Kind::Exit, t("menuitem_exit_text"), t("menuitem_exit_help"));
        m.sel = first(&m);
        Some(m)
    }
    fn plug_open(&mut self, id: &str) { if let Some(m) = self.plug_menu(id) { self.ui.push(m); self.plug_at.page = id.into() } }
    /// "plugins", or "plug:" and what to do with which.
    pub fn plug_act(&mut self, a: &str) {
        let w: Vec<&str> = a.strip_prefix("plug:").unwrap_or("list").split(' ').collect();
        let id = w.get(1).copied().unwrap_or("");
        match w[0] {
            "list" => self.plug_open("plugins"),
            "show" => self.plug_open(&format!("plugshow:{id}")),
            "drop" => self.plug_open(&format!("plugdrop:{id}")),
            "looks" => self.plug_open(&format!("pluglook:{id}")),
            "find" => { self.plug.note.clear(); self.plug.refresh(false); self.plug_open("plugfind") }
            "again" => { let c = std::mem::replace(&mut self.cfg, Cfg::new()); self.plug.scan(&c); self.cfg = c; self.plug.note.clear() }
            "get" => match self.plug.find(id).map(|i| version(&self.plug.all[i].host.info.version)) { Some(v) if self.plug.list.all.iter().any(|e| e.id == id && version(&e.version) <= v) => self.plug_open(&format!("plugshow:{id}")), _ => self.plug.install(id) },
            "remove" => { self.plug.remove(id, &mut self.cfg); let gone = [format!("plugshow:{id}"), format!("plugdrop:{id}")]; self.ui.stack.retain(|m| !gone.contains(&m.id)); if self.ui.stack.is_empty() { self.plug_open("plugins") } }
            "page" => self.plug_open(&format!("plugin:{id}:{}", w.get(2).copied().unwrap_or(""))),
            "press" => if let Some(f) = w.get(2).and_then(|f| f.parse().ok()) { self.plug.press(id, f) },
            _ => {}
        }
    }
    /// A row of a plugin's page, or its own switch, was changed by the player.
    pub fn plug_set(&mut self, k: &str) {
        let v = self.cfg.s(k).to_string();
        let window = |c: &Cfg| ["FULLSCREEN", "WINDOW_SIZE", "ARMAGETRON_VSYNC"].map(|k| c.s(k).to_string());
        let was = window(&self.cfg);
        if let Some(id) = k.strip_prefix(".PLUGON:") { self.plug.switch(id, v == "1", &mut self.cfg) }
        if let Some((id, g)) = k.strip_prefix(".PLUGPRE:").and_then(|k| k.split_once(':')) { self.plug.choose(id, g, &v, &mut self.cfg) }
        if window(&self.cfg) != was { self.window = true; self.full = true }
        let Some((id, k)) = k.strip_prefix(".PLUG:").and_then(|r| r.split_once(':')) else { return };
        let Some(i) = self.plug.find(id).filter(|i| self.plug.all[*i].running) else { return };
        let h = &mut self.plug.all[i].host;
        let j = match h.settings.get(k) { Some(Json::Bool(_)) => Json::Bool(v == "1"), Some(Json::Num(_)) => Json::Num(v.parse().unwrap_or(0.0)), _ => Json::Str(v) };
        let _ = h.keep(k, j);
        self.plug.one(i, c"on_settings", &[Arg::Str(k)]);
    }
    /// "id:action", by a key the player bound to it.
    pub fn plug_key(&mut self, a: &str) { if let Some((id, a)) = a.split_once(':') { self.plug.action(id, a) } }
}
/// A row for each group of presets.
fn presets(p: &super::Plugin, m: &mut Menu, cfg: &mut Cfg) {
    for g in p.groups() {
        let k = format!(".PLUGPRE:{}:{g}", p.host.info.id);
        let now = p.chosen(cfg).into_iter().find(|c| super::group(c).0 == g).unwrap_or("").to_string();
        cfg.set(&k, &now);
        let all = std::iter::once((String::new(), t("plugins_no_preset"), String::new())).chain(p.presets.iter().filter(|n| super::group(n).0 == g).map(|n| (n.clone(), cut(super::group(n).1), String::new()))).collect();
        m.add(Kind::Pick(k, all), if g.is_empty() { t("plugins_preset") } else { cut(g) }, t("plugins_preset_help"));
    }
}
fn first(m: &Menu) -> usize { m.items.iter().position(|i| !matches!(i.kind, Kind::Note)).unwrap_or(0) }
