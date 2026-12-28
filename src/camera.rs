//! The original cameras: a port of eCamera.cpp as Armagetron Experimental has it, with its numbers taken from the settings.
use crate::{cfg::Cfg, math::*, settings::Settings, sim::*};

pub const IN: usize = 0; pub const CUSTOM: usize = 1; pub const FREE: usize = 2; pub const FOLLOW: usize = 3; pub const SMART: usize = 4; pub const SERVER: usize = 5; pub const SMART_IN: usize = 6;

/// The player we look at.
#[derive(Clone, Copy)]
pub struct Center { pub i: usize, pub pos: V2, pub dir: V2, pub cam_dir: V2, pub last_dir: V2, pub speed: f64, pub alive: bool, pub watch: bool, pub z: f64, pub skew: f64 }

/// Heights of the arena's walls: they sink when they stand between the camera and the player, and grow again.
#[derive(Default)]
pub struct Rims { pub h: Vec<f64>, last: Vec<f64> }
impl Rims {
    pub fn grow(&mut self, n: usize, full: f64, now: f64) {
        if self.h.len() != n { self.h = vec![full; n]; self.last = vec![now; n] }
        for (h, l) in self.h.iter_mut().zip(&mut self.last) {
            let ts = now - *l;
            if ts < -5.0 { *l = now }
            if ts > 0.0 { *l = now; *h = ((h.max(0.25)) * (1.0 + 10.0 * ts) + 5.0 * ts).min(full) }
        }
    }
    fn block(&mut self, i: usize, limit: f64, now: f64) { self.h[i] = self.h[i].max(0.25).min(limit); self.last[i] = now + 0.2 }
}
fn crossing(o: V2, d: V2, a: V2, b: V2) -> Option<f64> {
    let e = b - a;
    let det = d.cross(e);
    if det.abs() < 1e-12 { return None }
    let s = (a - o).cross(d) / det;
    let t = (a - o).cross(e) / det;
    ((0.0..=1.0).contains(&s) && t > 1e-6 && t < 1.0).then_some(t)
}

pub struct Cam {
    configured: (usize, f64), glance_blend: f64, glance_smooth: f64,
    pub mode: usize, pub pos: V2, pub dir: V2, pub z: f64, pub rise: f64, pub fov: f64, top: V2,
    /// Glances asked for, the newest first: which key (left, right, back, forward) and where it looks.
    asks: Vec<(usize, V2)>, back_home: bool, pub held: [bool; 4], was: [bool; 4],
    c: Center, speed_s: f64, dir_s: V2, pos_l: V2, dir_l: V2, turning: f64, turn_s: f64, control: f64, skew: f64, incam: f64, front: f64, cache: f64, near: f64,
}
/// What the picture is taken with.
pub struct View { pub m: [f32; 16], pub eye: V2, pub z: f64, pub dir: V2 }

