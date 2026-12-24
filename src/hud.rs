//! What the original writes over the world: gauges, scores, map, console and the centre message.
use crate::{cfg::*, math::*, net::Zone, render::*, scene::*, text::*};
use std::f64::consts::PI;

/// One line of the score table.
#[derive(Clone, Default)]
pub struct Row { pub id: u16, pub name: String, pub color: [f32; 3], pub alive: bool, pub score: i32, pub ping: f64, pub team: u16, pub chat: bool, pub active: bool, pub me: bool }
#[derive(Clone, Default)]
pub struct TeamRow { pub id: u16, pub name: String, pub color: [f32; 3], pub score: i32 }

pub struct Console { lines: Vec<String>, top: usize, last: f64, custom: f64, bottom: f32, center: String, fade: f64, height: usize, same: (String, u32, u32) }
impl Default for Console { fn default() -> Console { Console { lines: vec![], top: 0, last: 0.0, custom: -20.0, bottom: 1.0, center: String::new(), fade: -9.0, height: 7, same: ("not the last line".into(), 0, 1) } } }

/// Console letters: their own pixel size in big windows, 78 columns in small ones.
pub fn con_size(cfg: &Cfg, (w, h): (i32, i32)) -> (f32, f32) {
    let (wf, hf) = (w as f32, h as f32);
    let mut col = cfg.i("CONSOLE_COLUMNS");
    if col == 0 && (w < 1280 || h < 720) { col = 78 }
    if col > 0 { let c = 1.9 / col as f32; return (c, c * wf * 9.0 / (5.0 * hf)) }
    let (mut ch, mut cw) = (31.0 * 1.75 / hf, 30.0 / wf);
    if ch * 47.0 < 2.0 { cw *= 2.0 / 47.0 / ch; ch = 2.0 / 47.0 }
    (cw, ch)
}

