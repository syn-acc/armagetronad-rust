#![cfg_attr(not(test), windows_subsystem = "windows")]
mod native_font;
mod arena; mod audio; mod binds; mod browser; mod camera; mod cfg; mod gl; mod hud; mod local; mod login; mod map; mod math; mod menu; mod net; mod plug; mod render; mod scene; mod settings; mod sim; mod tex; mod text; mod win; mod wire;
use audio::Kind as Snd;
use browser::Browser;
use camera::*;
use cfg::*;
use hud::*;
use local::{Local, Say};
use math::*;
use menu::*;
use net::{Client, Phase};
use plug::app::plug_draw;
use render::*;
use scene::*;
use sim::*;
use std::time::Instant;
use win::In;

enum Game { L(Box<Local>), N(Box<Client>) }
impl Game {
    fn world(&self) -> &World { match self { Game::L(l) => &l.world, Game::N(c) => &c.world } }
    fn world_mut(&mut self) -> &mut World { match self { Game::L(l) => &mut l.world, Game::N(c) => &mut c.world } }
    fn now(&self) -> f64 { match self { Game::L(l) => l.clock, Game::N(c) => c.now() } }
    fn me(&self) -> Option<usize> { match self { Game::L(_) => Some(local::ME), Game::N(c) => c.mine() } }
    fn say(&mut self) -> Vec<Say> { std::mem::take(match self { Game::L(l) => &mut l.out, Game::N(c) => &mut c.out }) }
    /// Who plays, for the score table and the gauges.
    fn rows(&self) -> (Vec<Row>, Vec<TeamRow>) {
        let part = |c: [u16; 3]| c.map(|x| (x as f32 / 15.0).min(1.0));
        let (mut r, t): (Vec<Row>, Vec<TeamRow>) = match self {
            Game::L(l) => (l.players.iter().enumerate().map(|(i, p)| Row { id: i as u16 + 1, name: p.name.clone(), color: part(p.color), alive: l.world.cyc[i].alive, score: p.score, ping: 0.0, team: p.team, chat: false, active: true, me: i == local::ME }).collect(),
                l.teams.iter().map(|t| TeamRow { id: t.id, name: t.name.clone(), color: part(t.color), score: t.score }).collect()),
            Game::N(c) => (c.players.iter().map(|(id, p)| Row { id: *id, name: p.name.clone(), color: part(p.rgb), alive: c.world.cyc.iter().any(|q| q.player == *id && q.alive), score: p.score, ping: p.ping, team: p.team, chat: p.chat, active: !p.gone, me: *id == c.my_player }).collect(),
                c.teams.iter().map(|(id, t)| TeamRow { id: *id, name: t.name.clone(), color: part(t.rgb), score: t.score }).collect()),
        };
        r.sort_by_key(|r| -r.score);
        (r, t)
    }
}

struct App {
    /// a server's question for a password, while its menu is open; and the polls in the open vote menu
    /// the menus a game was started from
    back: Vec<Menu>,
    login: Option<login::Request>, polls: Vec<u16>, grabbed: bool,
    notice: Option<(String, f64)>,
    cfg: Cfg, game: Option<Game>, ui: Ui, browser: Option<Browser>, con: Console, title: Option<Option<f64>>, clock: f64,
    plug: plug::Plugins, plug_at: plug::app::Track,
    cam: Option<Cam>, rims: Rims, bodies: Vec<Body>, ids: Vec<u16>, bangs: Vec<Bang>, seen: Vec<f64>, watch: u16, watched: f64, round: (u32, f64), fastest: (f64, String), rows: (Vec<Row>, Vec<TeamRow>),
    /// the brake key is down; the window is not the one in front
    held: bool, away: bool,
    scores: bool, hands: [i8; 13], paused: bool, dark: f32, auto: bool, eat: bool, quit: bool, shot: bool, rng: Rng, frames: (u32, f64), fps: u32, size: (i32, i32), window: bool, full: bool, history: Vec<String>, past: usize, tab: usize, tab_for: String,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |n: &str| args.iter().position(|a| a == n);
    if let (Some(0), [_, a, t, ..]) = (flag("--nettest"), &args[..]) { return nettest(a, t.parse().unwrap_or(20.0)) }
    if let (Some(0), [_, p, ..]) = (flag("--plugin-check"), &args[..]) { let r = plug::check(p); println!("{}", r.as_ref().map_or_else(|e| e.as_str(), |_| "ok")); std::process::exit(r.is_err() as i32) }
    // an option we do not know must never open a window
    if let Some(o) = args.iter().find(|a| a.starts_with('-') && !["--shot", "--menu", "--bench", "--script", "--size", "--trace"].contains(&a.as_str())) { return println!("unknown option {o}") }
    let shot = flag("--shot").map(|i| (args.get(i + 1).cloned().unwrap_or("shot.bmp".into()), args.get(i + 2).and_then(|s| s.parse::<f64>().ok()).unwrap_or(6.0)));
    let used = |i: usize| flag("--shot").is_some_and(|s| i == s + 1 || i == s + 2) || ["--script", "--size", "--bench", "--trace"].iter().any(|f| flag(f).is_some_and(|s| i == s + 1));
    let server = args.iter().enumerate().find(|(i, a)| !a.starts_with("--") && !used(*i)).map(|x| x.1.clone());
    let after = |n: &str| flag(n).and_then(|i| args.get(i + 1));
    if let Err(e) = run(server, shot.clone(), flag("--menu").is_some(), after("--bench"), after("--script"), after("--size"), after("--trace")) {
        if shot.is_some() { println!("{e}") } else { win::alert(&e) }
    }
}
fn pair(s: &str) -> Option<(i32, i32)> { if s=="desktop" { return Some(unsafe {(win::GetSystemMetrics(0),win::GetSystemMetrics(1))}) } let (w, h) = s.split_once('x')?; Some((w.trim().parse().ok()?, h.trim().parse().ok()?)) }