impl Cam {
    pub fn new(cfg: &Cfg, set: &Settings, c: Center) -> Cam {
        let mut q = Cam {
            glance_blend: 0.0, glance_smooth: 0.0, configured: (cfg.i("START_CAM_1").clamp(0, 6) as usize, cfg.f("START_FOV_1").clamp(30.0, 160.0)),
            mode: cfg.i("START_CAM_1").clamp(0, 6) as usize, pos: c.pos, dir: c.dir, z: 10.0, rise: 0.0, fov: cfg.f("START_FOV_1").clamp(30.0, 160.0), top: v2(0.0, 0.0),
            asks: vec![], back_home: false, held: [false; 4], was: [false; 4],
            c, speed_s: c.speed, dir_s: c.dir, pos_l: c.pos, dir_l: c.dir, turning: 0.0, turn_s: 0.0, control: 0.0, skew: 0.0, incam: 1.0, front: 0.0, cache: 1.0, near: 0.1,
        };
        if Self::forbidden(set, q.mode) { q.switch(cfg, set) }
        let k = match q.mode { FOLLOW => "FOLLOW", SMART => "SMART", FREE => "FREE", _ => return q };
        let g = |a: &str| cfg.f(&format!("CAMERA_{k}_START_{a}"));
        q.pos = q.pos + q.dir.turn(v2(g("X"), g("Y"))); q.z = g("Z");
        let d = c.pos - q.pos; let l = d.len().max(0.001);
        q.dir = d * (1.0 / l); q.rise = (c.z - q.z) / l;
        q
    }
    /// Apply changed preferences without undoing manual zoom or camera cycling each frame.
    pub fn preferences(&mut self, cfg: &Cfg, set: &Settings, force: bool) {
        let next = (cfg.i("START_CAM_1").clamp(0, 6) as usize, cfg.f("START_FOV_1").clamp(30.0, 160.0));
        if force || next.0 != self.configured.0 {
            self.mode = next.0;
            if Self::forbidden(set, self.mode) { self.switch(cfg, set) }
            self.control = 0.0;
        }
        if force || next.1 != self.configured.1 { self.fov = next.1; }
        self.configured = next;
    }
    fn forbidden(s: &Settings, m: usize) -> bool { [s.no_in, s.no_custom, s.no_free, s.no_follow, s.no_smart, s.no_server, s.no_in][m] }
    /// The next camera the player and the server both allow.
    pub fn switch(&mut self, cfg: &Cfg, set: &Settings) {
        self.near = 0.01; self.control = 0.0;
        for k in 0..12 {
            self.mode = if self.mode == 0 { SERVER } else { self.mode - 1 };
            let mine = k >= 6 || cfg.b(&format!("ALLOW_CAM_1_{}", self.mode));
            if mine && !Self::forbidden(set, self.mode) && self.mode != SMART_IN { break }
        }
        if matches!(self.mode, IN | CUSTOM | SERVER) { self.rise = 0.0 }
        if self.mode == CUSTOM && cfg.f("CAMERA_CUSTOM_TURN_SPEED") <= 0.0 { self.dir = self.c.dir }
        if self.mode == SMART { self.incam = 1.0; self.z += 1.0; self.pos = self.pos + self.dir.turn(v2(-1.0, 0.1)) }
    }
    /// Moving and looking by hand: look left, look up, move left, move forward, move up, zoom.
    pub fn act(&mut self, a: [f64; 6]) {
        let [mut ll, mut lu, mut ml, mf, mut mu, zoom] = a;
        self.control += a.iter().map(|x| x * x).sum::<f64>().sqrt() / 20.0;
        match self.mode {
            IN | SMART_IN => { lu += mu * 2.0; ll += ml; mu = 0.0; ml = 0.0 }
            FOLLOW | SMART => { mu -= lu; ml -= ll; lu = 0.0; ll = 0.0 }
            _ => {}
        }
        self.dir = self.dir + self.dir.turn(v2(0.0, ll * 0.2));
        self.rise += lu / 80.0; self.z = (self.z + mu * 0.25).max(0.1);
        self.pos = self.pos + self.dir * (mf * 0.25) + self.dir.turn(v2(0.0, ml * 0.25));
        self.fov = (self.fov / (1.0 + zoom * 0.1)).clamp(30.0, 160.0);
    }
    /// A key going down or up: a glance looks along the grid from where the player drives, and letting go swings back.
    fn ask(&mut self, cfg: &Cfg, w: &World, k: usize) {
        let way = [v2(0.0, 1.0), v2(0.0, -1.0), v2(-1.0, 0.0), v2(1.0, 0.0)][k];
        let base = |d: V2| w.axes[w.winding(d)].norm();
        self.was[k] = self.held[k];
        if self.held[k] && std::mem::take(&mut self.back_home) { self.asks.retain(|a| a.0 != 3) }
        self.asks.retain(|a| a.0 != k);
        if self.held[k] { self.asks.insert(0, (k, base(if cfg.b("CAMERA_GLANCE_STACKING") { self.dir } else { self.c.dir }).turn(way))) }
        else if k != 3 && self.asks.is_empty() && cfg.b("CAMERA_GLANCE_RETURN") { self.asks.push((3, base(self.c.dir))); self.back_home = true }
    }
    /// One step of the way from `d` to where the glance looks.
    fn swing(cfg: &Cfg, d: V2, to: V2, ts: f64) -> V2 {
        let (near, side) = (d.dot(to), if d.cross(to) < 0.0 { -1.0 } else { 1.0 });
        if near < cfg.f("CAMERA_GLANCE_SNAP") { return to }
        let arc = cfg.f("CAMERA_GLANCE_ANGULAR_VELOCITY") * ts;
        match cfg.i("CAMERA_GLANCE_MODE") {
            0 => if d.cross(to).abs() < arc && near > 0.0 { to } else { d.turn(v2(1.0, side * arc)).norm() },
            1 => { let a = side * near.clamp(-1.0, 1.0).acos() * arc / std::f64::consts::FRAC_PI_2; d.turn(v2(a.cos(), a.sin())) }
            2 => if near > 0.0 { (d + to * arc).norm() } else { d.turn(v2(1.0, side * arc * cfg.f("CAMERA_GLANCE_ANGULAR_VELOCITY_BONUS"))).norm() },
            _ => to,
        }
    }
    fn clamps(&self, cfg: &Cfg, now: f64) -> bool { !cfg.b(if self.mode == SMART && now > -0.5 { "CAMERA_VISIBILITY_LOWER_WALL_SMART" } else { "CAMERA_VISIBILITY_LOWER_WALL" }) }