impl Console {
    /// The same words over and over become one line that counts them (tConsole::Print).
    pub fn print(&mut self, s: &str, now: f64) {
        let s = s.strip_suffix('\n').unwrap_or(s);
        if s == self.same.0 {
            self.same.1 += 1;
            let n = self.same.1;
            if self.same.2 >= 10 && n < self.same.2 { return }
            self.same.2 = if self.same.2 < 10 { self.same.2 + 1 } else { self.same.2 * 10 };
            self.same.1 = 0;
            return self.put(s, n, now);
        }
        let (old, n, _) = std::mem::replace(&mut self.same, (s.to_string(), 0, 1));
        if n > 0 { self.put(&old, n, now) }
        self.put(s, 1, now)
    }
    fn put(&mut self, s: &str, times: u32, now: f64) {
        let s = &if times > 1 { format!("{s} 0xffffff{}", crate::cfg::say("console_repetition", &[&times.to_string()]).trim_end()) } else { s.to_string() };
        for l in s.split('\n') {
            if self.lines.len() <= self.top + 1 && self.last < now { self.last = now + 2.0 }
            self.lines.push(l.to_string());
        }
        if self.custom < now - 15.0 { self.top = self.top.max(self.lines.len().saturating_sub(self.height)) }
        if self.lines.len() > 300 { let n = self.lines.len() - 300; self.lines.drain(..n); self.top = self.top.saturating_sub(n) }
    }
    pub fn center(&mut self, s: &str, time: f64, now: f64) { self.center = s.trim_end().into(); self.fade = now + time }
    pub fn scroll(&mut self, by: i32, now: f64) {
        self.top = (self.top as i32 + by).clamp(0, self.lines.len() as i32) as usize;
        self.custom = now;
    }
    pub fn end(&mut self, now: f64) { self.top = self.lines.len().saturating_sub(4); self.custom = now; }
    pub fn draw(&mut self, r: &mut Renderer, cfg: &Cfg, now: f64, height: usize, force: bool) {
        let (cw, ch) = con_size(cfg, r.size);
        if now - self.fade < 2.0 && !self.center.is_empty() {
            let a = ((self.fade - now + 1.0) as f32).clamp(0.0, 1.0);
            // the length counts the ending zero, as the original's does
            let k = (1.6 / (cw * 4.0 * (len(&self.center) + 1) as f32)).min(1.0);
            // it stands on the arena, not on the console's band
            r.ink = height < 100 && r.arena.as_ref().is_some_and(|a| a.ink);
            r.text(0.0, cfg.f("CM_LOCY") as f32, cw * 4.0 * k, ch * 4.0 * k, &self.center.clone(), 0, [1.0, 1.0, 1.0, a], None, Codes::Use);
            r.ink = false;
        }
        if !cfg.b("TEXT_OUT") && !force { return }
        if height < 100 && self.custom < now - 5.0 && self.last + 2.0 < now && self.top < self.lines.len() { self.top += 1; self.last = now }
        let max = cfg.i("CONSOLE_ROWS_MAX").min((1.7 / ch) as i32 - 1).max(1) as usize;
        let height = height.max(cfg.i("CONSOLE_ROWS").max(0) as usize).min(max);
        self.height = height;
        let to = (self.top + max + 1).min(self.lines.len());
        if self.top >= to { self.bottom = 1.0; return }
        let mk = |r: &Renderer| { let mut f = Field::new(r.size, pixelize(-0.95, r.size.0), pixelize(0.99, r.size.1), cw, ch); f.width = (1.9 / f.cw) as i32; f.indent = cfg.i("CONSOLE_INDENT").max(0); f.own(r.size) };
        // written once unseen to learn how tall the dark band has to be
        let mark = r.mark();
        let write = |r: &mut Renderer| {
            let mut f = mk(r);
            for l in &self.lines[self.top..to] { r.write(&mut f, l, Codes::Use); r.write(&mut f, "0xffffff\n", Codes::Use) }
            if to < self.lines.len() { r.write(&mut f, "0xffcc7f       v   v   v   v   v   v   v   v   v\n", Codes::Use) }
            f
        };
        let f = write(r);
        r.back(mark);
        self.bottom = f.bottom();
        if self.bottom < f.top { r.rect(-1.0, self.bottom - 0.4 * ch, 1.0, 1.0, [0.0, 0.0, 0.0, 0.5]) }
        let f = write(r);
        if f.line as usize > height && self.custom < now - 15.0 { self.last = now; self.top += (f.line as usize - height + 1) / 2 }
    }
}

pub struct Hud<'a> { pub menu: bool, pub look: &'a Look<'a>, pub rows: &'a [Row], pub fps: u32, pub zones: &'a [Zone], pub typing: bool, pub taken: bool, pub fastest: &'a mut (f64, String) }