fn run(server: Option<String>, shot: Option<(String, f64)>, menu: bool, bench: Option<&String>, script: Option<&String>, size: Option<&String>, trace: Option<&String>) -> Result<(), String> {
    let test = shot.is_some();
    let cfg = Cfg::load();
    let size = size.and_then(|s| pair(s)).or(if test { None } else { pair(cfg.s("WINDOW_SIZE")) }).unwrap_or((1280, 720));
    let mut w = win::Window::open("Armagetron Advanced", size.0, size.1, !test)?;
    let mut r = Renderer::new()?;
    let mut b = bench.map(|f| Bench::new(f, &cfg));
    let mut traced = 0.0;
    let mut trace = trace.and_then(|p| std::fs::File::create(p).ok()).map(std::io::BufWriter::new);
    if !test { if b.is_none() { audio::start() } if cfg.b("FULLSCREEN") { w.fullscreen() } }
    let mut a = App {
        back: vec![], plug: plug::Plugins::new(&cfg), plug_at: Default::default(), login: None, polls: vec![], grabbed: false, notice: None, cfg, game: None, ui: Ui::default(), browser: None, con: Console::default(), title: Some(None), clock: 0.0,
        cam: None, rims: Rims::default(), bodies: vec![], ids: vec![], bangs: vec![], seen: vec![], watch: 0, watched: 0.0, round: (0, 0.0), fastest: (0.0, String::new()), rows: (vec![], vec![]),
        held: false, away: false, scores: false, hands: [0; 13], paused: false, dark: 0.0, auto: test && script.is_none(), eat: false, quit: false, shot: false, rng: Rng::new(), frames: (0, 0.0), fps: 60, size: (16, 9), window: true, full: false, history: vec![], past: 0, tab: 0, tab_for: String::new(),
    };
    a.ui.enter("main", &mut a.cfg);
    if let Some(s) = server { a.title = None; a.join(&s, &s) } else if test && !menu { a.title = None; a.ride() }
    // tests press keys on the hidden window: "0.5 k40;0.8 thello"
    let mut keys: Vec<(f64, String)> = script.map_or(vec![], |s| s.split(';').filter_map(|k| k.split_once(' ')).filter_map(|(t, k)| Some((t.parse().ok()?, k.to_string()))).collect());
    let (mut last, start, mut frames) = (Instant::now(), Instant::now(), 0u32);
    let mut due = Instant::now();
    loop {
        // a frame limit waits before the keys are read, so that it does not make them slower (0: no limit)
        let most = a.cfg.f("MAX_FPS");
        if (!test || trace.is_some()) && most >= 1.0 {
            let gap = std::time::Duration::from_secs_f64(1.0 / most as f64);
            due = (due + gap).max(Instant::now() - gap);
            loop { let left = due.saturating_duration_since(Instant::now()); if left.is_zero() { break } match left.checked_sub(std::time::Duration::from_micros(700)) { Some(d) if d.as_micros() > 200 => std::thread::sleep(d), _ => std::hint::spin_loop() } }
        }
        while keys.first().is_some_and(|k| a.clock >= k.0) { let k = keys.remove(0); if let Some(p) = k.1.strip_prefix('=') { let px = a.draw(&mut r, size.0, size.1, true, 1.0 / 60.0); write_bmp(p, size.0, size.1, &px).map_err(|e| e.to_string())? } else { if let Some(b) = &mut b { b.say(&format!("key {:.1}", ms())) } if let Some(t) = &mut trace { let _ = std::io::Write::write_all(t, format!("K {:.5}\n", ms() / 1000.0).as_bytes()); } w.post(&k.1) } }
        for i in w.pump() { if !test || script.is_some() { a.input(i) } }
        a.eat = false; // the unwanted character always comes along with its key
        if a.window { a.window = false; gl::vsync(!test && a.cfg.i("ARMAGETRON_VSYNC") < 2); if !test { if a.cfg.b("FULLSCREEN") != w.is_full() { w.fullscreen() } if let Some(s) = pair(a.cfg.s("WINDOW_SIZE")) { if a.full { w.resize(s.0, s.1) } } a.full = false } }
        let real = last.elapsed().as_secs_f64();
        last = Instant::now();
        // pictures of a local ride are made with fixed steps, so they do not depend on the machine
        let dt = if test && !matches!(a.game, Some(Game::N(_))) && a.browser.is_none() { 1.0 / 60.0 } else { real.min(0.2) };
        a.update(dt);
        a.plugins(dt);
        if !test { let g = a.cfg.b("MOUSE_GRAB"); if g || a.grabbed { a.grabbed = g; w.hold(g) } }
        if a.quit { break }
        let (ww, hh) = if test { size } else { w.size() };
        frames += 1;
        if ww < 8 || hh < 8 { std::thread::sleep(std::time::Duration::from_millis(30)); continue }
        let done = shot.as_ref().is_some_and(|s| a.clock >= s.1);
        let grab = std::mem::take(&mut a.shot);
        let px = a.draw(&mut r, ww, hh, done || grab, dt);
        if grab && !done { a.keep(ww, hh, &px) }
        if let (Some(t), Some(Game::N(c))) = (&mut trace, &a.game) { if a.clock > traced + 0.005 { traced = a.clock; c.trace(t) } }
        if let Some(b) = &mut b { if b.waits() { r.wait() } if b.frame(a.turns(), &w) { break } }
        if done {
            write_bmp(&shot.unwrap().0, ww, hh, &px).map_err(|e| e.to_string())?;
            println!("{frames} frames in {:.2}s, {:.0} per second", start.elapsed().as_secs_f32(), frames as f32 / start.elapsed().as_secs_f32());
            if let Some(cam)=&a.cam { println!("capture camera mode={} fov={}",cam.mode,cam.fov); }
            println!("capture native-font={}",crate::native_font::enabled());
            println!("capture preferences fps={} floor={} floor-filter={} bike={}",a.cfg.i("MAX_FPS"),a.cfg.i("FLOOR_DETAIL"),a.cfg.i("TEXTURE_MODE_0"),a.cfg.i("TEXTURE_MODE_2"));
            println!("capture screen {} scores={}", if a.browser.is_some() { "browser" } else { a.ui.stack.last().map_or("game", |m| m.id.as_str()) }, a.scores);
            for p in a.plug.all.iter().filter(|p| p.on) {
                // Report state, never script errors, settings or account data.
                let state = if p.running { "running" } else { match p.why.as_str() {
                    "it took more than half a millisecond a frame" => "frame-budget",
                    "it ran for too long" => "call-budget",
                    "it used more than 32 MB of memory" => "memory-budget",
                    _ => "unavailable",
                } };
                println!("capture plugin {} {state}", p.host.info.id);
                if !p.failed_hook.is_empty() { println!("capture failed hook {}", p.failed_hook); }
            }
            if let Some(g) = &a.game { if let Some(c) = g.me().and_then(|i| g.world().cyc.get(i)) { println!("turns {} heading {:?} braking {} alive {} binds {}", c.turns - 1, (c.dir.x as i32, c.dir.y as i32), c.braking, c.alive, a.cfg.binds.len()) } }
            if let Some(Game::N(c)) = &mut a.game { println!("{:?} {:?}", c.phase, c.stats); c.quit() }
            break;
        }
        if !test {
            if a.cfg.i("SWAP_MODE") == 2 { r.wait() }
            unsafe { win::SwapBuffers(w.dc); }
            // wait for the picture instead of preparing several in advance: a key shows its effect sooner
            if a.cfg.i("ARMAGETRON_VSYNC") < 2 { r.wait() } else { std::thread::yield_now() }
        }
        // a traced ride runs as fast as it can, like a real one
        else if dt != 1.0 / 60.0 && trace.is_none() { std::thread::sleep(std::time::Duration::from_millis(8)) }
    }
    a.plug.save_all(); a.plug.quit();
    native_font::install("",None);
    if !test { if a.grabbed { w.hold(false) } a.cfg.save() }
    Ok(())
}
/// `--bench file`: times on the clock on the wall, to compare with other clients measured the same way.
struct Bench { to: std::fs::File, first: bool, arena: f64, last: f64, next: f64, press: f64, old: i32, left: bool, keys: [u16; 2], each: Vec<f64>, waits: Vec<f64> }
fn ms() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0) }
impl Bench {
    fn new(f: &String, cfg: &Cfg) -> Bench { let k = |a: &str| cfg.binds.iter().find(|b| b.1 == a).map_or(0, |b| b.0); Bench { keys: [k("CYCLE_TURN_LEFT"), k("CYCLE_TURN_RIGHT")], to: std::fs::File::create(f).expect("the bench file"), first: true, arena: 0.0, last: 0.0, next: 0.0, press: 0.0, old: 0, left: false, each: vec![], waits: vec![] } }
    fn say(&mut self, l: &str) { use std::io::Write; let _ = writeln!(self.to, "{l}"); }
    /// Pictures are counted for three seconds as in play. Everything else is timed until the card has finished the picture.
    /// The bike turns all the time, so that it stays where it is safe; only the later turns are timed.
    fn waits(&self) -> bool { self.arena == 0.0 || ms() - self.arena > 7400.0 }
    /// After each finished picture: turns taken so far, -1 without a cycle, -2 when dead. True at the end.
    fn frame(&mut self, turns: i32, w: &win::Window) -> bool {
        let t = ms();
        if self.first { self.first = false; self.say(&format!("first {t:.1}")) }
        if self.arena == 0.0 { if turns >= 0 { self.arena = t; self.last = t; self.next = t + 4300.0; self.say(&format!("arena {t:.1}")) } return false }
        if self.press > 0.0 && turns > self.old { if self.press - self.arena > 7450.0 { self.waits.push(t - self.press) } self.press = 0.0 }
        if t - self.press > 100.0 { self.press = 0.0 }
        if t - self.arena > 4300.0 && !self.waits() { self.each.push(t - self.last) }
        self.last = t;
        if t - self.arena > 10500.0 {
            self.each.sort_by(f64::total_cmp); self.waits.sort_by(f64::total_cmp);
            let (e, n, k) = (self.each.clone(), self.each.len(), self.waits.clone());
            self.say(&format!("frames {n} fps {:.0} middle {:.3} p99 {:.3} worst {:.3}", n as f64 * 1000.0 / e.iter().sum::<f64>(), e[n / 2], e[n * 99 / 100], e[n - 1]));
            if !k.is_empty() { self.say(&format!("keys {} middle {:.3} worst {:.3}", k.len(), k[k.len() / 2], k[k.len() - 1])) }
            self.say("end");
            return true;
        }
        if t > self.next && turns >= 0 {
            self.next = t + 150.0; self.old = turns;
            let k = self.keys[self.left as usize];
            self.left = !self.left; self.press = ms();
            w.post(&format!("d{k}")); w.post(&format!("u{k}"));
        }
        false
    }
}
fn write_bmp(p: &str, w: i32, h: i32, px: &[u8]) -> std::io::Result<()> {
    let row = (w as usize * 3).div_ceil(4) * 4;
    let mut o = vec![b'B', b'M'];
    o.extend((54 + row * h as usize).to_le_bytes()[..4].iter()); o.extend([0; 4]); o.extend(54u32.to_le_bytes()); o.extend(40u32.to_le_bytes());
    o.extend(w.to_le_bytes()); o.extend(h.to_le_bytes()); o.extend([1, 0, 24, 0]); o.extend([0; 24]);
    for l in px.chunks(w as usize * 3) { let s = o.len(); for c in l.chunks(3) { o.extend([c[2], c[1], c[0]]) } o.resize(s + row, 0) }
    std::fs::write(p, o)
}

