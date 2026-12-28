//! The original server browser: asks a master server for the list, then every server for its details.
//! Two threads talk to the network, so neither waits for a picture: one to a master, one to the servers.
use crate::{cfg::*, hud::to, menu::*, net::{Client, Phase}, render::*, text::*, wire::*};
use std::collections::VecDeque;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

mod skin;

const MASTERS: [&str; 4] = ["master1.armagetronad.org:4533", "master2.armagetronad.org:4533", "master3.armagetronad.net:4533", "master4.armagetronad.net:4533"];
/// The newest protocol version this client speaks.
const OURS: i32 = 18;
/// How long a master may take to let us in, and how long we listen for servers near us.
const PATIENCE: f64 = 2.5;
const NEAR: f64 = 0.25;
/// Between two questions to servers; before one is asked again; and how often (the original: 25 ms, 0.5 s, 4).
const GAP: Duration = Duration::from_millis(5);
const AGAIN: Duration = Duration::from_millis(500);
const TIMES: u8 = 4;

/// What the threads report.
enum News { Line(String), Found(String, u16), Resolved(String, SocketAddr), Listed, Failed(&'static str), Answer(SocketAddr, f64, Vec<u16>), Silent(SocketAddr) }
enum Ask { One(SocketAddr), Near(String, u16, u16) }

#[derive(Clone, Default)]
pub struct Server { pub addr: String, at: Option<SocketAddr>, pub name: String, users: i32, most: i32, low: i32, high: i32, release: String, names: String, options: String, url: String, ping: f64, known: bool, silent: bool, missed: u8, listed: bool, bias: i32, score: i32, kept: bool }
impl Server {
    fn dead(&self) -> bool { self.silent && !self.known || self.missed >= 4 }
    fn polling(&self) -> bool { !self.known && !self.dead() }
    fn rate(&mut self) {
        if !self.known { return }
        let mut s = 100.0;
        if self.ping > 0.1 { s -= (self.ping - 0.1) * 300.0 }
        if let Some(n) = usize::try_from(self.users).ok().and_then(|u| [-100.0, 0.0, 100.0, 250.0, 300.0, 300.0, 250.0, 100.0].get(u)) { s += n }
        if self.users >= self.most { s -= 200.0 }
        if self.low > OURS || self.high < 0 { s -= 400.0 }
        s -= 10.0 * (self.high - OURS).abs() as f64;
        self.score = s as i32 + self.bias;
    }
    fn read(&mut self, r: &mut Rd) {
        // anyone can put a server on the list: no more of its texts than the screen needs
        let text = |r: &mut Rd, most| r.str().chars().take(most).collect::<String>();
        self.name = text(r, 500); self.users = r.int();
        if !r.end() { self.low = r.int(); self.high = r.int(); self.release = text(r, 75) }
        if !r.end() { self.most = r.int() }
        if !r.end() { self.names = text(r, 5000); self.options = text(r, 240); self.url = text(r, 75) }
        self.known = true; self.silent = false; self.missed = 0;
    }
    /// The line kept until next time: the list is there at once, and the good servers are asked first.
    fn line(&self) -> String { [&self.addr, &self.bias.to_string(), &self.score.to_string(), &self.missed.to_string(), &self.name, &self.release, &self.url].map(|s| s.replace(['\t', '\n', '\r'], " ")).join("\t") }
    fn kept(l: &str) -> Option<Server> {
        let v: Vec<&str> = l.split('\t').collect();
        let [addr, bias, score, missed, name, release, url] = v[..] else { return None };
        Some(Server { at: Some(addr.parse().ok()?), addr: addr.into(), bias: bias.parse().ok()?, score: score.parse().ok()?, missed: missed.parse().ok()?, name: name.into(), release: release.into(), url: url.into(), ping: 10.0, ..Default::default() })
    }
}
fn shelf() -> std::path::PathBuf { std::env::current_exe().unwrap_or_default().with_file_name("servers.txt") }

pub struct Browser {
    rep: Option<(u32, char, f64, f64)>, pub m: Menu, all: Vec<Server>, show: Vec<usize>, t0: Instant, find: String, key: usize, sorted: f64, last_key: f64, last_refresh: f64, last_poll: f64, want: f32, seen: f64, friends: bool,
    navigated: bool, view_aspect: f32, search_forced: bool, ascending: bool, lan: Option<(String, u16, u16)>, news: Receiver<News>, ask: Sender<Ask>,
    /// still fetching the list: the console has the screen
    pub loading: bool, found: usize,
    /// for the console, and a message for the whole screen
    pub lines: Vec<String>, pub fail: Option<&'static str>,
}

/// "Receiving server 10..." and so on: the count as the original reports it, some way behind.
fn count(n: usize, told: &mut usize) -> Option<String> {
    if n <= *told + 9 { return None }
    let s = say("network_master_status", &[&told.to_string()]);
    *told = n / 10 * 10;
    Some(s)
}
/// Logs in to one master after the other until one hands out its list.
fn masters(tx: Sender<News>, own: String) -> Option<()> {
    let all = if own.is_empty() { MASTERS.to_vec() } else { vec![own.as_str()] };
    let first = Instant::now().elapsed().subsec_nanos() as usize ^ std::process::id() as usize ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_micros() as usize);
    let line = |s: &str| tx.send(News::Line(s.into())).ok();
    for i in 0..all.len() {
        let k = (first + i) % all.len();
        if i > 0 { line(&t("network_master_timeout_retry"))? }
        line(&say("network_master_connecting", &[&format!("Master Server {}", k + 1)]))?;
        let Ok(mut c) = Client::connect(all[k], "", [0; 3]) else { continue };
        line(&t("network_login_process"))?;
        c.list = Some(vec![]);
        let (mut n, mut told, mut quiet, mut inside) = (0, 10, Instant::now(), false);
        while c.real() < 60.0 {
            c.poll();
            if c.me() != 0 && !inside { inside = true; quiet = Instant::now(); for s in entry(c.me()) { line(&s)? } line(&t("network_master_reqlist"))? }
            let l = c.list.as_ref().unwrap();
            for (a, p) in &l[n..] {
                if a.parse::<std::net::IpAddr>().is_ok() { tx.send(News::Found(a.clone(), *p)).ok()? }
                else {
                    // the few that come as names are looked up aside
                    let (tx, a, p) = (tx.clone(), a.clone(), *p);
                    std::thread::spawn(move || if let Some(q) = (a.as_str(), p).to_socket_addrs().ok().and_then(|mut q| q.find(|q| q.is_ipv4())) { let _ = tx.send(News::Found(q.ip().to_string(), p)); });
                }
            }
            if l.len() > n { n = l.len(); quiet = Instant::now(); if let Some(s) = count(n, &mut told) { line(&s)? } }
            if matches!(c.phase, Phase::Over(..)) || !inside && c.real() > PATIENCE || inside && quiet.elapsed().as_secs_f64() > 4.0 { break }
            std::thread::sleep(Duration::from_millis(1));
        }
        let refused = !inside && matches!(c.phase, Phase::Over(..));
        c.quit();
        if n > 0 { line(&say("network_master_finish", &[&n.to_string()]))?; return tx.send(News::Listed).ok() }
        if refused { return tx.send(News::Failed("network_master_denied")).ok() }
    }
    tx.send(News::Failed("network_master_timeout")).ok()
}
/// What the original says while it enters a server.
pub fn entry(me: u16) -> [String; 5] { [say("network_login_success", &[&me.to_string()]), t("network_login_sync"), t("network_login_relabeling"), t("network_login_sync2"), t("network_login_done")] }

/// Asks servers one after the other, and again those that do not answer.
fn asker(sock: UdpSocket, rx: Receiver<Ask>, tx: Sender<News>) -> Option<()> {
    let (mut wait, mut open, mut near) = (VecDeque::new(), Vec::<(SocketAddr, u8, Instant)>::new(), None);
    let (mut next, mut b) = (Instant::now(), [0u8; 4096]);
    let send = |d: u16, a: SocketAddr| { let _ = sock.send_to(&packet(d), a); };
    loop {
        let quiet = wait.is_empty() && open.is_empty() && near.is_none_or(|t: Instant| t.elapsed().as_secs() > 10);
        let mut a = if quiet { near = None; Some(rx.recv().ok()?) } else { None };
        loop {
            match a.take().map_or_else(|| rx.try_recv(), Ok) {
                Ok(Ask::One(a)) => { wait.retain(|w: &(SocketAddr, u8)| w.0 != a); open.retain(|o| o.0 != a); wait.push_back((a, 0)) }
                Ok(Ask::Near(a, lo, hi)) => { near = Some(Instant::now()); for p in lo..=hi.max(lo) { if let Some(a) = (a.as_str(), p).to_socket_addrs().ok().and_then(|mut a| a.next()) { send(52, a) } } }
                Err(TryRecvError::Empty) => break,
                Err(_) => return None,
            }
        }
        let now = Instant::now();
        if now >= next { if let Some((a, n)) = wait.pop_front() { send(53, a); open.push((a, n + 1, Instant::now())); next = now + GAP } }
        loop {
            let (n, from) = match sock.recv_from(&mut b) { Ok(x) => x, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break, Err(_) => continue };
            for (desc, _, d) in split(&b[..n]).0 {
                if desc == 50 && near.is_some() { tx.send(News::Found(from.ip().to_string(), from.port())).ok()? }
                if desc == 51 { if let Some(i) = open.iter().position(|o| o.0 == from) { let o = open.remove(i); tx.send(News::Answer(from, o.2.elapsed().as_secs_f64(), d)).ok()? } }
            }
        }
        for i in (0..open.len()).rev() { if open[i].2.elapsed() > AGAIN { let (a, n, _) = open.remove(i); if n < TIMES { wait.push_back((a, n)) } else { tx.send(News::Silent(a)).ok()? } } }
        std::thread::sleep(Duration::from_millis(1));
    }
}

impl Browser {
    pub fn new(cfg: &Cfg, lan: bool) -> Browser {
        let mut m = Menu::new("browser", "Server Browser".into());
        m.below = 0.1; m.sel = 0; if skinned() { m.off = 0.0 }
        let port = |k| cfg.i(k).clamp(1024, 65535) as u16;
        let ((tx, news), (ask, rx)) = (channel(), channel());
        if let Ok(s) = UdpSocket::bind("0.0.0.0:0") {
            let _ = s.set_nonblocking(true); let _ = s.set_broadcast(true);
            let tx = tx.clone();
            std::thread::spawn(move || asker(s, rx, tx));
        }
        let near = lan.then(|| (cfg.s("LAN_ADDRESS").to_string(), port("PORT_MIN"), port("PORT_MAX").min(port("PORT_MIN").saturating_add(200))));
        let mut b = Browser { rep: None, m, all: vec![], show: vec![], t0: Instant::now(), find: String::new(), key: if skinned() { 2 } else { 3 }, sorted: -9.0, last_key: 0.0, last_refresh: -9.0, last_poll: -9.0, want: -0.9, seen: 0.0, friends: cfg.b("ENABLE_FRIENDS"), navigated: false, view_aspect: 1.0, search_forced: false, ascending: false, lan: near, news, ask, loading: true, found: 0, lines: vec![], fail: None };
        if lan { b.lines.push(t("network_master_reqlist")); b.call() } else {
            // those we know are asked while the master is still busy, the best ones first
            b.all = std::fs::read_to_string(shelf()).unwrap_or_default().lines().filter_map(Server::kept).collect();
            if skinned() { for i in 1..=10 {
                let host = cfg.s(&format!("BOOKMARK_{i}_ADDRESS")); let port = cfg.i(&format!("BOOKMARK_{i}_PORT"));
                if host.is_empty() || !(1..=65535).contains(&port) { continue }
                let addr = format!("{host}:{port}");
                if !b.all.iter().any(|s| s.addr == addr) {
                    let at = addr.parse().ok(); let title = cfg.s(&format!("BOOKMARK_{i}_NAME"));
                    if at.is_none() {
                        let tx = tx.clone(); let addr = addr.clone();
                        std::thread::spawn(move || { if let Some(at) = addr.to_socket_addrs().ok().and_then(|mut a| a.find(|a| a.is_ipv4())) { let _ = tx.send(News::Resolved(addr, at)); } });
                    }
                    b.all.push(Server { name: if title.is_empty() { addr.clone() } else { title.into() }, addr, at, ping: 10.0, kept: true, ..Default::default() });
                }
            } }
            b.all.sort_by_key(|s| -s.score);
            b.ask_all();
            let own = cfg.s("MASTER_SERVER").to_string();
            std::thread::spawn(move || masters(tx, own));
        }
        b.sort(cfg); b
    }
    fn now(&self) -> f64 { self.t0.elapsed().as_secs_f64() }
    fn call(&self) { if let Some((a, lo, hi)) = &self.lan { let _ = self.ask.send(Ask::Near(a.clone(), *lo, *hi)); } }
    fn ask_all(&mut self) { for s in &mut self.all { s.silent = false; if let Some(a) = s.at { let _ = self.ask.send(Ask::One(a)); } } }
    fn find(&mut self, a: SocketAddr) -> Option<&mut Server> { self.all.iter_mut().find(|s| s.at == Some(a)) }
    pub fn give(&mut self, n: &str, p: u16) {
        let addr = format!("{n}:{p}");
        self.found += 1;
        if let Some(s) = self.all.iter_mut().find(|s| s.addr == addr) { s.listed = true; return }
        let Ok(at) = addr.parse() else { return };
        self.all.push(Server { name: addr.clone(), at: Some(at), addr, ping: 10.0, score: -10000, listed: true, ..Default::default() });
        let _ = self.ask.send(Ask::One(at));
    }
    /// Takes in what the threads have to tell.
    pub fn poll(&mut self, cfg: &Cfg) {
        while let Ok(n) = self.news.try_recv() {
            match n {
                News::Line(s) => if self.loading { self.lines.push(s) },
                News::Found(a, p) => { self.give(&a, p); if !self.loading { self.sorted = -9.0 } }
                News::Resolved(addr, at) => if let Some(s) = self.all.iter_mut().find(|s| s.addr == addr) { s.at = Some(at); let _ = self.ask.send(Ask::One(at)); },
                News::Listed => {
                    // what the master no longer has goes, unless we like it
                    self.all.retain_mut(|s| s.listed || skinned() && s.kept || s.bias > 0 && { s.bias -= 10; true });
                    self.save(); self.enter(cfg)
                }
                News::Failed(w) => if self.loading { self.fail = Some(w); self.enter(cfg) },
                News::Answer(a, ping, d) => if let Some(s) = self.find(a) { let mut r = Rd::new(&d); let _ = (r.int(), r.str()); s.ping = ping; s.read(&mut r); s.rate() },
                News::Silent(a) => if let Some(s) = self.find(a) { s.silent = true; s.missed = s.missed.saturating_add(1) },
            }
        }
        if self.lan.is_some() && self.loading && self.now() > NEAR { let n = self.found; self.lines.push(say("network_master_finish", &[&n.to_string()])); self.enter(cfg) }
        if self.loading { return }
        if self.now() - self.sorted > 2.0 { self.sort(cfg) }
        if self.lan.is_some() && self.now() - self.seen > 10.0 { self.seen = self.now(); self.call() }
    }
    /// The list is complete, or there will not be a newer one: the menu opens.
    fn enter(&mut self, cfg: &Cfg) { if self.loading { self.loading = false; self.seen = self.now(); self.sort(cfg); self.m.sel = if skinned() && !self.search_forced && !self.show.is_empty() { 1 } else { 0 } } }
    fn save(&self) { if self.lan.is_none() && !cfg!(test) { let _ = std::fs::write(shelf(), self.all.iter().map(|s| s.line() + "\n").collect::<String>()); } }
    fn sort(&mut self, cfg: &Cfg) {
        let keep = self.m.sel.checked_sub(1).filter(|_| !skinned() || self.navigated).and_then(|i| self.show.get(i)).copied();
        self.sorted = self.now();
        let find = self.find.to_lowercase();
        let pals: Vec<String> = (1..=10).map(|i| cfg.s(&format!("FRIEND_{i}")).to_string()).filter(|s| !s.is_empty()).collect();
        let case = cfg.b("ENABLE_FRIENDS_CASING");
        let low = |s: &str| if case { s.to_string() } else { s.to_lowercase() };
        for s in &mut self.all { s.kept = (1..=10).any(|i| { let a = cfg.s(&format!("BOOKMARK_{i}_ADDRESS")); !a.is_empty() && s.addr == format!("{a}:{}", cfg.i(&format!("BOOKMARK_{i}_PORT")).max(1)) }) }
        let with: Vec<usize> = (0..self.all.len()).filter(|i| { let s = &self.all[*i];
            if !find.is_empty() { plain(&s.name).to_lowercase().contains(&find) || skinned() && plain(&s.names).to_lowercase().contains(&find) } else if self.friends && !pals.is_empty() { pals.iter().any(|p| low(&s.names).contains(&low(p))) } else { true } }).collect();
        self.show = if with.is_empty() && find.is_empty() { (0..self.all.len()).collect() } else { with };
        let a = &self.all;
        let key = self.key; let reverse = skinned() && self.ascending;
        self.show.sort_by(|x, y| { let (p, q) = (&a[*x], &a[*y]);
            (if skinned() { q.kept.cmp(&p.kept) } else { std::cmp::Ordering::Equal }).then_with(|| { let order = match key { 0 => p.dead().cmp(&q.dead()).then_with(|| plain(&p.name).to_lowercase().cmp(&plain(&q.name).to_lowercase())), 1 => p.ping.total_cmp(&q.ping), 2 => q.users.cmp(&p.users), _ => q.score.cmp(&p.score).then(p.dead().cmp(&q.dead())) }; if reverse { order.reverse() } else { order } }).then(p.polling().cmp(&q.polling())) });
        while self.m.items.len() < self.show.len().max(1) + 1 { self.m.add(Kind::Note, String::new(), String::new()) }
        self.m.items.truncate(self.show.len().max(1) + 1);
        if let Some(k) = keep.and_then(|k| self.show.iter().position(|i| *i == k)) { self.m.sel = k + 1 }
        self.m.sel = self.m.sel.min(self.m.items.len() - 1);
    }
    pub fn up(&mut self) { self.rep = None }
    /// A held key acts again, faster and faster, as in the other menus.
    pub fn repeat(&mut self, cfg: &mut Cfg) {
        let now = self.now();
        if let Some((k, c, at, rate)) = self.rep { if now >= at { self.act(k, c, cfg); self.rep = Some((k, c, now + rate, (rate * 0.71).max(0.05))) } }
    }
    /// The answer is `connect ADDRESS NAME` or `close`.
    pub fn key(&mut self, k: u32, c: char, cfg: &mut Cfg) -> Option<String> {
        if self.loading && !skinned() { if k == 27 { self.enter(cfg) } return None }
        if k == 0 && self.m.sel == 0 || matches!(k, 8 | 0x21 | 0x22 | 0x25..=0x28 | 0x2E) { self.rep = Some((k, c, self.now() + 0.2, 0.2 * 0.71)) } else if k == 13 || k == 27 { self.rep = None }
        self.act(k, c, cfg)
    }
    fn act(&mut self, k: u32, c: char, cfg: &mut Cfg) -> Option<String> {
        self.last_key = self.now();
        let n = self.m.items.len();
        let on = self.m.sel.checked_sub(1).and_then(|i| self.show.get(i)).copied();
        if skinned() && matches!(k, 0x26 | 0x28 | 0x21 | 0x22 | 0x23) { self.navigated = true; }
        if skinned() && (k == 0xBF || c == '/' && self.m.sel != 0) { self.search_forced = true; self.m.sel = 0; self.m.cur = self.find.chars().count(); return None }
        let mut find: Vec<char> = self.find.chars().collect();
        let text = self.m.sel == 0;
        match k {
            27 if text && !find.is_empty() => { self.find.clear(); self.m.cur = 0; if skinned() { self.reset_list() } self.sort(cfg) }
            27 => return Some("close".into()),
            0x26 => self.m.sel = self.m.sel.saturating_sub(1),
            0x28 => self.m.sel = (self.m.sel + 1).min(n - 1),
            0x21 => self.m.sel = self.m.sel.saturating_sub(10),
            0x22 => self.m.sel = (self.m.sel + 10).min(n - 1),
            0x25 if text && !find.is_empty() => self.m.cur = self.m.cur.saturating_sub(1),
            0x27 if text && !find.is_empty() => self.m.cur = (self.m.cur + 1).min(find.len()),
            0x25 | 0x27 => { let count = if skinned() { 3 } else { 4 }; self.key = (self.key + if k == 0x25 { count - 1 } else { 1 }) % count; if skinned() { self.reset_list() } self.sort(cfg) }
            0x24 => self.m.sel = 0,
            0x23 => self.m.sel = n - 1,
            13 => return on.map(|i| format!("connect {} {}", self.all[i].addr, self.all[i].name)),
            8 if text => if self.m.cur > 0 { self.m.cur -= 1; find.remove(self.m.cur); self.find = find.iter().collect(); if skinned() { self.reset_list() } self.sort(cfg) },
            0x2E if text => if self.m.cur < find.len() { find.remove(self.m.cur); self.find = find.iter().collect(); if skinned() { self.reset_list() } self.sort(cfg) },
            _ if text => if c >= ' ' && (c as u32) < 256 && find.len() < 64 { find.insert(self.m.cur, c); self.m.cur += 1; self.find = find.iter().collect(); if skinned() { self.reset_list() } self.sort(cfg) },
            0x52 => if self.now() - self.last_refresh > 2.0 { self.last_refresh = self.now(); self.ask_all(); self.call() },
            0x4D => { self.friends = !self.friends; self.sort(cfg) }
            _ => if let Some(s) = on.and_then(|i| self.all.get_mut(i)) { match c {
                'p' => if let (Some(a), true) = (s.at, self.last_key - self.last_poll > 0.5) { s.silent = false; self.last_poll = self.last_key; let _ = self.ask.send(Ask::One(a)); },
                '+' => { s.bias += 10; s.rate() }
                '-' => { s.bias -= 10; s.rate() }
                'b' => {
                    let (a, p) = s.addr.rsplit_once(':').unwrap_or((&s.addr, "4534"));
                    if let Some(i) = (1..=10).find(|i| cfg.s(&format!("BOOKMARK_{i}_ADDRESS")) == a && cfg.s(&format!("BOOKMARK_{i}_PORT")) == p) { cfg.set(&format!("BOOKMARK_{i}_ADDRESS"), ""); cfg.set(&format!("BOOKMARK_{i}_NAME"), "") }
                    else if let Some(i) = (1..=10).find(|i| cfg.s(&format!("BOOKMARK_{i}_ADDRESS")).is_empty()) { for (k, v) in [("ADDRESS", a), ("PORT", p), ("NAME", &plain(&s.name))] { cfg.set(&format!("BOOKMARK_{i}_{k}"), v) } }
                    cfg.save(); self.sort(cfg)
                }
                _ => {}
            } },
        }
        None
    }
    pub fn draw(&mut self, r: &mut Renderer, clock: f64, ts: f32, frame: u32) {
        if skinned() { return self.draw_skin(r, frame) }
        let bottom = (self.m.below - 1.0 - if self.m.below - 1.0 > self.want { ts } else { 0.0 }).max(self.want);
        self.m.below = bottom + 1.0;
        self.m.scroll(ts);
        let asp = aspect_w(r.size);
        r.text(0.0, 0.7 + 0.11 * 1.2, 0.05 * 1.2 * asp, 0.11 * 1.2, &self.m.title, 0, WHITE, None, Codes::Use);
        let k = |i: usize| if i == self.key { "0xffb2b2" } else { "0xb24c4c" };
        let head = t("network_master_servername") + &if self.friends { format!(" - {}", t("friends_enable")) } else { String::new() };
        row(r, 0.62, [0.8, 0.3, 0.3, 1.0], &format!("{}{head}", k(0)), &(k(3).to_string() + &t("network_master_score")), &(k(2).to_string() + &t("network_master_users")), &(k(1).to_string() + &t("network_master_ping")));
        let glow = 1.0 + 0.3 * (clock * 10.0).sin() as f32;
        for i in 0..self.m.items.len() {
            let (y, on) = (self.m.y(i), i == self.m.sel);
            let a = if on { 1.0 } else if y <= bottom || y >= 0.7 { continue } else { ((y - bottom) / 0.1).min((0.7 - y) / 0.1).min(1.0) };
            let c = if on { [0.8 * glow, 0.3 * glow, 0.3 * glow, 1.0] } else { [1.0, 1.0, 1.0, a] };
            let y = y * 0.6 + 0.15;
            match i {
                0 => {
                    let l = t("network_master_filter");
                    r.text(-0.9, y, 0.018 * asp, 0.05, &l, -1, c, None, Codes::Use);
                    let cur = on.then_some((if frame & 32 != 0 { 2 } else { 1 }, self.m.cur));
                    r.text((l.chars().count() + 1) as f32 * 0.018 - 0.9, y, 0.025 * asp, 0.05, &self.find.clone(), -1, c, cur, Codes::Use);
                }
                _ => match self.show.get(i - 1).map(|k| &self.all[*k]) {
                    None => row(r, y, c, &t("network_master_noserver"), "", "", ""),
                    Some(s) => {
                        let (score, mut users, mut ping) = if s.polling() { (t("network_master_polling"), String::new(), String::new()) } else if s.dead() { (t("network_master_unreachable"), String::new(), String::new()) }
                            else if s.low > OURS { (t("network_master_upgrage"), String::new(), String::new()) } else if s.high < 0 { (t("network_master_downgrage"), String::new(), String::new()) }
                            else if s.users >= s.most { (format!("{} ({}/{})", t("network_master_full"), s.users, s.most), String::new(), String::new()) }
                            else { (format!("{}{}", if s.kept { "B " } else { "" }, s.score), format!("{}/{}", s.users, s.most), "x".into()) };
                        if ping == "x" { ping = ((s.ping * 1000.0) as i32).clamp(0, 10000).to_string() } else { users.clear() }
                        row(r, y, c, &s.name, &score, &users, &ping)
                    }
                },
            }
        }
        arrows(r, self.m.y(self.m.items.len() - 1) < bottom + 0.1, self.m.y(0) > 0.7, 0.7, bottom, clock);
        self.want = -0.9;
        if self.m.sel == 0 { return }
        let mut o = String::new();
        if let Some(s) = self.m.sel.checked_sub(1).and_then(|i| self.show.get(i)).map(|k| &self.all[*k]) {
            let names = s.names.split('\n').filter(|n| !n.is_empty()).collect::<Vec<_>>().join("0xffffff, ");
            o += &format!("{} {}\n0xffffff", t("network_master_players"), if names.is_empty() { t("network_master_players_empty") } else { names });
            o += &say("network_master_serverinfo", &[&s.release, &(s.url.clone() + "0xffffff"), &s.options]);
        }
        let mut f = Field::new(r.size, -0.9, bottom * 0.6 + 0.15 - 0.05, 0.025 * asp, 0.05);
        r.write(&mut f, &o, Codes::Use);
        let a = (self.now() - self.last_key).clamp(0.0, 1.0) as f32;
        if !o.is_empty() { r.write(&mut f, "0xRESETT\n", Codes::Use) }
        f.alpha = a;
        r.write(&mut f, &t("network_master_browserhelp"), Codes::Use);
        let space = f.top - f.bottom() + f.ch;
        self.want = ((-0.85 + space - 0.15) / 0.6).clamp(-0.9, 0.25);
    }
}
/// Names, scores and what was learned since are there next time.
impl Drop for Browser { fn drop(&mut self) { if !self.all.is_empty() { self.save() } } }
fn packet(desc: u16) -> Vec<u8> { [desc, 0, 0, 0].iter().flat_map(|w| w.to_be_bytes()).collect() }
/// One line of the list in the original's columns.
fn row(r: &mut Renderer, y: f32, c: C4, name: &str, score: &str, users: &str, ping: &str) {
    let asp = r.size.1 as f32 / r.size.0 as f32 * 1.15;
    let mut f = Field::new(r.size, -0.9, y + 0.025, 0.025 * asp, 0.05).color([c[0], c[1], c[2]], c[3]);
    f.width = 1000; f.indent = 5;
    let col = |w: f32| (w / f.cw) as usize;
    let mut l = if len(name) > 0 { format!("{name}0xRESETT") } else { t("network_master_unknown") };
    if len(ping) > 0 { to(&mut l, col(1.8 - 0.45 * asp).saturating_sub(len(ping) + 3)); l += &format!("0xRESETT {ping}") }
    if len(users) > 0 { to(&mut l, col(1.8 - 0.2 * asp).saturating_sub(len(users) + 2)); l += users }
    if len(score) > 0 { to(&mut l, col(1.8).saturating_sub(len(score) + 2)); l += score }
    r.write(&mut f, &l, Codes::Use);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn competitive_browser_keeps_favourites_and_resets_search_and_sort() {
        struct Skin;
        impl Drop for Skin { fn drop(&mut self) { dress(&Default::default()); } }
        let _skin = Skin; dress(&crate::plug::pack::style(include_bytes!("../plugins/modern-ui/style.json")).unwrap());
        let mut cfg = Cfg::new();
        cfg.set("BOOKMARK_1_ADDRESS", "127.0.0.1"); cfg.set("BOOKMARK_1_PORT", "4534");
        let mut b = Browser::new(&cfg, true);
        b.all = (1..=20).map(|i| Server { addr: format!("127.0.0.{i}:4534"), name: format!("server {i}"), names: if i == 5 { "Ellis\nOther".into() } else { String::new() }, users: i, known: true, ..Default::default() }).collect();
        b.enter(&cfg);
        assert_eq!(b.show[0], 0, "favourites precede the busiest server"); assert_eq!(b.m.sel, 1);
        b.key(0x28, '\0', &mut cfg); let selected = b.show[b.m.sel-1];
        b.all[10].users = 99; b.sort(&cfg);
        assert_eq!(b.show[b.m.sel-1], selected, "discovery preserves deliberate navigation");
        b.m.off = 5.0;
        b.click(0x201, 0.71, 0.535, &mut cfg);
        assert_eq!((b.key,b.m.sel,b.m.off,b.navigated), (1,1,0.0,false));
        b.click(0x201, 0.71, 0.535, &mut cfg); assert!(b.ascending); assert_eq!(b.show[0], 0);
        b.key(0xBF, '/', &mut cfg);
        for c in "ellis".chars() { b.key(0, c, &mut cfg); }
        assert_eq!(b.show, vec![4]); assert_eq!((b.m.sel,b.m.off), (0,0.0));
        assert!(!b.point(-0.5, 0.445), "hover leaves explicit search focus intact");
        assert_eq!(b.click(0x201, -0.5, 0.445, &mut cfg), Some("connect 127.0.0.5:4534 server 5".into()));
        b.click(0x201, 0.85, 0.65, &mut cfg); assert_eq!((b.find.as_str(),b.m.cur,b.show.len()), ("",0,20));
        b.view_aspect = 0.75;
        assert_eq!(b.click(0x201, -0.8*0.75, -0.91, &mut cfg), Some("close".into()));
        assert_eq!(b.click(0x201, 0.99, 0.445, &mut cfg), None);
    }
    #[test] fn a_server_answer_is_read_and_rated() {
        let mut d = vec![];
        put_int(&mut d, 4534); put_str(&mut d, "");
        put_str(&mut d, "0xff0000Red"); put_int(&mut d, 3); put_int(&mut d, 0); put_int(&mut d, 18); put_str(&mut d, "0.2.9"); put_int(&mut d, 16); put_str(&mut d, "a\nb\nc\n"); put_str(&mut d, "o"); put_str(&mut d, "u");
        let mut r = Rd::new(&d); r.int(); r.str();
        let mut s = Server { ping: 0.2, ..Default::default() }; s.read(&mut r); s.rate();
        assert_eq!((plain(&s.name).as_str(), s.users, s.most, s.names.as_str(), s.score), ("Red", 3, 16, "a\nb\nc\n", 320));
    }
    #[test] fn a_server_with_endless_texts_is_cut_short() {
        let mut d = vec![];
        let long = "x".repeat(60000);
        put_str(&mut d, &long); for n in [3, 0, 18] { put_int(&mut d, n) } put_str(&mut d, &long); put_int(&mut d, 16); for _ in 0..3 { put_str(&mut d, &long) }
        let mut s = Server::default(); s.read(&mut Rd::new(&d));
        assert_eq!([&s.name, &s.release, &s.names, &s.options, &s.url].map(|t| t.len()), [500, 75, 5000, 240, 75]);
    }
    #[test] fn a_server_is_kept_for_the_next_time() {
        let s = Server { addr: "127.0.0.1:4534".into(), bias: 10, score: 320, missed: 1, name: "0xff0000Red\tone".into(), url: "u".into(), ..Default::default() };
        let k = Server::kept(&s.line()).unwrap();
        assert_eq!((k.at.unwrap().port(), k.bias, k.score, k.missed, k.name.as_str(), k.url.as_str(), k.polling()), (4534, 10, 320, 1, "0xff0000Red one", "u", true));
        assert!(Server::kept("x\ty").is_none());
    }
    #[test] fn servers_are_asked_until_they_answer() {
        // one that answers the third question, and one that never does
        let (a, dead) = (UdpSocket::bind("127.0.0.1:0").unwrap(), UdpSocket::bind("127.0.0.1:0").unwrap());
        let (c, p) = (Cfg::new(), a.local_addr().unwrap().port());
        std::thread::spawn(move || { let mut b = [0; 99]; let mut from = None; for _ in 0..3 { from = Some(a.recv_from(&mut b).unwrap().1) }
            let mut d = vec![]; put_int(&mut d, 4534); put_str(&mut d, ""); put_str(&mut d, "Red"); put_int(&mut d, 3);
            let w: Vec<u16> = [51, 0, d.len() as u16].into_iter().chain(d).chain([0]).collect();
            a.send_to(&w.iter().flat_map(|w| w.to_be_bytes()).collect::<Vec<_>>(), from.unwrap()).unwrap(); });
        let mut b = Browser::new(&c, true);
        b.give("127.0.0.1", p); b.give("127.0.0.1", dead.local_addr().unwrap().port()); b.enter(&c);
        while b.now() < 2.3 { b.poll(&c); std::thread::sleep(Duration::from_millis(5)) }
        assert!(b.all[0].known && b.all[0].name == "Red" && b.all[0].ping < 0.2 && b.all[1].dead(), "{} {} {}", b.all[0].name, b.all[0].ping, b.all[1].silent);
    }
    #[test] fn typing_filters_the_list() {
        let mut c = Cfg::new(); let mut b = Browser::new(&c, true);
        for i in [1, 2, 2] { b.give(&format!("127.0.0.{i}"), 1 + i) }
        b.enter(&c);
        assert_eq!(b.show.len(), 2);
        b.m.sel = 0;
        for k in ".2:".chars() { b.key(k as u32, k, &mut c); }
        assert_eq!(b.show.len(), 1);
        b.key(0x28, '\0', &mut c);
        assert_eq!(b.key(13, '\0', &mut c), Some("connect 127.0.0.2:3 127.0.0.2:3".into()));
    }
}
