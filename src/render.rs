//! Drawing: one list of coloured, textured triangles and lines, sent in a single buffer per picture.
use crate::{arena::{Arena, Model}, gl::*, math::V2, tex};
use std::collections::HashMap;

pub type C4 = [f32; 4];
pub const WHITE: C4 = [1.0; 4];

/// The original pictures.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum T { None, Font, FontX, FontS, Floor, FloorA, FloorB, Rim, Wall, Sky, Shadow, Title }
const GROUP: [usize; 12] = [2, 3, 3, 3, 0, 0, 0, 1, 1, 0, 0, 3];
/// How a piece is drawn.
#[derive(Clone, Copy, PartialEq)]
pub struct Mode { pub tex: u32, pub add: bool, pub test: bool, pub write: bool, pub near: bool, pub line: bool, pub world: bool }
struct Cmd { m: Mode, wide: bool, first: i32, count: i32 }

const VS: &str = "#version 120\nattribute vec3 p;attribute vec2 u;attribute vec4 c;uniform mat4 m;varying vec2 t;varying vec4 q;void main(){t=u;q=c;gl_Position=m*vec4(p,1.);}\0";
const FS: &str = "#version 120\nuniform sampler2D s;varying vec2 t;varying vec4 q;void main(){gl_FragColor=texture2D(s,t)*q;}\0";

pub struct Renderer {
    pub native_font: crate::native_font::Cache,
    pub gl: Gl, u_m: i32, tex: [u32; 12], cyc: HashMap<[u8; 3], [u32; 2]>, art: [(i32, i32, Vec<u8>); 2],
    v: Vec<f32>, cmd: Vec<Cmd>, pub mode: Mode, pub size: (i32, i32), off: u32, filter: [i32; 4], plug: HashMap<(String, String), u32>,
    pub models: [Model; 3],
    /// what a plugin says about the arena; where the camera is; letters over a pale ground are dark
    pub arena: Option<std::rc::Rc<Arena>>, pub eye: V2, pub ink: bool, smooth_font: bool,
}
/// The pictures, and whether each repeats sideways and upwards.
static PICTURES: [(T, &[u8], bool, bool); 11] = [
    (T::Font, include_bytes!("tex/font.png"), true, false), (T::FontX, include_bytes!("tex/font_extra.png"), true, false), (T::FontS, include_bytes!("tex/font_s.png"), true, false),
    (T::Floor, include_bytes!("tex/floor.png"), true, true), (T::FloorA, include_bytes!("tex/floor_a.png"), true, true), (T::FloorB, include_bytes!("tex/floor_b.png"), true, true),
    (T::Rim, include_bytes!("tex/rim_wall.png"), true, false), (T::Wall, include_bytes!("tex/dir_wall.png"), true, false), (T::Sky, include_bytes!("tex/sky.png"), true, true),
    (T::Shadow, include_bytes!("tex/shadow.png"), false, false), (T::Title, include_bytes!("tex/title.jpg"), false, false),
];
static ART: [&[u8]; 2] = [include_bytes!("tex/cycle_body.png"), include_bytes!("tex/cycle_wheel.png")];
static SHAPES: [&str; 3] = [include_str!("models/cycle_body.mod"), include_str!("models/cycle_rear.mod"), include_str!("models/cycle_front.mod")];
/// Reads an old style .mod file: position, texture place and smooth normal of every corner. None when a line in it is wrong.
pub fn model(t: &str) -> Option<Model> {
    let (mut v, mut f) = (vec![], vec![]);
    for l in t.lines() {
        let n = || l.split_whitespace().skip(1).map(|x| x.parse::<f32>().ok().filter(|x| x.abs() < 1e4)).collect::<Option<Vec<_>>>();
        if l.starts_with('v') { let n = n()?; if n.len() != 4 { return None } v.push([n[1], n[2], n[3]]) }
        if l.starts_with('f') { let n = n()?; if n.len() != 3 || n.iter().any(|x| *x < 1.0) { return None } f.push([n[0] as usize - 1, n[1] as usize - 1, n[2] as usize - 1]) }
        if v.len() > 3000 || f.len() > 3000 { return None }
    }
    if f.iter().flatten().any(|i| *i >= v.len()) { return None }
    let ext = |k: usize| v.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[k]), a.1.max(p[k])));
    let (x, z) = (ext(0), ext(2));
    let mut n = vec![[0f32; 3]; v.len()];
    for t in &f {
        let d = |a: usize, b: usize| [v[b][0] - v[a][0], v[b][1] - v[a][1], v[b][2] - v[a][2]];
        let q = unit(cross(d(t[0], t[1]), d(t[0], t[2])));
        for &i in t { for k in 0..3 { n[i][k] += q[k] } }
    }
    Some(f.iter().map(|t| t.map(|i| { let (p, q) = (v[i], unit(n[i])); [p[0], p[1], p[2], (p[0] - x.0) / (x.1 - x.0), (z.1 - p[2]) / (z.1 - z.0), q[0], q[1], q[2]] })).collect())
}
pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn unit(a: [f32; 3]) -> [f32; 3] { let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-12); a.map(|x| x / l) }