impl App {
    fn fresh(&mut self) {
        self.login = None; self.polls.clear(); self.cfg.drop(".PASS");
        self.cam = None; self.bodies.clear(); self.bangs.clear(); self.seen.clear(); self.rims = Rims::default(); self.watch = 0; self.round = (0, 0.0);
        self.fastest = (0.0, String::new()); self.scores = false; self.paused = false; self.dark = 0.0; self.hands = [0; 13]; self.browser = None; self.ui.close();
    }
    fn extra() -> String { std::fs::read_to_string(std::env::current_exe().unwrap_or_default().with_file_name("settings.cfg")).unwrap_or_default() }
    fn ride(&mut self) { let l = Local::new(&mut self.cfg, &Self::extra()); if self.game.is_none() { self.back = std::mem::take(&mut self.ui.stack) } self.fresh(); self.game = Some(Game::L(Box::new(l))); self.mode() }
    fn mode(&mut self) { self.ui.game = self.game.is_some(); self.ui.net = matches!(self.game, Some(Game::N(_))) }
    fn join(&mut self, addr: &str, called: &str) {
        let name = self.cfg.s("PLAYER_1").to_string();
        self.con.print(&say("network_connecting_to_server", &[called]), self.clock);
        match Client::connect(addr, &name, self.cfg.color()) {
            Ok(mut c) => { self.back = std::mem::take(&mut self.ui.stack); self.fresh(); c.my = net::Mine::read(&self.cfg); self.game = Some(Game::N(Box::new(c))); self.con.print(&t("network_login_process"), self.clock); self.mode() }
            Err(e) => self.message(t("network_message_timeout_title"), e, 20.0),
        }
    }
    /// The original's full-screen messages about a connection.
    fn lost(&mut self, w: net::Why, s: &str) {
        let k = match w { net::Why::Timeout => "timeout", net::Why::Denied => "denied", net::Why::Late => "lateto", net::Why::Lost => "lostconn", net::Why::Ended => "abortconn" };
        match w { net::Why::Timeout => self.con.print(&t("network_login_failed_timeout"), self.clock), net::Why::Denied => for k in ["network_login_denial", "network_login_failed"] { self.con.print(&t(k), self.clock) }, _ => {} }
        self.leave();
        let mut m = t(&format!("network_message_{k}_inter{}", if w == net::Why::Denied && !s.is_empty() { "2" } else { "" }));
        if !s.is_empty() { m += &format!("\n\n{}\n{s}", t("network_kill_preface")) }
        self.message(t(&format!("network_message_{k}_title")), m, 20.0)
    }
    fn message(&mut self, title: String, text: String, secs: f64) { self.notice = Some((format!("{text}\n"), self.clock + secs)); self.ui.page = Some(Page { title, text, from: 0 }) }
    fn leave(&mut self) {
        if let Some(Game::N(c)) = &mut self.game { c.quit() }
        self.game = None; self.notice = None; self.fresh(); self.mode(); audio::silence();
        // back to the menu it was started from
        self.ui.stack = std::mem::take(&mut self.back);
        if self.ui.stack.is_empty() { self.ui.enter("main", &mut self.cfg) }
    }
    /// A menu entry was chosen.
    fn act(&mut self, a: &str) {
        match a.split_once(':').unwrap_or((a, "")) {
            ("start", _) => self.ride(),
            ("reset", _) => { if let Some(Game::L(l)) = &mut self.game { l.reset() } self.ui.close() }
            ("leave", _) => self.leave(),
            ("quit", _) => self.quit = true,
            ("internet", _) => self.browser = Some(Browser::new(&self.cfg, false)),
            ("lan", _) => self.browser = Some(Browser::new(&self.cfg, true)),
            ("connect", i) => { let (a, p) = (self.cfg.s(&format!("BOOKMARK_{i}_ADDRESS")).trim().to_string(), self.cfg.i(&format!("BOOKMARK_{i}_PORT"))); if !a.is_empty() { self.cfg.save(); let n = self.cfg.s(&format!("BOOKMARK_{i}_NAME")).to_string(); let a = if a.contains(':') { a } else { format!("{a}:{}", if p > 0 { p } else { 4534 }) }; self.join(&a, if i == "0" || n.is_empty() { a.split(':').next().unwrap_or(&a) } else { &n }) } }
            ("save", _) => { self.cfg.save(); self.ui.stack.pop(); }
            ("load", _) => { self.cfg = Cfg::load(); self.window = true }
            ("defaults", _) => { let d = Cfg::new(); for k in ["SPARKS", "EXPLOSION", "SKY_WOBBLE", "LOWER_SKY", "UPPER_SKY", "HIGH_RIM", "FLOOR_DETAIL", "TEXTURE_MODE_0", "TEXTURE_MODE_1", "TEXTURE_MODE_2", "TEXTURE_MODE_3", "INFINITY_PLANE", "SHOW_FPS"] { self.cfg.set(k, d.s(k)) } }
            ("apply", _) => { self.cfg.apply_display_draft(); self.cfg.save(); self.window = true; self.full = true }
            ("about", _) => {
                let dir = std::env::current_exe().unwrap_or_default().with_file_name("user.cfg");
                let text = format!("{}\n0xff8888Location of user.cfg:0xRESETT\n   {}\n{}", say("version_info_version", &["0.2.9-r"]), dir.display(), t("version_info_misc_stuff"));
                self.ui.page = Some(Page { title: t("version_info_title"), text, from: 0 })
            }
            ("team", "") => if let Some(g) = &self.game {
                let me = self.rows.0.iter().find(|r| r.me);
                let mine = me.map_or(0, |r| r.team);
                let online = matches!(g, Game::N(_));
                let human = |id: u16| match g { Game::N(c) => c.players.values().any(|p| p.team == id && !p.ai), _ => false };
                let mut m = Menu::new("team", say("team_menu_player_title", &[self.cfg.s("PLAYER_1")]));
                let own = self.rows.1.iter().find(|q| q.id == mine).map_or(t("team_empty"), |q| text::tinted(&q.name, q.color));
                for k in ["team_menu_info_current_team", "team_menu_info_next_team"] { m.add(Kind::Note, say(k, &[&own]), String::new()) }
                m.add(Kind::Note, String::new(), String::new());
                let friends = match g { Game::N(c) => c.players.values().filter(|p| p.team == mine && !p.ai).count(), _ => 1 };
                if online && (mine == 0 || friends > 1) { m.add(Kind::Do("newteam".into()), t("team_menu_create"), t("team_menu_create_help")) }
                for open in [true, false] { for q in &self.rows.1 { if q.id != mine && human(q.id) == open {
                    m.add(Kind::Do(format!("join:{}", q.id)), if open { String::new() } else { "0x808080".into() } + &say("team_menu_join", &[&text::tinted(&q.name, q.color)]), t("team_menu_join_help"))
                } } }
                if online && !self.cfg.b("SPECTATOR_MODE_1") { m.add(Kind::Do("spectate".into()), t("team_menu_spectate"), t("team_menu_spectate_help")) }
                m.add(Kind::Exit, t("menuitem_exit_text"), t("menuitem_exit_help"));
                m.sel = m.items.iter().position(|i| !matches!(i.kind, Kind::Note)).unwrap_or(0);
                self.ui.push(m)
            },
            ("newteam", _) => { self.spectate(false); if let Some(Game::N(c)) = &mut self.game { c.team(None) } self.ui.close() }
            ("join", i) => { self.spectate(false); if let (Some(Game::N(c)), Ok(i)) = (&mut self.game, i.parse()) { c.team(Some(i)) } self.ui.close() }
            ("spectate", _) => { self.spectate(true); self.ui.close() }
            ("login", _) => self.log_in(true),
            ("plugins" | "plug", _) => self.plug_act(a),
            ("nologin", _) => self.log_in(false),
            ("auth", _) => { if let Some(Game::N(c)) = &mut self.game { c.identify(true) } self.ui.close(); self.con.print(&t("player_authenticate_action"), self.clock) }
            ("vote", _) => self.vote(),
            ("mute", _) | ("kick", "") => if let Some(Game::N(c)) = &self.game {
                let mute = a == "mute";
                let mut m = Menu::new(a, t(if mute { "player_police_silence_text" } else { "player_police_kick_text" }));
                for (id, p) in c.players.iter().filter(|p| !p.1.ai) {
                    if mute {
                        let k = format!(".MUTE_{id}");
                        self.cfg.set(&k, if c.muted.contains(id) { "1" } else { "0" });
                        m.add(Kind::Toggle(k), say("ignore_player_text", &[&text::tinted(&p.name, p.rgb.map(|x| (x as f32 / 15.0).min(1.0)))]), t("ignore_player_help"))
                    } else { m.add(Kind::Do(format!("kick:{id}")), say("kick_player_text", &[&text::plain(&p.name)]), t("kick_player_help")) }
                }
                m.add(Kind::Exit, t("menuitem_exit_text"), t("menuitem_exit_help"));
                self.ui.push(m)
            },
            ("kick", i) => { if let (Some(Game::N(c)), Ok(i)) = (&mut self.game, i.parse()) { c.kick(i) } self.ui.stack.pop(); }
            ("say", _) => { let s = self.cfg.s(".LINE").to_string(); self.speak(&s) }
            ("con", _) => { let s = self.cfg.s(".LINE").to_string(); self.command(&s) }
            _ => {}
        }
        if self.game.is_none() && !self.ui.open() { self.ui.enter("main", &mut self.cfg) }
    }
    /// The in-game menu, without what this server cannot do.
    fn main_menu(&mut self) {
        self.ui.enter("main", &mut self.cfg);
        let (can, polls) = match &mut self.game { Some(Game::N(c)) => (c.can_log_in(), !c.polls().is_empty()), _ => (false, false) };
        if let Some(m) = self.ui.stack.last_mut() { m.items.retain(|i| match &i.kind { Kind::Do(a) => (a != "auth" || can) && (a != "vote" || polls), _ => true }) }
    }
    /// The server wants a password: one we were told to keep, or the original's login menu.
    fn asked(&mut self, q: login::Request) {
        let Some(Game::N(c)) = &mut self.game else { return };
        if !q.known() { self.con.print("INTERNAL ERROR: Unknown password scrambling method requested.", self.clock); return c.answer(&q, &[0; 16], &q.user, true, false) }
        if !q.failed { if let Some(h) = self.cfg.kept(&q) { return c.answer(&q, &h, &q.user, false, true) } }
        self.cfg.keep(&q, &q.user, None);
        self.cfg.set(".USER", &q.user); self.cfg.set(".PASS", "");
        let mut m = Menu::new("login", q.message.clone());
        m.add(Kind::Do("nologin".into()), t("login_cancel"), t("login_cancel_help"));
        let way = [("-1", "login_storepw_dont"), ("0", "login_storepw_mem"), ("1", "login_storepw_disk")].map(|(v, k)| (v.to_string(), t(&format!("{k}_text")), t(&format!("{k}_help")))).to_vec();
        m.add(Kind::Pick("PASSWORD_STORAGE".into(), way), t("login_storepw_text"), t("login_storepw_help"));
        m.add(Kind::Text(".USER".into(), 1000, false), t("login_username"), t("login_username_help"));
        m.add(Kind::Text(".PASS".into(), 1000, false), t("login_password_title"), t("login_password_help"));
        // our own account only needs its password
        m.sel = if !q.user.is_empty() && self.cfg.s("USER_1").starts_with(&format!("{}@", q.user)) { 3 } else { 2 };
        self.hands = [0; 13]; self.scores = false; self.eat = false;
        self.ui.push(m);
        self.login = Some(q);
    }
    fn log_in(&mut self, yes: bool) {
        let (user, pw) = (self.cfg.drop(".USER"), self.cfg.drop(".PASS"));
        self.ui.stack.retain(|m| m.id != "login");
        let (Some(q), Some(Game::N(c))) = (self.login.take(), &mut self.game) else { return };
        if !yes { return c.answer(&q, &[0; 16], &user, true, false) }
        let h = q.hash(&user, &pw);
        self.cfg.keep(&q, &user, Some(h));
        c.answer(&q, &h, &user, false, false);
        if self.cfg.i("PASSWORD_STORAGE") > 0 { self.cfg.save() }
    }
    fn vote(&mut self) {
        let Some(Game::N(c)) = &mut self.game else { return };
        if c.polls().is_empty() { return }
        let mut m = Menu::new("vote", t("voting_menu_text"));
        self.polls.clear();
        for v in &c.votes {
            let k = format!(".VOTE_{}", v.id);
            self.cfg.set(&k, "1"); self.polls.push(v.id);
            let way = ["vote_reject", "vote_dont_mind", "vote_approve"].iter().enumerate().map(|(i, w)| (i.to_string(), t(w), t(&format!("{w}_help")))).collect();
            m.add(Kind::Pick(k, way), v.text.clone(), say("vote_details_help", &[&v.more]))
        }
        m.add(Kind::Exit, t("menuitem_exit_text"), t("menuitem_exit_help"));
        self.ui.push(m)
    }
    /// What a menu decided counts once it is closed, however that happened.
    fn settle(&mut self) {
        let open = |u: &Ui, id: &str| u.stack.iter().any(|m| m.id == id);
        if self.login.is_some() && !open(&self.ui, "login") { self.log_in(false) }
        let Some(Game::N(c)) = &mut self.game else { return };
        if !self.polls.is_empty() {
            if let Some(m) = self.ui.stack.iter_mut().find(|m| m.id == "vote") {
                // the server may reword or decide a poll meanwhile
                for v in &c.votes { let k = format!(".VOTE_{}", v.id); for i in &mut m.items { if matches!(&i.kind, Kind::Pick(q, _) if *q == k) { i.text = v.text.clone(); i.help = say("vote_details_help", &[&v.more]) } } }
            } else { for id in std::mem::take(&mut self.polls) { let w = self.cfg.drop(&format!(".VOTE_{id}")); if w == "0" || w == "2" { c.vote(id, w == "2") } } }
        }
        let (ask, ended) = (c.ask.take(), std::mem::take(&mut c.ended));
        // a second question while the menu is open goes unanswered, as in the original
        if let Some(q) = ask { if self.login.is_none() { self.asked(q) } }
        else if ended && !self.ui.open() { self.vote() }
    }
    fn speak(&mut self, s: &str) {
        if s.trim().is_empty() { return }
        self.history.retain(|h| h != s); self.history.push(s.into());
        match &mut self.game { Some(Game::N(c)) => c.chat(s), Some(Game::L(l)) => { let r = &l.players[local::ME]; let n = text::tinted(&r.name, r.color.map(|x| x as f32 / 15.0)); l.out.push(Say::Con(format!("{n}0xffff7f: {s}"))) } _ => {} }
    }
    fn command(&mut self, s: &str) {
        self.con.print(&format!("0x7f7fff > {s}"), self.clock);
        let (k, v) = s.trim().split_once(' ').unwrap_or((s.trim(), ""));
        let k = k.to_uppercase();
        if k.is_empty() { return }
        if k == "SAY" { return self.speak(v) }
        if k == "QUIT" || k == "EXIT" { self.quit = true; return }
        if !self.cfg.has(&k) { self.con.print(&format!("Unknown command {k}."), self.clock); return }
        if v.is_empty() { let v = self.cfg.s(&k).to_string(); self.con.print(&format!("{k} is currently set to {v}."), self.clock) }
        else { let old = self.cfg.s(&k).to_string(); self.set(&k, v); self.con.print(&format!("{k} changed from {old} to {v}."), self.clock) }
    }
    fn set(&mut self, k: &str, v: &str) { self.cfg.set(k, v); if k == "FULLSCREEN" || k == "ARMAGETRON_VSYNC" { self.window = true } }
    fn spectate(&mut self, on: bool) {
        if self.cfg.b("SPECTATOR_MODE_1") == on { return }
        self.set("SPECTATOR_MODE_1", if on { "1" } else { "0" });
        let s = say(if on { "player_toggle_spectator_on" } else { "player_toggle_spectator_off" }, &[self.cfg.s("PLAYER_1")]);
        self.con.print(&s, self.clock);
    }
    /// Lets go of every key held for the cycle and the camera (su_ClearKeys).
    fn let_go(&mut self) { self.hands = [0; 13]; if std::mem::take(&mut self.held) { self.brake(false) } }
    fn line(&mut self, id: &str, label: &str, text: &str) {
        // the key that opens the line also sends a character; it is dropped
        self.eat = true; self.past = 0; self.let_go();
        let most = match &self.game { _ if id != "say" => 400, Some(g) => (g.world().set.chat_len.clamp(25, 1000) - 1) as usize, None => 79 };
        let m = Menu::line(id, label.into(), text, &mut self.cfg, most);
        self.ui.push(m)
    }