    /// Makes the player (and what is ahead) visible from `p`: sinks arena walls, or moves the camera round the wall.
    fn bound(&mut self, cfg: &Cfg, w: &World, rims: &mut Rims, now: f64, dt: f64, mut p: V2) -> V2 {
        self.z = self.z.max(0.1);
        if matches!(self.mode, IN | SMART_IN) { return p }
        let smooth = 1.0 / (1.0 + cfg.f("CAMERA_VISIBILITY_CLIP_SPEED") * dt);
        let ahead = self.dir_s.norm() * (self.c.speed * cfg.f("CAMERA_VISIBILITY_EXTENSION"));
        let mut target = self.c.pos;
        if ahead.len() > 0.01 {
            let hit = w.ray(self.c.i, target, ahead, self.cache, now).map_or(self.cache, |h| h.t);
            target = target + ahead * (hit * (1.0 - cfg.f("CAMERA_VISIBILITY_WALL_DISTANCE")));
            self.cache = hit;
        }
        let lower = !self.asks.is_empty() || !self.clamps(cfg, now);
        if !lower {
            let o = 0.01 + 0.1 * self.z;
            p = v2(hold(p.x, w.lo.x + o, w.hi.x - o), hold(p.y, w.lo.y + o, w.hi.y - o));
        }
        for (t, ratio) in [(target, smooth), (self.c.pos, 0.0)] {
            let (o, d) = (self.c.pos, p - t);
            let limit = |k: f64| 0.5 * (0.5 * self.z * k + self.c.z * 2.0 * (1.0 - k));
            if lower {
                for (i, r) in w.rim.iter().enumerate() {
                    if let Some(k) = crossing(o, d, r.0, r.1) { if rims.h[i] > limit(k) * 0.5 { rims.block(i, limit(k), now) } }
                }
            } else { p = around(w, rims, now, p, t, o, d, ratio, &limit) }
        }
        p
    }