impl Renderer {
    /// Waits until the picture is really drawn, for measuring.
    pub fn wait(&self) { unsafe { (self.gl.Finish)() } }
    pub fn new() -> Result<Renderer, String> {
        let gl = Gl::load()?;
        unsafe {
            let p = (gl.CreateProgram)();
            for (k, s) in [(0x8B31, VS), (0x8B30, FS)] {
                let sh = (gl.CreateShader)(k);
                (gl.ShaderSource)(sh, 1, &s.as_ptr(), std::ptr::null());
                (gl.CompileShader)(sh);
                (gl.AttachShader)(p, sh);
            }
            for (i, n) in ["p\0", "u\0", "c\0"].iter().enumerate() { (gl.BindAttribLocation)(p, i as u32, n.as_ptr()); (gl.EnableVertexAttribArray)(i as u32) }
            (gl.LinkProgram)(p);
            let mut ok = 0; (gl.GetProgramiv)(p, 0x8B82, &mut ok);
            if ok == 0 { return Err("This graphics driver did not accept the shaders.".into()) }
            (gl.UseProgram)(p);
            let u_m = (gl.GetUniformLocation)(p, "m\0".as_ptr());
            let mut vbo = 0; (gl.GenBuffers)(1, &mut vbo); (gl.BindBuffer)(0x8892, vbo);
            for (i, n, o) in [(0, 3, 0usize), (1, 2, 12), (2, 4, 20)] { (gl.VertexAttribPointer)(i, n, 0x1406, 0, 36, o as *const _) }
            (gl.PixelStorei)(0xD05, 1);
            let mut tex = [0; 12]; (gl.GenTextures)(12, tex.as_mut_ptr());
            let get = |b: &[u8]| tex::decode(b).ok_or("Windows could not decode the game's pictures.".to_string());
            let art = [get(ART[0])?, get(ART[1])?];
            let r = Renderer { gl, u_m, tex, cyc: HashMap::new(), art, v: vec![], cmd: vec![], mode: Mode { tex: 0, add: false, test: false, write: false, near: false, line: false, world: false }, size: (1, 1), off: 0, filter: [0; 4], plug: HashMap::new(),
                models: SHAPES.map(|m| model(m).unwrap_or_default()), arena: None, eye: V2::default(), ink: false, smooth_font: false, native_font: Default::default() };
            r.upload(tex[0], &(1, 1, vec![255; 4]), true, true);
            for (t, b, s, v) in PICTURES { r.upload(tex[t as usize], &get(b)?, s, v) }
            Ok(r)
        }
    }
    fn upload(&self, t: u32, p: &(i32, i32, Vec<u8>), s: bool, v: bool) {
        let g = &self.gl;
        unsafe {
            (g.BindTexture)(0xDE1, t);
            (g.TexParameteri)(0xDE1, 0x2802, if s { 0x2901 } else { 0x812F }); (g.TexParameteri)(0xDE1, 0x2803, if v { 0x2901 } else { 0x812F });
            (g.TexImage2D)(0xDE1, 0, 0x8058, p.0, p.1, 0, 0x80E1, 0x1401, p.2.as_ptr().cast());
            (g.GenerateMipmap)(0xDE1);
        }
    }
    /// A plugin's picture in place of one of the original's, in the order of plug::look::PICTURES; None: the original again.
    pub fn skin(&mut self, i: usize, p: Option<tex::Picture>) {
        if i >= PICTURES.len() { let i = i - PICTURES.len(); if let Some(p) = p.or_else(|| tex::decode(ART[i])) { self.art[i] = p; self.cyc.clear() } return }
        let (t, b, s, v) = PICTURES[i];
        if let Some(p) = p.or_else(|| tex::decode(b)) { self.upload(self.tex[t as usize], &p, s, v) }
    }
    /// The pictures of the two large sets of letters, a plugin's or the original's.
    pub fn fonts(&self, p: [Option<tex::Picture>; 2]) -> Option<[tex::Picture; 2]> { let [a, b] = p; Some([a.or_else(|| tex::decode(PICTURES[0].1))?, b.or_else(|| tex::decode(PICTURES[1].1))?]) }
    /// A plugin's bike in place of the original's, or that one again.
    pub fn shape(&mut self, i: usize, m: Option<Model>) { self.models[i] = m.or_else(|| model(SHAPES[i])).unwrap_or_default() }
    /// A picture a plugin draws itself; kept until its plugin stops.
    pub fn picture(&mut self, plugin: &str, name: &str, file: &[u8]) -> u32 {
        let k = (plugin.to_string(), name.to_string());
        if let Some(t) = self.plug.get(&k) { return *t }
        let mut t = 0;
        if let Ok(p) = crate::plug::pack::png(file) { unsafe { (self.gl.GenTextures)(1, &mut t) } self.upload(t, &p, false, false); self.set_filter(t, 0x2703) }
        self.plug.insert(k, t);
        t
    }
    pub fn forget(&mut self) { for (_, t) in self.plug.drain() { unsafe { (self.gl.DeleteTextures)(1, &t) } } }
    /// Texture filters by the original's groups: floor, wall, object, font. Same numbers as TEXTURE_MODE_n.
    pub fn filters(&mut self, f: [i32; 4]) {
        if f == self.filter { return }
        self.filter = f;
        self.cyc.clear();
        for i in 1..12 { self.set_filter(self.tex[i], f[GROUP[i]]) }
        self.font_sampling(self.smooth_font);
    }
    /// Downsample a metrics-based atlas with coverage filtering; the stock
    /// console font and the player's saved texture settings remain independent.
    pub fn font_sampling(&mut self, smooth: bool) {
        self.smooth_font = smooth;
        for i in [T::Font, T::FontX] { self.set_filter(self.tex[i as usize], if smooth { 0x2703 } else { self.filter[3] }); }
    }
    fn set_filter(&self, t: u32, f: i32) {
        let f = if f < 0x2600 { 0x2601 } else { f };
        unsafe { (self.gl.BindTexture)(0xDE1, t); (self.gl.TexParameteri)(0xDE1, 0x2801, f); (self.gl.TexParameteri)(0xDE1, 0x2800, if f == 0x2600 || f == 0x2700 { 0x2600 } else { 0x2601 }) }
    }
    pub fn off(&self, group: usize) -> bool { self.filter[group] < 0 }
    pub fn t(&self, t: T) -> u32 { self.tex[if self.filter[GROUP[t as usize]] < 0 && t != T::Font { 0 } else { t as usize }] }
    /// Body and wheel pictures with the see-through parts filled with the player's colour.
    pub fn cycle_art(&mut self, c: [f32; 3]) -> [u32; 2] {
        let k = c.map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8);
        if let Some(t) = self.cyc.get(&k) { return *t }
        unsafe {
            if self.cyc.len() > 60 { for (_, t) in self.cyc.drain() { (self.gl.DeleteTextures)(2, t.as_ptr()) } }
            let mut t = [0; 2]; (self.gl.GenTextures)(2, t.as_mut_ptr());
            for (id, a) in t.iter().zip(&self.art) {
                let mut p = a.clone();
                for q in p.2.chunks_mut(4) { let a = q[3] as u32; for i in 0..3 { q[i] = ((a * q[i] as u32 + (255 - a) * k[2 - i] as u32) >> 8) as u8 } q[3] = 255 }
                self.upload(*id, &p, true, true); self.set_filter(*id, self.filter[2]);
            }
            self.cyc.insert(k, t);
            t
        }
    }

    // ---- putting pieces together ----
    /// Flat drawing in screen places from -1 to 1.
    pub fn flat(&mut self, t: T) { self.mode = Mode { tex: self.t(t), add: false, test: false, write: false, near: false, line: false, world: false } }
    pub fn world(&mut self, t: T) { self.mode = Mode { tex: self.t(t), add: false, test: true, write: true, near: false, line: false, world: true } }
    fn begin(&mut self, wide: bool, n: i32) {
        if let Some(c) = self.cmd.last_mut() { if c.m == self.mode && c.wide == wide { c.count += n; return } }
        self.cmd.push(Cmd { m: self.mode, wide, first: self.v.len() as i32 / 9, count: n });
    }
    pub fn tri(&mut self, p: [[f32; 5]; 3], c: [C4; 3]) {
        self.mode.line = false; self.begin(false, 3);
        for i in 0..3 { self.v.extend(p[i]); self.v.extend(c[i]) }
    }
    pub fn quad4(&mut self, p: [[f32; 5]; 4], c: [C4; 4]) { self.tri([p[0], p[1], p[2]], [c[0], c[1], c[2]]); self.tri([p[0], p[2], p[3]], [c[0], c[2], c[3]]) }
    pub fn quad(&mut self, p: [[f32; 5]; 4], c: C4) { self.quad4(p, [c; 4]) }
    pub fn line(&mut self, a: [f32; 3], b: [f32; 3], c: C4, d: C4, wide: bool) {
        self.mode.line = true; self.begin(wide, 2);
        for (p, c) in [(a, c), (b, d)] { self.v.extend(p); self.v.extend([0.0; 2]); self.v.extend(c) }
    }
    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: C4) { self.flat(T::None); self.quad([[x0, y0, 0.0, 0.0, 0.0], [x1, y0, 0.0, 1.0, 0.0], [x1, y1, 0.0, 1.0, 1.0], [x0, y1, 0.0, 0.0, 1.0]], c) }

    /// Sends everything collected since the last picture. `shot` returns the pixels, bottom row first.
    pub fn frame(&mut self, m: &[f32; 16], shot: bool) -> Vec<u8> {
        let g = &self.gl;
        let (w, h) = self.size;
        let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0f32];
        let mut px = vec![];
        unsafe {
            if shot && self.off == 0 {
                (g.GenFramebuffers)(1, &mut self.off);
                let mut rb = [0; 2]; (g.GenRenderbuffers)(2, rb.as_mut_ptr());
                (g.BindFramebuffer)(0x8D40, self.off);
                for (r, f, at) in [(rb[0], 0x8058, 0x8CE0), (rb[1], 0x81A6, 0x8D00)] { (g.BindRenderbuffer)(0x8D41, r); (g.RenderbufferStorage)(0x8D41, f, w, h); (g.FramebufferRenderbuffer)(0x8D40, at, 0x8D41, r) }
            }
            (g.BindFramebuffer)(0x8D40, if shot { self.off } else { 0 });
            (g.Viewport)(0, 0, w, h);
            (g.DepthMask)(1); (g.ClearColor)(0.0, 0.0, 0.0, 1.0); (g.Clear)(0x4100);
            (g.BufferData)(0x8892, (self.v.len() * 4) as isize, self.v.as_ptr().cast(), 0x88E0);
            (g.Enable)(0xBE2); (g.DepthFunc)(0x203); (g.PolygonOffset)(-2.0, -5.0);
            let mut last: Option<Mode> = None;
            for c in &self.cmd {
                let n = c.m;
                let new = |f: fn(&Mode) -> u32| last.as_ref().map(f) != Some(f(&n));
                if new(|m| m.tex) { (g.BindTexture)(0xDE1, n.tex) }
                if new(|m| m.add as u32) { (g.BlendFunc)(0x302, if n.add { 1 } else { 0x303 }) }
                if new(|m| m.test as u32) { if n.test { (g.Enable)(0xB71) } else { (g.Disable)(0xB71) } }
                if new(|m| m.write as u32) { (g.DepthMask)(n.write as u8) }
                if new(|m| m.near as u32) { if n.near { (g.Enable)(0x8037) } else { (g.Disable)(0x8037) } }
                if new(|m| m.world as u32) { (g.UniformMatrix4fv)(self.u_m, 1, 0, if n.world { m.as_ptr() } else { id.as_ptr() }) }
                if c.wide { (g.LineWidth)(2.0); (g.Enable)(0xB20) }
                (g.DrawArrays)(if n.line { 1 } else { 4 }, c.first, c.count);
                if c.wide { (g.LineWidth)(1.0); (g.Disable)(0xB20) }
                last = Some(n);
            }
            if shot { px = vec![0; (w * h * 3) as usize]; (g.ReadPixels)(0, 0, w, h, 0x1907, 0x1401, px.as_mut_ptr()) }
        }
        self.v.clear(); self.cmd.clear();
        px
    }
    /// Remembers how much is drawn, so that a trial can be taken back.
    pub fn mark(&self) -> (usize, usize, i32) { (self.v.len(), self.cmd.len(), self.cmd.last().map_or(0, |c| c.count)) }
    pub fn back(&mut self, m: (usize, usize, i32)) { self.v.truncate(m.0); self.cmd.truncate(m.1); if let Some(c) = self.cmd.last_mut() { c.count = m.2 } }
}