    fn input(&mut self, i: In) {
        // a key's character follows right behind it; what an earlier key left to drop is over
        if let (In::Char(_) | In::Key(_, _, true), true) = (&i, std::mem::take(&mut self.eat)) { if matches!(i, In::Char(_)) { return } }
        if matches!(i, In::Key(..)) { self.away = false }
        match i {
            In::Close => self.quit = true,
            // the original's way out, from anywhere
            In::Key(27, _, true) if win::shift() => self.quit = true,
            In::Mouse(x, y) => { self.plug_at.mouse = (x, y); if self.ui.held { if let Out::Set(k) = self.ui.slide(x, &mut self.cfg) { self.changed(&k) } } else if let Some(b) = &mut self.browser { if b.point(x, y) { audio::menu(0) } } else { let n = self.ui.at(); self.ui.point(x, y, &self.cfg); if n != self.ui.at() { audio::menu(0) } } }
            In::Key(0, 0x201, down) if self.browser.is_none() && (!down && self.ui.held || down && self.ui.open() && self.ui.grab.is_none() && self.ui.grips(self.plug_at.mouse.0, self.plug_at.mouse.1)) => { self.ui.held = down; if down { if let Out::Set(k) = self.ui.slide(self.plug_at.mouse.0, &mut self.cfg) { self.changed(&k) } } }
            // on the way into a server it stops the attempt
            In::Key(27, _, true) if matches!(&self.game, Some(Game::N(c)) if !c.seen()) => { self.con.print(&t("network_login_failed_abort"), self.clock); self.leave() }
            In::Focus => self.away = false,
            In::Blur => { self.away = true; self.let_go(); self.ui.up(); if let Some(b) = &mut self.browser { b.up() } }
            In::Key(_, _, true) if self.title == Some(None) => { self.title = Some(Some(self.clock)); self.eat = true }
            In::Char(c) => if self.ui.open() && !c.is_control() { self.menu_key(0, c, 0) },
            In::Key(0, code @ 0x201..=0x205, down) if self.browser.is_some() && menu::skinned() => {
                if down { let result = self.browser.as_mut().unwrap().click(code, self.plug_at.mouse.0, self.plug_at.mouse.1, &mut self.cfg); if let Some(a) = result { self.browser_action(&a) } }
                if let Some(b) = &mut self.browser { b.up() }
            }
            In::Key(0, code @ 0x201..=0x205, down) if self.ui.open() && self.ui.grab.is_none() && menu::dressed().mouse => { let k = if self.browser.is_some() { [13, 0, 27, 0x26, 0x28][code as usize - 0x201] } else { self.ui.click(code, self.plug_at.mouse.0, self.plug_at.mouse.1) }; if down && k != 0 { self.menu_key(k, '\0', 0) } self.ui.up(); if let Some(b) = &mut self.browser { b.up() } }
            // the letter that follows is what counts; the key alone would be taken for Enter
            In::Key(32, _, true) if self.ui.open() && self.browser.is_none() && self.ui.writes() => {}
            In::Key(k, code, down) if self.ui.open() => if down { self.menu_key(k, '\0', code) } else { self.ui.up(); if let Some(b) = &mut self.browser { b.up() } },
            In::Key(k, _, true) if k == 13 && win::alt() => { let f = !self.cfg.b("FULLSCREEN"); self.set("FULLSCREEN", if f { "1" } else { "0" }) }
            In::Key(k, code, down) => match self.cfg.binds.iter().find(|b| b.0 == code).map(|b| b.1.clone()) { Some(a) => self.bound(&a, down), None => if k == 27 && down { self.bound("INGAME_MENU", true) } },
        }
    }
    fn browser_action(&mut self, action: &str) {
        if action == "close" { self.browser = None }
        else if let Some((address, name)) = action.strip_prefix("connect ").and_then(|s| s.split_once(' ')) { self.join(address, name) }
    }
    fn menu_key(&mut self, k: u32, c: char, scan: u16) {
        if let Some(b) = self.browser.as_mut().filter(|_| self.ui.page.is_none()) {
            match b.key(k, c, &mut self.cfg) {
                Some(s) if s == "close" => self.browser = None,
                Some(s) => if let Some((a, n)) = s.strip_prefix("connect ").and_then(|s| s.split_once(' ')) { self.join(a, n) },
                None => {}
            }
            return;
        }
        if self.ui.typing() {
            let id = self.ui.stack.last().unwrap().id.clone();
            // earlier lines with up and down, names with tab
            if k == 0x26 || k == 0x28 {
                self.past = if k == 0x26 { (self.past + 1).min(self.history.len()) } else { self.past.saturating_sub(1) };
                let s = if self.past == 0 { String::new() } else { self.history[self.history.len() - self.past].clone() };
                self.ui.stack.last_mut().unwrap().cur = s.chars().count(); self.cfg.set(".LINE", &s);
                return;
            }
            if k == 9 { return self.complete(id == "con") }
            if k != 0 { self.tab_for.clear() }
            if matches!(k, 0x21..=0x23) && self.cfg.s(".LINE").is_empty() { return self.page_keys(k) }
            // instant chat keys work here too, except those that write
            if k != 0 && id == "say" { if let Some(n) = self.cfg.binds.iter().find(|b| b.0 == scan && (0x70..=0x87).contains(&k)).and_then(|b| b.1.strip_prefix("INSTANT_CHAT_").map(|n| n.to_string())) {
                let s = self.cfg.s(".LINE").to_string() + self.cfg.s(&format!("INSTANT_CHAT_STRING_1_{n}")).trim_end_matches('\\');
                self.ui.stack.last_mut().unwrap().cur = s.chars().count(); self.cfg.set(".LINE", &s);
                return;
            } }
        }
        let n = self.ui.at();
        let out = self.ui.key(k, c, scan, &mut self.cfg, self.clock);
        if out != Out::None || k == 13 { audio::menu(1) } else if n != self.ui.at() { audio::menu(0) }
        match out {
            Out::Do(a) => { self.act(&a); self.eat = k == 13 }
            Out::Set(k) => self.changed(&k),
            Out::Closed => if self.game.is_none() { self.ui.enter("main", &mut self.cfg) } else { self.eat = true; self.cfg.save() },
            Out::None => if k == 13 || k == 32 { self.eat = true },
        }
    }
    fn page_keys(&mut self, k: u32) { match k { 0x21 => self.con.scroll(-10, self.clock), 0x22 => self.con.scroll(10, self.clock), _ => self.con.end(self.clock) } }
    fn changed(&mut self, k: &str) { if k == "ARMAGETRON_VSYNC" || k == "FULLSCREEN" { self.window = true }
        if k.starts_with(".PLUG") { return self.plug_set(k) }
        if let (Some(id), Some(Game::N(c))) = (k.strip_prefix(".MUTE_").and_then(|i| i.parse().ok()), &mut self.game) { if self.cfg.b(k) { c.muted.insert(id); } else { c.muted.remove(&id); } }
    }
    fn complete(&mut self, console: bool) {
        let s = self.cfg.s(".LINE").to_string();
        // each further Tab starts from what was typed
        if self.tab_for.is_empty() { self.tab_for = s; self.tab = 0 } else { self.tab += 1 }
        let s = self.tab_for.clone();
        let (head, word) = s.rsplit_once(' ').map_or(("", &*s), |(a, b)| (a, b));
        let word = word.to_lowercase();
        if word.is_empty() { self.tab_for.clear(); return }
        let hit = if console { self.cfg.find(&word, self.tab).map(|h| h + " ") } else if self.cfg.b("TAB_COMPLETION") {
            let v: Vec<_> = self.rows.0.iter().map(|r| (text::plain(&r.name), r.color)).filter(|n| n.0.to_lowercase().contains(&word)).collect();
            v.get(self.tab % v.len().max(1)).map(|(n, c)| (if self.cfg.b("TAB_COMPLETION_WITH_COLORS") { format!("{}{n}0xffff7f", text::hex(*c)) } else { n.clone() }) + if head.is_empty() { ": " } else { " " })
        } else { None };
        if let Some(h) = hit { let s = if head.is_empty() { h } else { format!("{head} {h}") }; self.ui.stack.last_mut().unwrap().cur = s.chars().count(); self.cfg.set(".LINE", &s) }
    }
    /// A key with an action was pressed or let go.
    fn bound(&mut self, a: &str, down: bool) {
        if let Some(a) = a.strip_prefix("PLUGIN:") { if down { self.plug_key(a) } return }
        let Some(g) = &mut self.game else { return };
        let me = g.me().and_then(|i| g.world().cyc.get(i).map(|c| (i, c.alive, c.braking)));
        let up = me.is_some_and(|m| m.1);
        // the original does not listen to the hands on the cycle during the countdown
        if up && g.now() < 0.0 && a.starts_with("CYCLE_") { return }
        let on = down as i8;
        // look left, look up, move left, move forward, move up, zoom; then the four glances
        let hand = |h: &mut [i8; 13], i: usize, v: i8| h[i] = v;
        match a {
            "CYCLE_TURN_LEFT" | "CYCLE_TURN_RIGHT" => if down {
                let d = if a.ends_with("LEFT") { -1 } else { 1 };
                if up { match g { Game::L(l) => l.world.press(local::ME, d), Game::N(c) => c.press(d) } } else { self.next(d) }
            },
            "CYCLE_BRAKE" => if up { self.held = down; self.brake(down) },
            "CYCLE_BRAKE_TOGGLE" => if down && up { self.brake(!me.unwrap().2) },
            "GLANCE_LEFT" => hand(&mut self.hands, 6, on), "GLANCE_RIGHT" => hand(&mut self.hands, 7, on), "GLANCE_BACK" => hand(&mut self.hands, 8, on), "GLANCE_FORWARD" => hand(&mut self.hands, 9, on),
            "LOOK_LEFT" => hand(&mut self.hands, 0, on), "LOOK_RIGHT" => hand(&mut self.hands, 0, -on), "BANK_UP" => hand(&mut self.hands, 1, on), "BANK_DOWN" => hand(&mut self.hands, 1, -on),
            "MOVE_LEFT" => hand(&mut self.hands, 2, on), "MOVE_RIGHT" => hand(&mut self.hands, 2, -on), "MOVE_FORWARD" => hand(&mut self.hands, 3, on), "MOVE_BACK" => hand(&mut self.hands, 3, -on),
            "MOVE_UP" => hand(&mut self.hands, 4, on), "MOVE_DOWN" => hand(&mut self.hands, 4, -on), "ZOOM_IN" => hand(&mut self.hands, 5, on), "ZOOM_OUT" => hand(&mut self.hands, 5, -on),
            _ if !down => {}
            "SWITCH_VIEW" => if let Some(c) = &mut self.cam { c.switch(&self.cfg, &g.world().set) },
            "SCORE" => self.scores = !self.scores,
            "INGAME_MENU" => { self.scores = false; self.let_go(); self.main_menu(); self.eat = true }
            "CHAT" => self.line("say", &t("chat_title_text"), ""),
            "CONSOLE_INPUT" => self.line("con", "Con:", ""),
            "TOGGLE_SPECTATOR" => { let v = !self.cfg.b("SPECTATOR_MODE_1"); self.spectate(v) }
            "MESS_UP" => self.page_keys(0x21), "MESS_DOWN" => self.page_keys(0x22), "MESS_END" => self.page_keys(0x23),
            "PAUSE_GAME" => self.paused = !self.paused && matches!(g, Game::L(_)),
            "SCREENSHOT" => self.shot = true,
            "TOGGLE_MOUSEGRAB" => { let v = if self.cfg.b("MOUSE_GRAB") { "0" } else { "1" }; self.set("MOUSE_GRAB", v) }
            "TOGGLE_FULLSCREEN" => { let v = if self.cfg.b("FULLSCREEN") { "0" } else { "1" }; self.set("FULLSCREEN", v) }
            _ => if let Some(n) = a.strip_prefix("INSTANT_CHAT_") {
                let s = self.cfg.s(&format!("INSTANT_CHAT_STRING_1_{n}")).to_string();
                // a trailing backslash means: let me finish the line
                match s.strip_suffix('\\') { Some(s) => self.line("say", &t("chat_title_text"), s), None => self.speak(&s) }
            },
        }
    }
    fn turns(&self) -> i32 { self.game.as_ref().and_then(|g| g.world().cyc.get(g.me()?)).map_or(-1, |c| if c.alive { c.turns as i32 } else { -2 }) }
    fn brake(&mut self, on: bool) { match &mut self.game { Some(Game::N(c)) => c.brake(on), Some(Game::L(l)) => l.world.set_brake(local::ME, on), None => {} } }
    /// Watches another player once our own is out.
    fn next(&mut self, d: i32) {
        let Some(g) = &self.game else { return };
        let v = &g.world().cyc;
        let at = v.iter().position(|c| c.id == self.watch).unwrap_or(0) as i32;
        let n = v.len() as i32;
        if let Some(i) = (1..=n).map(|k| (at + d * k).rem_euclid(n) as usize).find(|i| v[*i].alive) {
            if v[i].id != self.watch {
                self.watch = v[i].id; self.cam = None;
                let s = say("camera_watching_player", &[&text::tinted(&v[i].name, v[i].color)]);
                self.con.print(&s, self.clock);
            }
        }
    }
    fn keep(&mut self, w: i32, h: i32, px: &[u8]) {
        let dir = std::env::current_exe().unwrap_or_default().with_file_name("screenshots");
        let _ = std::fs::create_dir_all(&dir);
        let s = (1..10000).map(|i| dir.join(format!("screenshot_{i}.bmp"))).find(|p| !p.exists());
        if let Some(p) = s { let ok = write_bmp(&p.to_string_lossy(), w, h, px).is_ok(); self.con.print(&if ok { format!("Screenshot saved as {}", p.display()) } else { "The screenshot could not be saved.".into() }, self.clock) }
    }