    #[allow(clippy::too_many_lines)]
    pub fn step(&mut self, cfg: &Cfg, set: &Settings, w: &World, rims: &mut Rims, c: Center, ts: f64, now: f64, vfov: f64) {
        let f = |n: &str| cfg.f(n);
        self.c = c;
        for k in 0..4 {
            if self.held[k] == self.was[k] { continue }
            self.ask(cfg, w, k);
            // letting go counts at once, so that a short glance can end here
            if !self.held[k] { self.step(cfg, set, w, rims, c, 0.0, now, vfov) }
        }
        let speed = self.speed_s;
        let four = |a: f64, b: f64, c: f64, d: f64, e: f64| (a + speed * c, b + speed * d, e);
        let (mut cback, mut crise, mut cpitch) = if self.mode == SERVER { four(set.sc_back, set.sc_rise, set.sc_back_s, set.sc_rise_s, set.sc_pitch) }
            else { four(f("CAMERA_CUSTOM_BACK"), f("CAMERA_CUSTOM_RISE"), f("CAMERA_CUSTOM_BACK_FROMSPEED"), f("CAMERA_CUSTOM_RISE_FROMSPEED"), f("CAMERA_CUSTOM_PITCH")) };
        if cfg.b("CAMERA_GLANCE_PRESETS") {
            self.glance_blend /= 1.0 + 20.0 * ts;
            self.glance_blend = self.glance_blend.max(self.glance_smooth.abs());
            if self.held[2] { self.glance_blend = 1.0; }
            let blend = if set.no_glance { 0.0 } else { self.glance_blend };
            let (back, rise, pitch) = if set.glance_over || self.mode == SERVER && set.glance_over_sc {
                four(set.sg_back,set.sg_rise,set.sg_back_s,set.sg_rise_s,set.sg_pitch)
            } else { four(f("CAMERA_GLANCE_BACK"),f("CAMERA_GLANCE_RISE"),f("CAMERA_GLANCE_BACK_FROMSPEED"),f("CAMERA_GLANCE_RISE_FROMSPEED"),f("CAMERA_GLANCE_PITCH")) };
            cback += (back-cback)*blend; crise += (rise-crise)*blend; cpitch += (pitch-cpitch)*blend;
            self.glance_smooth = (self.glance_smooth + (self.held[0] as i32-self.held[1] as i32) as f64*20.0*ts)/(1.0+20.0*ts);
        }
        let (mut turn, mut turn180) = (f("CAMERA_CUSTOM_TURN_SPEED"), f("CAMERA_CUSTOM_TURN_SPEED_180"));
        if self.mode == SERVER && set.sc_turn >= 0.0 { turn = set.sc_turn; turn180 = set.sc_turn180 }

        if self.dir_l != c.dir && std::mem::take(&mut self.back_home) { self.asks.retain(|a| a.0 != 3) }
        if self.dir_l.cross(c.dir).abs() > 0.01 { self.turning += 0.5; self.dir_l = c.dir }
        self.cache = (self.cache + ts * f("CAMERA_VISIBILITY_RECOVERY_SPEED")).min(1.0);

        self.speed_s = (self.speed_s + c.speed * ts) / (1.0 + ts);
        if !c.alive && matches!(self.mode, IN | SMART_IN) { self.pos = self.pos - self.dir.turn(v2(5.0, 1.0)); self.z += 2.0; self.mode = cfg.i("START_CAM_1").clamp(1, 5) as usize }
        let k = ts * f("CAMERA_SMART_CENTER_DIR_SMOOTH");
        self.dir_s = (self.dir_s + c.dir * k) * (1.0 / (1.0 + k));
        let cp = c.pos;

        self.control = (self.control / (1.0 + ts * 5.0)).min(10.0);
        self.front /= 1.0 + 4.0 * ts; self.skew /= 1.0 + 2.0 * ts; self.incam /= 1.0 + ts;
        let (mut np, mut nd, mut nz, mut nr) = (self.pos, self.dir, self.z, self.rise);
        let (mut up, mut ud, mut uz, mut ur) = (np, nd, nz, nr);
        self.turning /= 1.0 + 2.0 * ts;
        self.turn_s = ((self.turn_s + 3.0 * self.turning * ts) / (1.0 + ts)).min(5.0);
        self.top = v2(0.0, 0.0);
        let mut bound = false;
        let see = |o: V2, d: V2, m: f64| w.ray(c.i, o, d, m, now).map_or(m, |h| h.t);

        match if c.watch { self.mode } else { FREE } {
            IN | CUSTOM | SERVER | SMART_IN => {
                let inside = matches!(self.mode, IN | SMART_IN);
                np = c.pos;
                if cfg.b("CAMWOBBLE_1") { self.top = c.cam_dir.turn(v2(0.0, -c.skew)); np = c.pos + c.cam_dir.turn(v2(0.0, -c.skew * c.z)) }
                if !inside || self.mode == SMART_IN || cfg.b("CAMCENTER_1") {
                    let k = if inside { f("CAMERA_IN_TURN_SPEED") } else { turn };
                    nd = nd + c.cam_dir * (k * ts);
                    let wrong = -c.cam_dir.dot(nd);
                    if wrong > 0.0 {
                        let mut l = c.last_dir;
                        let ww = -c.cam_dir.dot(l);
                        if ww > 0.0 { l = l + c.cam_dir * (ww / c.cam_dir.dot(c.cam_dir)); if l.len() > 0.0 { l = l * (1.0 / l.len()) } }
                        nd = nd + l * (wrong * ts * k * turn180);
                    }
                }
                if inside {
                    let h = see(np, nd, 0.1);
                    if h < 0.1 { np = np - nd * (see(np, nd * -1.0, (0.1 - h) * 2.0) * 0.5) }
                    nz = c.z; nr = nr.clamp(-2.0, 2.0); up = np; uz = nz;
                    if self.mode == SMART_IN {
                        let dist = (c.speed * 0.2).max(5.0);
                        self.incam += (see(c.pos, c.dir.turn(v2(1.0, -1.0)), dist) + see(c.pos, c.dir.turn(v2(1.0, 1.0)), dist)) * ts / dist;
                        if self.incam > 0.8 && see(c.pos, c.dir, 5.5) > 5.0 { self.mode = SMART; nz = self.z + 0.5; uz = nz; np = self.pos + self.dir.turn(v2(-1.0, 0.1)); up = np }
                    }
                    for _ in 0..3 { let k = nd.dot(c.cam_dir); if k < -0.5001 { nd = (nd - c.cam_dir * (k + 0.5)).norm() } }
                } else {
                    let zoom = if now > 0.0 { 1.0 } else { (f("CAMERA_CUSTOM_ZOOM") * now).exp() };
                    nd = nd.norm();
                    np = np - nd * (cback * zoom); up = up + cp - self.pos_l;
                    nr = cpitch; nz = c.z + crise * zoom;
                }
            }
            SMART if !self.asks.is_empty() => {
                let (b, h) = (f("CAMERA_SMART_GLANCING_BACK"), f("CAMERA_SMART_GLANCING_HEIGHT"));
                np = c.pos + nd * b; nz = h; nr = (c.z - h) / b;
            }
            SMART => {
                let dist = (c.speed * f("CAMERA_SMART_DISTANCESCALE")).max(f("CAMERA_SMART_MIN_DISTANCESCALE"));
                let s = [see(c.pos, c.dir.turn(v2(1.0, -1.0)), dist), see(c.pos, c.dir.turn(v2(1.0, 1.0)), dist)];
                let slow = (c.speed / f("CAMERA_SMART_CYCLESPEED")).clamp(0.01, 1.0);
                let ff = (4.0 * dist - see(c.pos, c.dir, dist * 4.0)) / (3.0 * dist);
                self.front += ff * ff * 4.0 * ts;
                self.skew += (s[0] - s[1]) * ts * slow;
                self.incam += (s[0] + s[1]) * ts / dist;
                let sk = (self.skew.abs() / 5.0).min(1.0);
                let relax = f("CAMERA_SMART_DISTANCE") * (0.15 + 0.1 * self.turn_s - sk * 0.15 - 0.05 * self.front).max(0.05) / slow;
                let mut high = f("CAMERA_SMART_HEIGHT") * vfov / 60.0 * (c.speed * 0.02 + set.speed_mult)
                    * (f("CAMERA_SMART_HEIGHT_EXTRA") + f("CAMERA_SMART_HEIGHT_TURNING") * self.turn_s + f("CAMERA_SMART_HEIGHT_GRINDING") * sk + self.front * f("CAMERA_SMART_HEIGHT_OBSTACLE"));
                let min = f("CAMERA_SMART_MIN_DISTANCE") / 3.0;
                if !c.alive { high += 3.0 }
                let k = ts / relax;
                let rel = self.pos - cp;
                let fr = rel.dot(c.dir);
                let mut turn = k * (1.0 + 0.5 * self.front);
                if rel.cross(c.dir) * fr > 0.0 { turn = -turn }
                if fr > 0.0 { // do not look at the front of the cycle
                    if self.skew.abs() > 1.0 || self.skew * turn > 0.0 { self.skew *= 1.0 + ts }
                    if self.skew.abs() < 1.0 { self.skew -= f("CAMERA_SMART_AVOID_FRONT") * turn }
                    nz += ts * fr.min(2.5) * 0.1;
                }
                np = if now > 0.0 {
                    let p = self.pos + c.dir.turn(v2(0.0, turn * f("CAMERA_SMART_AVOID_FRONT2"))) + c.dir.turn(v2(0.0, -1.0)) * (self.skew * ts * f("CAMERA_SMART_TURN_GRINDING"));
                    (p + cp * k) * (1.0 / (1.0 + k))
                } else { self.pos + rel.turn(v2(-ts * 0.5, ts * 0.5)) };
                if self.control < 0.25 && self.clamps(cfg, now) {
                    bound = true;
                    np = self.bound(cfg, w, rims, now, ts, np);
                }
                nz = (nz + (c.z + high) * k) / (1.0 + k);
                let to = cp - np;
                let d = to.len().max(0.01);
                nd = (self.dir + to * (ts * 5.0)).norm();
                if d < min { let dz = min * min - d * d - 0.5 * self.z * self.z; if dz > 0.0 { nz += dz * ts } }
                nr = (c.z - nz) / nd.dot(to).max(0.0001);
                up = self.pos + cp - self.pos_l;
                if self.incam < 0.7 {
                    if !cfg.b("AUTO_INCAM_1") { nz += ts * (0.7 - self.incam) }
                    else if c.alive && see(c.pos, c.dir, 5.5) > 5.0 { nr = 0.0; ur = 0.0; self.mode = SMART_IN; nd = c.cam_dir; ud = nd }
                }
            }
            FOLLOW => { np = self.pos + cp - self.pos_l; up = np; let d = cp - np; let l = d.len().max(0.01); nd = d * (1.0 / l); nr = (c.z - nz) / l }
            _ => {}
        }
        if let Some(&(_, to)) = self.asks.first() {
            // turn the camera round the point it looks at
            if self.rise >= 0.0 { self.rise = -1.0 }
            if matches!(self.mode, IN | SMART_IN) { self.pos = np; self.dir = Self::swing(cfg, self.dir, to, ts); self.z = nz; self.rise = nr }
            else {
                let k = 5.0 * ts;
                let far = (np - cp).len();
                let fz = far * nr + nz;
                let focus = (self.dir * ((fz - self.z) / self.rise) + self.pos) * (1.0 - k) + self.pos_l * k;
                let t = focus - self.pos;
                let long = t.len() * (1.0 - k) + far * k;
                let t = Self::swing(cfg, t.norm(), to, ts);
                if self.back_home && t.dot(c.dir) >= f(if self.mode == SMART { "CAMERA_GLANCE_RETURN_STOP_SMART" } else { "CAMERA_GLANCE_RETURN_STOP" }) { self.asks.clear(); self.back_home = false }
                self.pos = focus + cp - self.pos_l - t * long; self.dir = t.norm();
                self.z = self.z * (1.0 - k) + nz * k; self.rise = (fz - self.z) / long.max(1e-6);
            }
            self.pos_l = cp;
            if !bound && self.clamps(cfg, now) { self.pos = self.bound(cfg, w, rims, now, ts, self.pos) }
            return
        }
        let a = (-4.0 * self.control).exp();
        let r = 1.0 - a;
        self.pos = np * a + up * r; self.dir = (nd * a + ud * r).norm(); self.z = nz * a + uz * r;
        self.rise = if self.control > 0.01 { nr + (ur - nr) * (-ts / self.control).exp() } else { nr };
        self.pos_l = cp;
        if !bound && self.clamps(cfg, now) { self.pos = self.bound(cfg, w, rims, now, ts, self.pos) }
    }