impl Renderer {
    /// The gauges live in a part of the picture with a shape of its own; this is its width and height.
    fn port(&self) -> (f32, f32) {
        let full = 4.0 / 3.0 / aspect_w(self.size);
        if full > 4.0 / 3.0 { (4.0 / 3.0 / full, 4.0 / 3.0) } else { (1.0, full) }
    }
    fn label(&mut self, x: f64, y: f64, size: f64, s: &str, k: f64) {
        let (w, h) = self.port();
        let mut f = Field::new(self.size, x as f32 * w, (y as f32 + 1.0) * h - 1.0, (k * size) as f32 * w, (2.0 * k * size) as f32 * h);
        self.write(&mut f, s, Codes::Use);
    }
    fn gauge(&mut self, value: f64, max: f64, at: (f64, f64, f64), title: &str, c: C4) {
        let (lx, ly, size) = at;
        let v = hold(value, 0.0, max);
        let (x, y) = ((PI * v / max).cos(), (PI * v / max).sin());
        self.flat(T::None);
        let (w, h) = self.port();
        let p = |k: f64| [(lx - k * x * size) as f32 * w, ((ly + k * y * size) as f32 + 1.0) * h - 1.0, 0.0];
        self.line(p(0.1), p(1.0), c, c, true);
        self.label(lx - size * 1.1, ly, size, "0xcccccc0", 0.12);
        self.label(lx + size * 1.1, ly, size, &format!("0xcccccc{}", number(max)), 0.12);
        if y >= size * 0.24 { self.label(lx - x * 1.45 * size, ly + y * 1.35 * size, size, &format!("0xccffff{v:.1}"), 0.12) }
        self.label(lx - 0.15 * size * (title.len() as f64 - 0.5) / 2.0, ly, size, &format!("0xff3333{title}"), 0.12);
    }
    pub fn resource_gauge(&mut self, value: f64, maximum: f64, at: (f64, f64, f64), brake: bool, exact: bool) {
        self.gauge(value, maximum, at, if brake { " Brakes" } else { " Rubber Used" }, [0.5,0.5,1.0,1.0]);
        if exact {
            let remaining = if brake { value } else { maximum-value };
            let (w,h) = self.port();
            let x = (at.0+at.2) as f32*w; let y = ((at.1+at.2+0.055) as f32+1.0)*h-1.0;
            let s = format!("{} / {} left", number(remaining.clamp(0.0,maximum)), number(maximum));
            self.text(x,y,0.0175*self.size.1 as f32/self.size.0 as f32,0.035,&s,1,WHITE,None,Codes::Use);
        }
    }
    pub fn hud(&mut self, h: &mut Hud) {
        let (k, cfg) = (h.look, h.look.cfg);
        let at = |n: &str| (cfg.f(&format!("{n}_LOCX")), cfg.f(&format!("{n}_LOCY")), cfg.f(&format!("{n}_SIZE")));
        let m = aspect_w(self.size) as f64;
        if cfg.b("SHOW_FPS") && !h.menu && !h.taken { let mut f = Field::new(self.size, (0.9 - 0.2 * m) as f32, 0.85, (0.0225 * m) as f32, 0.045); self.write(&mut f, &format!("0xffffffFPS: {}", h.fps), Codes::Use) }
        if cfg.b("SHOW_TIME") && !h.menu && !h.taken {
            let (hh, mm) = crate::win::clock();
            let s = if cfg.b("SHOW_TIME_24") { format!("0xffffff{hh}:{mm:02}  ") } else { format!("0xffffff{}:{mm:02} {}", if hh > 12 { hh - 12 } else if hh == 0 { 12 } else { hh }, if hh > 12 { "PM" } else { "AM" }) };
            let mut f = Field::new(self.size, (0.9 - 0.2 * m) as f32, 0.9, (0.0225 * m) as f32, 0.045);
            self.write(&mut f, &s, Codes::Use);
        }
        if cfg.b("SHOW_HUD") && !h.menu {
            for c in &k.w.cyc { if c.alive && c.speed() > h.fastest.0 { *h.fastest = (c.speed(), plain(&c.name)) } }
            if let Some(c) = k.me.and_then(|m| k.w.cyc.get(m)).filter(|_| !h.typing && !h.taken && k.now > -2.0) {
                const BLUE: C4 = [0.5, 0.5, 1.0, 1.0];
                let mix = |on: &str, v: f64| if cfg.b(on) { [v as f32, 1.0 - v as f32, 0.0, 1.0] } else { BLUE };
                if cfg.b("SHOW_SPEED") { self.gauge(c.speed(), k.w.set.max_speed(), at("SPEED_GAUGE"), "Speed", BLUE) }
                if cfg.b("SHOW_RUBBER") { let max = k.w.set.rubber.max(0.01); self.gauge(c.rubber, max, at("RUBBER_GAUGE"), " Rubber Used", mix("RUBBER_GAUGE_COLOR", (c.rubber / max).clamp(0.0, 1.0))) }
                if cfg.b("SHOW_BRAKE") { self.gauge(c.brake_res, 1.0, at("BRAKE_GAUGE"), " Brakes", mix("BRAKE_GAUGE_COLOR", 1.0 - c.brake_res)) }
                let mid = |r: &mut Self, n: &str, s: String, col: &str| { let (x, y, z) = at(n); r.label(x - 0.15 * z * (s.len() as f64 - 0.5) / 2.0, y, z, &format!("{col}{s}"), 0.15) };
                if cfg.b("SHOW_FASTEST") { mid(self, "FASTEST", format!("  Fastest: {} {:.1}", h.fastest.1, h.fastest.0), "0xbf9d50") }
                let me = h.rows.iter().find(|r| r.me);
                let (team, ping) = me.map_or((0, 0.0), |r| (r.team, r.ping));
                if cfg.b("SHOW_SCORE") {
                    let (mine, top) = (me.map_or(0, |r| r.score), h.rows.iter().map(|r| r.score).max().unwrap_or(0).max(0));
                    let col = if mine == top { "0xff9d50" } else if mine > top { "0x11ff11" } else { "0x11ffff" };
                    let (x, y, z) = at("SCORE");
                    self.label(x, y, z, &format!(" Scores\n0xefefefMe:  Top:\n{col}{mine}     0xffff00{top}"), 0.15);
                }
                if cfg.b("SHOW_ALIVE") {
                    let f = h.rows.iter().filter(|r| r.alive && (r.me || team != 0 && r.team == team)).count();
                    let e = h.rows.iter().filter(|r| r.alive).count() - f;
                    mid(self, "ALIVE", format!("Enemies: {e} Friends: {f}"), "0xfefefe");
                }
                if cfg.b("SHOW_PING") { mid(self, "PING", format!("Ping: {} ms", (ping * 1000.0) as i32), "0xfefefe") }
            }
        }
        if cfg.i("HUD_MAP") & 1 != 0 && !k.w.set.no_map { self.map(k, h.zones, h.taken) }
    }
    fn map(&mut self, k: &Look, zones: &[Zone], up: bool) {
        let (sw, sh) = (self.size.0 as f64, self.size.1 as f64);
        let size = k.cfg.f("HUD_MAP_SIZE");
        // a plugin's own display has the bottom edge
        let (x0, y0, w, h) = (1.0 - size, if up { -0.66 } else { -1.0 }, size, size * sw / sh);
        let (lo, hi) = (k.w.lo - v2(10.0, 10.0), k.w.hi + v2(10.0, 10.0));
        let (mw, mh) = (hi.x - lo.x, hi.y - lo.y);
        if !(mw > 0.0 && mh > 0.0) { return }
        let r = mh / mw;
        let (sx, sy, px, py) = if r > 1.0 { (w / mh, h / mh, x0 + w - w / r, y0) } else { (w / mw, h / mw, x0, y0 + h - h * r) };
        let at = |p: V2| [(px + (p.x - lo.x) * sx) as f32, (py + (p.y - lo.y) * sy) as f32, 0.0];
        self.flat(T::None);
        for r in &k.w.rim { self.line(at(r.0), at(r.1), [1.0, 1.0, 1.0, 0.5], [1.0, 1.0, 1.0, 0.5], false) }
        for (i, c) in k.w.cyc.iter().enumerate() {
            let since = k.now - c.death_time;
            let stay = k.w.set.walls_stay;
            let a = if c.alive || stay < 0.0 { 1.0 } else { 1.0 - 2.0 * (since - stay) };
            let col = |a: f64| [c.color[0], c.color[1], c.color[2], a.min(1.0) as f32];
            if a > 0.0 { for (p, q, ..) in pieces(k.w, i, k.now) { self.line(at(p), at(q), col(a), col(a), false) } }
            let a = if c.alive { 1.0 } else { 1.0 - 2.0 * since };
            if a > 0.0 {
                let (p, cs) = (at(c.pos), 5.0 / (0.25 * sw));
                let v = |x: f64, y: f64| { let d = c.dir.turn(v2(x, y)); [p[0] + (d.x * cs * w) as f32, p[1] + (d.y * cs * h) as f32, 0.0, 0.0, 0.0] };
                self.tri([v(0.5, 0.0), v(-0.5, 0.5), v(-0.5, -0.5)], [col(a); 3]);
            }
        }
        for z in zones {
            let a = ((k.now - z.t0) * 0.2).clamp(0.0, 1.0) as f32;
            let (p, r) = (z.pos(k.now), z.radius(k.now));
            if a <= 0.0 || r <= 0.0 || !r.is_finite() { continue }
            let t = k.now - z.t0;
            let turn = z.rot.0 * t + z.rot.1 * t * t * 0.5;
            let c = [z.color[0], z.color[1], z.color[2], a];
            const S: f64 = 2.0 * PI / 11.0;
            for i in 0..11 { let q = |f: f64| { let a = (i as f64 + f) * S + turn; at(p + v2(a.sin(), a.cos()) * r) }; self.line(q(0.0), q(0.5), c, c, true) }
        }
    }
    /// The table of teams and players.
    pub fn scores(&mut self, rows: &[Row], teams: &[TeamRow]) {
        if crate::native_font::enabled() { return self.native_scores(rows,teams) }
        let m = aspect_w(self.size);
        // one letter to the left, because the original counts a line's ending as a letter
        let w = 10.0 / (self.size.0 as f32).min(400.0) * m;
        let mut f = Field::new(self.size, -0.7 * m - w, 0.6, w, 18.0 / (self.size.1 as f32).min(300.0));
        let mut o = String::new();
        let mut max = 20usize;
        let members = |t: &TeamRow| rows.iter().filter(|r| r.team == t.id).collect::<Vec<_>>();
        if teams.iter().any(|t| { let m = members(t); m.len() > 1 || m.len() == 1 && m[0].score != t.score }) {
            o += &team_table(rows, teams);
            o += "\n";
            max = max.saturating_sub(teams.len().min(6) + 2);
        }
        o += &player_table(rows, teams, max);
        self.write(&mut f, &o, Codes::Use);
    }
    /// Keep the native table's columns, but use real glyph advances within each cell.
    fn native_scores(&mut self, rows: &[Row], teams: &[TeamRow]) {
        let m=aspect_w(self.size);
        let w=10.0/(self.size.0 as f32).min(400.0)*m;
        let left=-0.7*m-w;
        let h=18.0/(self.size.1 as f32).min(300.0);
        let mut y=0.6-h*0.5;
        let white=[1.0;3];
        let draw=|r:&mut Self,start:usize,end:usize,y:f32,s:&str,c:[f32;3],right:bool| {
            let x=left+start as f32*w;
            let room=((end-start) as f32*w-0.012).min(0.92-x);
            r.score_text(s,[x,y,room,h],c,right);
        };
        let team_game=teams.iter().any(|t| {let mut members=rows.iter().filter(|r|r.team==t.id); match (members.next(),members.next()) {(_,Some(_))=>true,(Some(r),None)=>r.score!=t.score,_=>false}});
        let mut max=20;
        if team_game {
            for (a,b,key) in [(2,19,"team_scoretable_name"),(19,26,"player_scoretable_alive"),(26,33,"team_scoretable_score")] {draw(self,a,b,y,&t(key),white,false);}
            y-=h;
            let mut sorted:Vec<_>=teams.iter().collect(); sorted.sort_by(|a,b|b.score.cmp(&a.score));
            for team in sorted.iter().take(6) {
                let (all,up)=(rows.iter().filter(|r|r.team==team.id).count(),rows.iter().filter(|r|r.team==team.id && r.alive).count());
                draw(self,2,19,y,&team.name,team.color,false);
                let alive=if up==0 {[1.0,0.0,0.0]} else if up==all {[0.0,1.0,0.0]} else {let g=up as f32/all as f32+0.7;[(all as f32/up as f32-g).clamp(0.0,1.0),g.min(1.0),0.0]};
                draw(self,19,26,y,&format!("{up}/{all}"),alive,false);
                draw(self,26,33,y,&team.score.to_string(),white,true); y-=h;
            }
            if teams.len()>6 {draw(self,2,19,y,"...",white,false);y-=h;}
            y-=h; max-=teams.len().min(6)+2;
        }
        if rows.is_empty() {draw(self,2,56,y,&t("player_scoretable_nobody"),white,false);return}
        for (a,b,key) in [(2,19,"player_scoretable_name"),(19,26,"player_scoretable_alive"),(26,33,"player_scoretable_score"),(33,39,"player_scoretable_ping"),(39,56,"player_scoretable_team")] {draw(self,a,b,y,&t(key),white,false);}
        y-=h;
        let n=if rows.len()==max+1 {rows.len()} else {rows.len().min(max)};
        for r in rows.iter().take(n) {
            if r.chat {draw(self,0,2,y,"*",white,false);}
            draw(self,2,19,y,&r.name,r.color,false);
            draw(self,19,26,y,&t(if r.alive {"player_scoretable_alive_yes"} else {"player_scoretable_alive_no"}),if r.alive {[0.0,1.0,0.0]} else {[1.0,0.0,0.0]},false);
            draw(self,26,33,y,&r.score.to_string(),white,true);
            if r.active {
                draw(self,33,39,y,&((r.ping*1000.0) as i32).to_string(),white,true);
                if let Some(team)=teams.iter().find(|t|t.id==r.team) {draw(self,39,56,y,&team.name,team.color,false);}
            } else {draw(self,33,56,y,&t("player_scoretable_inactive"),white,false);}
            y-=h;
        }
        if n<rows.len() {draw(self,2,56,y,"...",white,false);}
    }
    fn score_text(&mut self,s:&str,[x,y,room,h]:[f32;4],c:[f32;3],right:bool) {
        let s=score_label(s,h,room,self.size);
        self.text(if right {x+room} else {x},y,h*0.5*self.size.1 as f32/self.size.0 as f32,h,&s,if right {1} else {-1},[c[0],c[1],c[2],1.0],None,Codes::Ignore);
    }
}
fn score_label(s:&str,h:f32,room:f32,size:(i32,i32))->String {
    let mut s=plain(s);
    if display_width(&s,h,size)<=room {return s}
    while !s.is_empty() && display_width(&(s.clone()+"..."),h,size)>room {s.pop();}
    s+"..."
}
fn number(x: f64) -> String { let s = format!("{x:.4}"); s.trim_end_matches('0').trim_end_matches('.').to_string() }
/// Fills or cuts a line so that the next text starts in column `n`.
pub fn to(l: &mut String, n: usize) {
    while len(l) > n { cut(l) }
    for _ in len(l)..n { l.push(' ') }
}
fn cut(l: &mut String) { let want = len(l) - 1; while len(l) > want { l.pop(); } while let Some(i) = l.rfind("0x") { if l.len() - i < 8 { l.truncate(i) } else { break } } }
fn table_head(first: &str, keys: &[(usize, &str)], rest: &str) -> String {
    let mut l = String::from("  0xff7f7f");
    l += &t(first); l += rest;
    for (n, k) in keys { to(&mut l, *n); l += &t(k) }
    l + "\n"
}
fn player_table(rows: &[Row], teams: &[TeamRow], max: usize) -> String {
    if rows.is_empty() { return t("player_scoretable_nobody") }
    let mut o = table_head("player_scoretable_name", &[(19, "player_scoretable_alive"), (26, "player_scoretable_score"), (33, "player_scoretable_ping"), (39, "player_scoretable_team")], "0xRESETT");
    let n = if rows.len() == max + 1 { rows.len() } else { rows.len().min(max) };
    for r in &rows[..n] {
        let mut l = String::from(if r.chat { "*" } else { "" });
        to(&mut l, 2);
        l += &tinted(&r.name, r.color); l += "0xRESETT";
        if len(&l) < 19 { to(&mut l, 19) }
        l += if r.alive { "0x00ff00" } else { "0xff0000" };
        l += &t(if r.alive { "player_scoretable_alive_yes" } else { "player_scoretable_alive_no" });
        l += "0xRESETT";
        let s = r.score.to_string();
        to(&mut l, 32usize.saturating_sub(s.len())); l += "0xffffff"; l += &s;
        if r.active {
            let p = ((r.ping * 1000.0) as i32).to_string();
            to(&mut l, 38usize.saturating_sub(p.len())); l += &p;
            to(&mut l, 39);
            if let Some(t) = teams.iter().find(|t| t.id == r.team) { l += &tinted(&t.name, t.color); to(&mut l, 56) }
        } else { l += &t("player_scoretable_inactive") }
        o += &l; o += "0xRESETT\n";
    }
    if n < rows.len() { o += "...\n" }
    o
}
fn team_table(rows: &[Row], teams: &[TeamRow]) -> String {
    let mut o = table_head("team_scoretable_name", &[(19, "player_scoretable_alive"), (26, "team_scoretable_score")], "0xffffff");
    let mut ts: Vec<_> = teams.iter().collect();
    ts.sort_by_key(|t| -t.score);
    for t in ts.iter().take(6) {
        let mut l = format!("  {}0xffffff", tinted(&t.name, t.color));
        if len(&l) < 19 { to(&mut l, 19) }
        let (all, up) = (rows.iter().filter(|r| r.team == t.id).count(), rows.iter().filter(|r| r.team == t.id && r.alive).count());
        l += &if up == 0 { "0xff0000".into() } else if up == all { "0x00ff00".to_string() } else { let g = up as f32 / all as f32 + 0.7; hex([(all as f32 / up as f32 - g).clamp(0.0, 1.0), g.min(1.0), 0.0]) };
        let a = format!("{up}/{all}");
        l += &a; l += "0xffffff";
        let s = t.score.to_string();
        let pos = if s.len() + 1 > 12usize.saturating_sub(a.len()) { a.len() as i32 - 6 } else { 6 - s.len() as i32 };
        to(&mut l, (26 + pos) as usize); l += &s;
        o += &l; o += "\n";
    }
    if ts.len() > 6 { o += "...\n" }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn proportional_score_names_fit_their_columns_without_spreading_letters() {
        crate::native_font::install("score-column-test",Some(include_bytes!("../plugins/modern-ui/fonts/manrope.ttf")));
        assert!(crate::native_font::enabled());
        let (h,room,size)=(0.06,0.25,(1280,720));
        assert_eq!(score_label("0xff0000Player 1",h,room,size),"Player 1");
        let clipped=score_label(&"W".repeat(80),h,room,size);
        assert!(clipped.ends_with("...") && display_width(&clipped,h,size)<=room);
        assert!(display_width("iii",h,size)<display_width("WWW",h,size));
        crate::native_font::install("",None);
    }
    #[test] fn score_columns_stay_aligned() {
        let r = |n: &str, s, ping| Row { name: n.into(), color: [1.0, 0.0, 0.0], alive: true, score: s, ping, team: 1, active: true, ..Default::default() };
        let t = [TeamRow { id: 1, name: "Team one".into(), color: [0.0, 1.0, 0.0], score: 7 }];
        let o = player_table(&[r("ab", 5, 0.02), r("a much longer name than fits", 1234, 0.105)], &t, 20);
        let l: Vec<String> = o.lines().map(plain).collect();
        assert_eq!(&l[1][31..32], "5"); assert_eq!(&l[1][36..38], "20"); assert!(l[1][39..].starts_with("Team one"), "{:?}", l[1]);
        assert_eq!(&l[2][..19].trim_end().len(), &19usize.min(l[2][..19].trim_end().len()));
        assert_eq!(l[0].find("Ping"), Some(33));
    }
}