    fn update(&mut self, dt: f64) {
        self.clock += dt;
        self.frames.0 += 1; self.frames.1 += dt;
        if self.frames.1 >= 1.0 { self.fps = (self.frames.0 as f64 / self.frames.1).round() as u32; self.frames = (0, 0.0) }
        if let Some(b) = self.browser.as_mut().filter(|_| self.ui.page.is_none()) {
            b.poll(&self.cfg); b.repeat(&mut self.cfg);
            for l in b.lines.drain(..) { self.con.print(&l, self.clock) }
            if let Some(k) = b.fail.take() { self.message(t(&format!("{k}_title")), t(&format!("{k}_inter")), if k.ends_with("denied") { 20.0 } else { 3600.0 }) }
        }
        // a server's full-screen message goes when it is read or its time is up, and then into the console
        if let Some((s, end)) = self.notice.take() { if self.ui.page.is_some() && self.clock < end { self.notice = Some((s, end)) } else { self.ui.page = None; self.con.print(&s, self.clock) } }
        if let Out::Set(k) = self.ui.repeat(&mut self.cfg, self.clock) { self.changed(&k) }
        let menu = self.ui.open() && !self.ui.typing();
        self.dark = if menu { (self.dark + dt as f32).min(0.5) } else { 0.0 };
        let local_stop = menu || self.paused;
        let (auto, clock) = (self.auto, self.clock);
        let mut over = None;
        match &mut self.game {
            None => return,
            Some(Game::L(l)) => if !local_stop { l.tick(dt, auto, &mut self.cfg) },
            Some(Game::N(c)) => {
                let want = (self.cfg.s("PLAYER_1"), self.cfg.s("TEAMNAME_1"));
                if c.name != want.0 { c.name = want.0.into() } if c.team_name != want.1 { c.team_name = want.1.into() }
                c.my = net::Mine::read(&self.cfg);
                c.color = self.cfg.color(); c.spectator = self.cfg.b("SPECTATOR_MODE_1") || self.notice.is_some(); c.chatting = self.ui.open() || self.away;
                let (was, seen, known) = (c.phase.clone(), c.seen(), c.known());
                c.poll();
                // each step is told when it is done, among what the server says meanwhile
                let said = |c: &mut Client, s: String| c.out.push(Say::Con(s));
                if was == Phase::Login && c.phase == Phase::Play { for s in browser::entry(c.me()).into_iter().take(2) { said(c, s) } }
                if !known && c.known() { for s in browser::entry(0).into_iter().skip(2).chain([t("network_connecting_gamestate")]) { said(c, s) } }
                if !(known && seen) && c.known() && c.seen() { said(c, t("network_syncing_gamestate")) }
                if c.seen() && self.cam.is_none() && c.stats.rounds == 0 && !c.synced() { self.con.center(&t("network_login_sync"), 0.0, clock) }
                if auto { autopilot(c, &mut self.rng) }
                if let Phase::Over(w, s) = &c.phase { over = Some((*w, s.clone())) }
            }
        }
        audio::MOST.store(self.cfg.i("SOUND_SOURCES").max(2) as usize, std::sync::atomic::Ordering::Relaxed);
        let g = self.game.as_mut().unwrap();
        for s in g.say() { match s { Say::Con(s) => { if self.plug.live { let s = text::plain(&s); self.plug.every(c"on_line", &[plug::script::Arg::Str(s.trim_end())]) } self.con.print(&s, clock) } Say::Chat(n, s) => if !self.plug.live { self.con.print(&s, clock) } else if let Some(s) = self.plug.chat(&n, s) { self.con.print(&s, clock) }, Say::Center(s, t) => self.con.center(&s, t, clock), Say::Page(a, b, t) => { self.scores = false; self.notice = Some((format!("{a}\n{b}\n"), clock + t)); self.ui.page = Some(Page { title: a, text: b, from: 0 }) } } }
        if let Some((w, s)) = over { return self.lost(w, &s) }
        self.rows = g.rows();
        self.settle();
        let Some(g) = &mut self.game else { return };
        let (now, me) = (g.now(), g.me());
        // a new round starts with new cameras
        let id = match g { Game::L(l) => l.games, Game::N(c) => c.stats.rounds };
        if id != self.round.0 || now < self.round.1 - 1.0 { self.cam = None; self.watch = 0; self.bangs.clear(); self.bodies.clear(); self.rims = Rims::default(); audio::silence() }
        self.round = (id, now);
        let online = matches!(g, Game::N(_));
        let info: Vec<u8> = match g { Game::N(c) => c.world.cyc.iter().map(|q| c.players.get(&q.player).map_or(0, |p| if p.gone { 2 } else { p.chat as u8 })).collect(), Game::L(l) => vec![0; l.world.cyc.len()] };
        if let Game::N(c) = g { let paint: Vec<Option<[f32; 3]>> = c.world.cyc.iter().map(|q| c.players.get(&q.player).map(|p| valid(c.paint(p), 1.0))).collect(); for (q, p) in c.world.cyc.iter_mut().zip(paint) { if let Some(p) = p { q.color = p } } }
        let w = g.world_mut();
        for i in 0..w.cyc.len() {
            // what a server update moved is made up for smoothly, without showing a player on the wrong side of a wall
            let c = &w.cyc[i];
            if c.offset == v2(0.0, 0.0) { continue }
            let v = c.speed().max(0.1);
            let ease = |x: f64| { let s = (x * dt / (0.1 + dt) * (1.0 + x * x / (0.04 * v * v))).abs().max(0.2 * v * dt); if s >= x.abs() { 0.0 } else { x - s.copysign(x) } };
            let mut o = v2(ease(c.offset.x), ease(c.offset.y));
            for k in 0..3 { let d = [o * 2.0, o * -1.0, c.dir * (2.0 * o.len())][k]; if d.len() > 1e-3 { if let Some(h) = w.ray(i, c.pos, d, 1.0, now) { o = o * h.t } } }
            w.cyc[i].offset = o;
        }
        let ev = std::mem::take(&mut w.ev);
        let w = &*w;
        let stop = local_stop && !online;
        // wrecks leave the list in the middle of a round: everybody keeps their own body
        let ids: Vec<u16> = w.cyc.iter().map(|c| c.id).collect();
        if ids != self.ids {
            let (mut b, mut s): (Vec<Option<Body>>, _) = (std::mem::take(&mut self.bodies).into_iter().map(Some).collect(), std::mem::take(&mut self.seen));
            s.resize(b.len(), 0.0);
            for i in &ids { let at = self.ids.iter().position(|x| x == i).filter(|a| *a < b.len()); self.bodies.push(at.and_then(|a| b[a].take()).unwrap_or_default()); self.seen.push(at.map_or(0.0, |a| s[a])) }
            self.ids = ids;
        }
        self.bodies.resize_with(w.cyc.len(), Body::default); self.seen.resize(w.cyc.len(), 0.0);
        for (i, c) in w.cyc.iter().enumerate() {
            let b = &mut self.bodies[i];
            b.chat = info[i];
            if !stop { b.step(w, i, dt, now) }
            b.lag = if online { c.lag.1 } else { 0.0 };
            b.trail = valid(c.color, 0.5);
        }
        // whom we look at: ourselves, or two seconds after the end someone still riding
        let target = w.cyc.iter().position(|c| c.id == self.watch && self.watch != 0);
        let up = me.filter(|m| w.cyc.get(*m).is_some_and(|c| c.alive));
        if let Some(m) = up { if w.cyc[m].id != self.watch { self.watch = w.cyc[m].id; self.cam = None } self.watched = clock }
        else if target.is_some_and(|i| w.cyc[i].alive) { self.watched = clock }
        let lost = up.is_none() && (clock - self.watched > 2.0 || target.is_none());
        // not while the players of a new round are still arriving
        let on = match g { Game::N(c) => c.riding(), Game::L(_) => true };
        if lost && on && now > 0.0 { self.watched = clock; self.next(1) }
        let g = self.game.as_ref().unwrap();
        let w = g.world();
        if self.watch == 0 { if let Some(c) = me.and_then(|m| w.cyc.get(m)).or(w.cyc.first()) { self.watch = c.id } }
        let high = if self.cfg.b("HIGH_RIM") { 10000.0 } else { 4.0 };
        self.rims.grow(w.rim.len(), high, now);
        let Some(i) = w.cyc.iter().position(|c| c.id == self.watch) else { self.cam = None; audio::sweep(); return };
        let (c, b) = (&w.cyc[i], &self.bodies[i]);
        let center = Center { i, pos: c.pos + c.offset, dir: c.dir, cam_dir: b.dir, last_dir: b.last_dir, speed: c.speed(), alive: c.alive, watch: true, z: 0.75, skew: b.skew };
        let cam = self.cam.get_or_insert_with(|| Cam::new(&self.cfg, &w.set, center));
        cam.preferences(&self.cfg, &w.set, false);
        if !stop {
            let h = &self.hands;
            if h[..6].iter().any(|x| *x != 0) { cam.act(std::array::from_fn(|k| h[k] as f64 * dt * 60.0)) }
            cam.held = [h[6] > 0, h[7] > 0, h[8] > 0, h[9] > 0];
            cam.step(&self.cfg, &w.set, w, &mut self.rims, center, dt, now, cam.vfov(self.size));
        }
        // sound: how far and on which side of the camera
        let (eye, dir, z, inside) = (cam.pos, cam.dir, cam.z, cam.inside());
        let ear = |p: V2, k: f64| { let v = (p - eye).turn(v2(dir.x, -dir.y)); let d2 = (v.dot(v) + z * z).max(1.0); let d = d2.sqrt(); (((d * 0.5 + v.y) / d2).clamp(0.0, 4.0) * k, ((d * 0.5 - v.y) / d2).clamp(0.0, 4.0) * k) };
        if self.cfg.i("SOUND_QUALITY") > 0 {
            for e in ev { match e {
                Ev::Turn(k) => if let Some(c) = w.cyc.get(k) { audio::hit(Snd::Turn, c.id as u32) },
                Ev::Crash(p, col) => { self.bangs.push(Bang { pos: p, t0: now, color: col }); let k = 1000 + (now * 60.0) as u32; audio::hit(Snd::Boom, k); let (l, r) = ear(p, 4.0); audio::set(Snd::Boom, k, 1.0, l, r) }
            } }
            if !stop { for (k, c) in w.cyc.iter().enumerate() {
                if !c.alive || now <= 0.0 { continue }
                let (l, r) = if inside && k == i { (0.2, 0.2) } else { ear(c.pos, 0.9) };
                let id = c.id as u32;
                audio::set(Snd::Engine, id, c.speed() / (30.0 * w.set.speed_mult), l, r);
                let turn_gain = if k == i { audio::watched_turn_gain() } else { 1.0 };
                audio::set(Snd::Turn, id, 5.0, l * turn_gain, r * turn_gain);
                if self.bodies[k].spark > 0.0 && self.cfg.b("SPARKS") { if self.rng.f() < dt * 8.0 { audio::hit(Snd::Spark, id) } audio::set(Snd::Spark, id, 4.0, l * 0.5, r * 0.5) }
            } }
        } else { for e in ev { if let Ev::Crash(p, color) = e { self.bangs.push(Bang { pos: p, t0: now, color }) } } }
        audio::sweep();
        self.bangs.retain(|b| now - b.t0 < 2.0);
    }