    pub fn view(&mut self, cfg: &Cfg, w: &World, rims: &mut Rims, now: f64, size: (i32, i32)) -> View {
        if !self.clamps(cfg, now) { self.pos = self.bound(cfg, w, rims, now, 0.0, self.pos) }
        let (p, d) = (self.pos, self.dir);
        self.z = if self.z > 400.0 { 300.0 } else { self.z.max(0.0) };
        self.rise = self.rise.clamp(-100.0, 100.0);
        // how close the picture may start: the height, or the nearest wall for the low cameras
        let mut near = self.z.min((self.pos.x - w.lo.x).min(w.hi.x - self.pos.x).min(self.pos.y - w.lo.y).min(w.hi.y - self.pos.y).max(0.1));
        if self.z < 3.0 { near = near.min(0.1) }
        self.near = (near * 0.3).max(0.0001);
        let aspect = size.0 as f64 / size.1 as f64;
        let x = (aspect / 1.5).max(1.0) * (self.fov.to_radians() * 0.5).tan();
        View { m: matrix(p, self.z, d, self.rise, self.top, x, x / aspect, self.near), eye: p, z: self.z, dir: self.dir }
    }
    /// How far the picture reaches from top to bottom, in degrees.
    pub fn vfov(&self, size: (i32, i32)) -> f64 { let r = (size.0 as f64 / size.1.max(1) as f64).min(5.0 / 3.0); 2.0 * ((self.fov.to_radians() * 0.5).tan() / r).atan().to_degrees() }
    pub fn inside(&self) -> bool { matches!(self.mode, IN | SMART_IN) }
}