    fn draw(&mut self, r: &mut Renderer, ww: i32, hh: i32, shot: bool, dt: f64) -> Vec<u8> {
        r.size = (ww, hh); self.size = r.size;
        self.plug.frame();
        if self.plug.relook { self.plug_look(r); if menu::skinned() && self.title == Some(None) { self.title = None; } }
        let c = &self.cfg;
        r.ink = false;
        // over a plugin's pale ground what has no band behind it is written dark
        let ink = r.arena.as_ref().is_some_and(|a| a.ink); plug::script::INK.store(ink, std::sync::atomic::Ordering::Relaxed);
        r.filters([0, 1, 2, 3].map(|i| c.i(&format!("TEXTURE_MODE_{i}"))));
        let clock = self.clock;
        let mut m = [0.0; 16];
        let menu = self.ui.open() && !self.ui.typing();
        let height = match self.ui.stack.last().map(|m| &*m.id) { Some("con") => 20, Some("say") => 15, Some(_) => 2, None => 7 };
        match &self.game {
            None => {
                // while a list is fetched there is only the console
                let busy = self.browser.as_ref().is_some_and(|b| b.loading) && self.ui.page.is_none() && !menu::skinned();
                if !busy && !menu::skinned() { let q = |k| c.f(k) as f32; backdrop(r, clock, [q("FLOOR_RED"), q("FLOOR_GREEN"), q("FLOOR_BLUE"), 1.0], &mut m) }
                if !busy && self.plug.live && self.browser.is_some() { plug_draw(&mut self.plug, r, &mut self.ui, c"on_frame_menu") }
                if busy { self.con.draw(r, &self.cfg, clock, 100, true) }
                else if let Some(b) = self.browser.as_mut().filter(|_| self.ui.page.is_none()) { r.ink = ink; b.draw(r, clock, dt as f32, self.ui.frame); r.ink = false; self.ui.frame = self.ui.frame.wrapping_add(1) }
                else if self.title != Some(None) { if self.plug.live { plug_draw(&mut self.plug, r, &mut self.ui, c"on_frame_menu") } self.ui.draw(r, &self.cfg, clock, dt as f32) }
                if let Some(t0) = self.title {
                    let a = t0.map_or(1.0, |t| 1.0 - (clock - t) as f32);
                    if a <= 0.0 { self.title = None } else { title(r, a) }
                }
            }
            // a server's full-screen message stands alone on the menu's ground
            Some(_) if self.notice.is_some() && self.ui.page.is_some() => {
                let q = |k| c.f(k) as f32; backdrop(r, clock, [q("FLOOR_RED"), q("FLOOR_GREEN"), q("FLOOR_BLUE"), 1.0], &mut m);
                self.ui.draw(r, &self.cfg, clock, dt as f32);
            }
            Some(g) => {
                let (w, now, me) = (g.world(), g.now(), g.me());
                let online = matches!(g, Game::N(_));
                let zones: &[net::Zone] = match g { Game::N(c) => &c.zones, _ => &[] };
                if let Some(cam) = &mut self.cam {
                    let view = cam.view(&self.cfg, w, &mut self.rims, now, (ww, hh));
                    m = view.m;
                    let hide = if cam.inside() { w.cyc.iter().position(|c| c.id == self.watch) } else { None };
                    let look = Look { cfg: &self.cfg, w, now, me, hide, view: &view, rims: &self.rims.h, bodies: &self.bodies };
                    // Only the visible effect is replaceable. Simulation, wall holes
                    // and server scoring continue to use the original death events.
                    r.world_view(&look, zones, if self.plug.replaces("explosions") { &[] } else { &self.bangs });
                    r.ink = ink; r.names(&look, dt, &mut self.seen); r.ink = false;
                    self.con.draw(r, &self.cfg, clock, height, self.ui.typing() || online);
                    if menu { r.rect(-1.0, -1.0, 1.0, 1.0, [0.0, 0.0, 0.0, self.dark]) }
                    r.ink = ink; r.hud(&mut Hud { menu, look: &look, rows: &self.rows.0, fps: self.fps, zones, typing: self.ui.typing(), taken: self.plug.replaces("hud"), fastest: &mut self.fastest }); r.ink = false;
                    if self.plug.live && !menu { plug_draw(&mut self.plug, r, &mut self.ui, c"on_frame_hud") }
                    if self.scores && !menu && !self.plug.replaces("scores") { r.ink = ink; r.scores(&self.rows.0, &self.rows.1); r.ink = false }
                } else {
                    // between rounds there is nothing but the console, in its full height
                    self.con.draw(r, &self.cfg, clock, 100, true);
                    if menu { r.rect(-1.0, -1.0, 1.0, 1.0, [0.0, 0.0, 0.0, self.dark]) }
                    if self.scores && !menu && self.plug.live { plug_draw(&mut self.plug, r, &mut self.ui, c"on_frame_hud") }
                }
                if menu && self.plug.live { plug_draw(&mut self.plug, r, &mut self.ui, c"on_frame_menu") }
                self.ui.draw(r, &self.cfg, clock, dt as f32);
            }
        }
        r.frame(&m, shot)
    }
}
thread_local! { static BOT: std::cell::RefCell<Option<local::Bot>> = const { std::cell::RefCell::new(None) }; }
fn autopilot(c: &mut Client, r: &mut Rng) {
    let now = c.now();
    let Some(i) = c.mine() else { return };
    BOT.with(|b| {
        let mut b = b.borrow_mut();
        if now < 0.2 { *b = None; return }
        let b = b.get_or_insert_with(|| local::Bot::new(r));
        if let Some(d) = local::think(&c.world, i, b, r, now) { c.press(d) }
    });
}
/// Rides on a server without a window and prints what happened.
fn nettest(addr: &str, secs: f64) {
    let mut c = match Client::connect(addr, "rust player", [15, 4, 7]) { Ok(c) => c, Err(e) => { println!("{e}"); return } };
    let (mut last, mut zig, mut rng) = (0.0, 6.0, Rng::new());
    let mut arena = (c.world.lo, c.world.hi);
    while c.real() < secs {
        c.poll();
        if let Phase::Over(w, r) = &c.phase { println!("over: {w:?} {r}"); return }
        for s in c.out.drain(..) { match s { Say::Con(s) | Say::Chat(_, s) => println!("  > {s}"), Say::Center(s, _) => println!("  >> {s}"), Say::Page(a, b, _) => println!("  == {a}\n{b}") } }
        if (c.world.lo, c.world.hi) != arena { arena = (c.world.lo, c.world.hi); println!("arena {:.0},{:.0}..{:.0},{:.0} at {:.2} s", arena.0.x, arena.0.y, arena.1.x, arena.1.y, c.real()) }
        autopilot(&mut c, &mut rng);
        // now and then four quick turns, faster than the turn delay allows
        if c.real() > zig { zig = c.real() + 2.0; let d = if rng.f() < 0.5 { 1 } else { -1 }; for k in [d, -d, d, -d] { c.press(k) } }
        if c.real() - last > 5.0 {
            last = c.real();
            println!("t={last:.0} game={:.2} ping={:.0}ms cycles={} {:?}", c.now(), c.ping * 1000.0, c.world.cyc.len(), c.stats);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    c.quit();
    println!("END {:?} mean fix {:.4} m teams {:?}", c.stats, c.stats.sum_fix / c.stats.syncs.max(1) as f64, c.teams.values().map(|t| (t.name.clone(), t.score)).collect::<Vec<_>>());
}