/// Pushes the camera sideways until the ray to the player passes beside the wall that blocks it.
#[allow(clippy::too_many_arguments)]
fn around(w: &World, rims: &Rims, now: f64, p: V2, target: V2, o: V2, d: V2, ratio: f64, limit: &dyn Fn(f64) -> f64) -> V2 {
    let mut walls: Vec<(V2, V2, f64)> = w.rim.iter().zip(&rims.h).map(|(r, h)| (r.0, r.1, *h)).collect();
    for c in &w.cyc {
        let (lo, hi) = c.live_range(&w.set, now);
        if lo > hi { continue }
        walls.extend(c.segs.iter().filter(|s| s.d1 > lo).map(|s| (s.a, s.b, 1.0)));
        walls.push((c.tail, c.pos, 1.0));
    }
    let first = walls.iter().enumerate().filter_map(|(i, q)| crossing(o, d, q.0, q.1).filter(|k| *k > 0.02 && q.2 > limit(*k) * 0.5).map(|k| (k, i))).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, i)) = first else { return p };
    let (a, b, _) = walls[i];
    let n = (b - a).norm().turn(v2(0.0, -1.0));
    let side = n.dot(p - a);
    let mut best = (side.abs() * 10.0, p - n * side);
    let mut todo = vec![(i, a, b, 2), (i, b, a, 2)];
    let mut left = 200;
    while let Some((i, p1, p2, deep)) = todo.pop() {
        left -= 1;
        if deep < 0 || left == 0 || (p - p1).dot(target - p1) > 0.0 { continue }
        let n = (target - p1).norm().turn(v2(0.0, -1.0));
        let other = n.dot(p2 - p1);
        let mut on = false;
        for (j, q) in walls.iter().enumerate() {
            if j == i { continue }
            let p3 = if (q.0 - p1).len() < 0.01 { q.1 } else if (q.1 - p1).len() < 0.01 { q.0 } else { continue };
            if n.dot(p3 - p1) * other < 0.0 { on = true; let bend = (p2 - p1).cross(p1 - p3).abs() > 1e-4 * (p1 - p2).len() * (p1 - p3).len(); todo.push((j, p3, p1, deep - bend as i32)) }
        }
        if on { continue }
        let side = n.dot(p - p1) * (1.0 - ratio);
        if side.abs() < best.0 { best = (side.abs(), p - n * side) }
    }
    if best.0 > 0.001 { best.1 } else { p }
}

pub fn matrix(p: V2, z: f64, d: V2, rise: f64, top: V2, x: f64, y: f64, near: f64) -> [f32; 16] {
    let c = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let u = |a: [f64; 3]| { let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-12); a.map(|q| q / l) };
    let f = u([d.x, d.y, rise]);
    let s = u(c(f, [top.x, top.y, 1.0]));
    let t = c(s, f);
    let e = [p.x, p.y, z];
    let mut m = [0f32; 16];
    let row = |v: [f64; 3], k: f64| [v[0] * k, v[1] * k, v[2] * k, -(v[0] * e[0] + v[1] * e[1] + v[2] * e[2]) * k];
    let (rx, ry, rf) = (row(s, 1.0 / x), row(t, 1.0 / y), row(f, 1.0));
    for i in 0..4 {
        m[i * 4] = rx[i] as f32; m[i * 4 + 1] = ry[i] as f32;
        m[i * 4 + 2] = (rf[i] - if i == 3 { 2.0 * near } else { 0.0 }) as f32; // the far end is infinitely far
        m[i * 4 + 3] = rf[i] as f32;
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    fn original() -> Cfg { let mut c = Cfg::new(); c.apply("CAMERA_CUSTOM_BACK 6\nCAMERA_CUSTOM_RISE 4\nCAMERA_CUSTOM_PITCH -.58"); c }
    fn center() -> Center { Center { i: 0, pos: v2(50.0, 50.0), dir: v2(0.0, 1.0), cam_dir: v2(0.0, 1.0), last_dir: v2(1.0, 0.0), speed: 30.0, alive: true, watch: true, z: 0.75, skew: 0.0 } }
    #[test] fn custom_camera_settles_behind_the_player() {
        let (cfg, w) = (original(), { let mut w = World::new(Default::default()); crate::map::load(&mut w, crate::map::SQUARE); w });
        let mut r = Rims::default(); r.grow(4, 10000.0, 0.0);
        let mut c = Cam::new(&cfg, &w.set, center());
        for i in 0..600 { c.step(&cfg, &w.set, &w, &mut r, center(), 1.0 / 60.0, i as f64 / 60.0, 60.0) }
        // 6 + .5 * 30 behind and .75 + 4 + .4 * 30 up
        assert!((c.pos - v2(50.0, 29.0)).len() < 0.05, "{:?}", c.pos);
        assert!((c.z - 16.75).abs() < 0.01 && (c.rise + 0.58).abs() < 1e-6);
    }
    #[test] fn a_glance_swings_round_and_back_at_the_same_distance() {
        let (cfg, w) = (original(), { let mut w = World::new(Default::default()); crate::map::load(&mut w, crate::map::SQUARE); w });
        let mut r = Rims::default(); r.grow(4, 10000.0, 0.0);
        let mut c = Cam::new(&cfg, &w.set, center());
        let mut run = |c: &mut Cam, n: usize| for _ in 0..n { c.step(&cfg, &w.set, &w, &mut r, center(), 1.0 / 60.0, 5.0, 60.0) };
        run(&mut c, 600);
        c.held[0] = true; run(&mut c, 1);
        // 12.566 radians a second, 60 steps a second
        assert!((c.dir.x + (12.566371f64 / 60.0).atan().sin()).abs() < 1e-3, "{:?}", c.dir);
        run(&mut c, 60);
        assert!((c.dir - v2(-1.0, 0.0)).len() < 1e-6 && (c.pos - v2(71.0, 50.0)).len() < 0.05 && (c.z - 16.75).abs() < 0.01 && (c.rise + 0.58).abs() < 1e-3, "{:?} {:?} {} {}", c.pos, c.dir, c.z, c.rise);
        c.held[0] = false; c.held[2] = true;
        run(&mut c, 60);
        assert!((c.dir - v2(0.0, -1.0)).len() < 1e-6 && (c.pos - v2(50.0, 71.0)).len() < 0.05);
        c.held[2] = false; run(&mut c, 60);
        assert!((c.dir - v2(0.0, 1.0)).len() < 0.02 && c.asks.is_empty());
    }
    #[test] fn live_preferences_apply_without_canceling_manual_camera_controls() {
        let mut cfg=original(); let mut set=Settings::default();
        let mut c=Cam::new(&cfg,&set,center());
        c.fov=110.0; c.mode=FOLLOW;
        c.preferences(&cfg,&set,false);
        assert_eq!((c.fov,c.mode),(110.0,FOLLOW));
        cfg.set("START_FOV_1","50"); c.preferences(&cfg,&set,false);
        assert_eq!((c.fov,c.mode),(50.0,FOLLOW));
        c.preferences(&cfg,&set,true); assert_eq!(c.mode,CUSTOM);
        set.no_custom=true; c.preferences(&cfg,&set,true); assert_ne!(c.mode,CUSTOM);
        cfg.set(".CAMERA_SMOOTHING_MS","250");
        assert_eq!(cfg.f("CAMERA_CUSTOM_TURN_SPEED"),4.0);
        cfg.set("CAMERA_CUSTOM_TURN_SPEED","5");
        assert_eq!(cfg.f(".CAMERA_SMOOTHING_MS"),200.0);
    }
    #[test] fn every_camera_stays_finite() {
        let mut cfg = Cfg::new();
        let mut w = World::new(Default::default()); crate::map::load(&mut w, crate::map::SQUARE);
        for m in 0..7 {
            cfg.set("START_CAM_1", &m.to_string());
            let mut r = Rims::default(); r.grow(4, 10000.0, 0.0);
            let mut c = Cam::new(&cfg, &w.set, center());
            for i in 0..900 {
                let mut q = center(); q.pos = v2(50.0, 50.0 + i as f64 * 0.4); if i > 300 { q.dir = v2(1.0, 0.0); q.last_dir = v2(0.0, 1.0) }
                c.held = [i % 200 > 150, false, i % 300 > 280, false];
                c.step(&cfg, &w.set, &w, &mut r, q, 1.0 / 60.0, i as f64 / 60.0 - 2.0, 60.0);
                let v = c.view(&cfg, &w, &mut r, i as f64 / 60.0 - 2.0, (1280, 720));
                assert!(v.m.iter().all(|x| x.is_finite()), "camera {m} step {i}");
            }
        }
    }
}
