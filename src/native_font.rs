//! The source client's DirectWrite rasterizer: integer pixel sizes and placement,
//! real advances, grayscale coverage, and no filtered/scaled bitmap glyphs.
use std::{cell::RefCell, collections::HashMap, ffi::c_void, io::Write, path::PathBuf};
use crate::{gl::Gl, render::{Renderer, T, C4}};

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Metric { pub advance: i32, pub ascent: i32, pub left: i32, pub top: i32, pub width: i32, pub height: i32 }
extern "C" {
    fn rcl_font_open(path: *const u16) -> *mut c_void;
    fn rcl_font_close(face: *mut c_void);
    fn rcl_font_units(face: *mut c_void, code: u32, out: *mut i32) -> i32;
    fn rcl_font_raster(face: *mut c_void, code: u32, pixels: i32, out: *mut Metric, alpha: *mut u8) -> i32;
}
struct Face { ptr: *mut c_void, path: PathBuf, units: [[i32;3];256] }
impl Drop for Face { fn drop(&mut self) { unsafe { rcl_font_close(self.ptr) }; let _ = std::fs::remove_file(&self.path); } }
#[derive(Default)]
struct State { key: String, generation: u64, face: Option<Face>, fixed: HashMap<(u8,i32),u8> }
thread_local! { static FONT: RefCell<State> = RefCell::new(State::default()); }

/// Files are private to this process and retained until DirectWrite releases them.
/// Switching a preset with the same font does not recreate or rerasterize it.
pub fn install(key: &str, bytes: Option<&[u8]>) {
    FONT.with(|state| {
        let mut state = state.borrow_mut();
        if state.key == key { return }
        state.face = None; state.fixed.clear(); state.key = key.into(); state.generation += 1;
        let Some(bytes) = bytes.filter(|b| b.len() <= 4*1024*1024) else { return };
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        for attempt in 0..20 {
            let path = std::env::temp_dir().join(format!("rcl-font-{}-{stamp}-{}-{attempt}.ttf", std::process::id(), state.generation));
            let Ok(mut file) = std::fs::OpenOptions::new().write(true).create_new(true).open(&path) else { continue };
            let written = file.write_all(bytes).is_ok(); drop(file);
            let ptr = if written { unsafe { rcl_font_open(crate::win::wide(&path.to_string_lossy()).as_ptr()) } } else { std::ptr::null_mut() };
            if ptr.is_null() { let _ = std::fs::remove_file(&path); eprintln!("Plugin font could not be opened by DirectWrite."); return }
            let units=std::array::from_fn(|code| { let mut m=[1,1,1]; unsafe { rcl_font_units(ptr,code as u32,m.as_mut_ptr()); } m });
            state.face = Some(Face { ptr, path, units });
            eprintln!("Plugin font: DirectWrite, native-pixel grayscale glyphs.");
            return;
        }
    });
}
pub fn enabled() -> bool { FONT.with(|s| s.borrow().face.is_some()) }
fn generation() -> u64 { FONT.with(|s| s.borrow().generation) }
pub fn pixels(height: f32, viewport: i32) -> u8 { (height * viewport as f32 * 0.4).round().clamp(1.0,96.0) as u8 }
pub fn measure(code: u8, pixels: u8) -> Option<Metric> {
    FONT.with(|s| {
        let s = s.borrow(); let face = s.face.as_ref()?;
        let [advance,ascent,em]=face.units[code as usize];
        Some(Metric {advance:(advance as f64*pixels as f64/em.max(1) as f64).round().max(1.0) as i32,
            ascent:(ascent as f64*pixels as f64/em.max(1) as f64).round() as i32,..Default::default()})
    })
}
pub fn advance(code: u8, height: f32, size: (i32,i32)) -> f32 {
    measure(code,pixels(height,size.1)).map_or(0.0,|m| m.advance as f32 * 2.0 / size.0.max(1) as f32)
}
pub fn width(text: &str, height: f32, size: (i32,i32)) -> f32 {
    text.lines().map(|s| s.chars().map(|c| advance(if c as u32 <= 255 {c as u8} else {b'?'},height,size)).sum::<f32>()).fold(0.0,f32::max)
}
pub fn fixed_height(height: f32, cell: f32, size: (i32,i32)) -> f32 {
    let key=(pixels(height,size.1),(cell*size.0 as f32*0.5).floor().max(1.0) as i32);
    let cached=FONT.with(|s| s.borrow().fixed.get(&key).copied());
    let p=cached.unwrap_or_else(|| {
        let mut p=key.0;
        while p>1 && (32..=255).any(|c| measure(c,p).is_some_and(|m| m.advance>key.1)) {p-=1;}
        FONT.with(|s| s.borrow_mut().fixed.insert(key,p)); p
    });
    p as f32/(size.1.max(1) as f32*0.4)
}
fn raster(code: u8, pixels: u8) -> Option<(Metric,Vec<u8>)> {
    FONT.with(|s| {
        let s = s.borrow(); let face = s.face.as_ref()?;
        let mut m = Metric::default(); let mut alpha = vec![0;256*256];
        if unsafe { rcl_font_raster(face.ptr,code as u32,pixels as i32,&mut m,alpha.as_mut_ptr()) } == 0 { return None }
        alpha.truncate((m.width*m.height) as usize); Some((m,alpha))
    })
}

const SIDE: i32 = 1024;
// At most 16 MiB of RGBA glyph coverage, matching the source renderer. Existing atlas allocations
// never move while frame commands still refer to them.
const PAGES: usize = 4;
struct Page { tex: u32, x: i32, y: i32, row: i32 }
#[derive(Clone, Copy)]
struct Glyph { metric: Metric, tex: u32, x: i32, y: i32 }
#[derive(Default)]
pub struct Cache { generation: u64, pages: Vec<Page>, glyphs: HashMap<(u8,u8),Glyph> }
impl Cache {
    pub fn clear(&mut self, gl: &Gl) {
        for page in self.pages.drain(..) { unsafe { (gl.DeleteTextures)(1,&page.tex) } }
        self.glyphs.clear(); self.generation = generation();
    }
    fn get(&mut self, gl: &Gl, code: u8, pixels: u8) -> Option<Glyph> {
        if self.generation != generation() { self.clear(gl) }
        if let Some(g) = self.glyphs.get(&(code,pixels)) { return Some(*g) }
        let (metric,alpha) = raster(code,pixels)?;
        if alpha.is_empty() { let g = Glyph {metric,tex:0,x:0,y:0}; self.glyphs.insert((code,pixels),g); return Some(g) }
        let (w,h) = (metric.width+2,metric.height+2);
        if let Some(p) = self.pages.last_mut() { if p.x+w>SIDE { p.x=0;p.y+=p.row;p.row=0; } }
        if self.pages.last().is_none_or(|p| p.y+h>SIDE) {
            if self.pages.len()>=PAGES { return None }
            let mut tex=0;
            unsafe {
                (gl.GenTextures)(1,&mut tex); (gl.BindTexture)(0xDE1,tex);
                let empty: Vec<u8> = (0..SIDE*SIDE).flat_map(|_| [255,255,255,0]).collect();
                (gl.TexImage2D)(0xDE1,0,0x8058,SIDE,SIDE,0,0x1908,0x1401,empty.as_ptr().cast());
                for param in [0x2800,0x2801] { (gl.TexParameteri)(0xDE1,param,0x2600); }
                for param in [0x2802,0x2803] { (gl.TexParameteri)(0xDE1,param,0x812F); }
            }
            self.pages.push(Page {tex,x:0,y:0,row:0});
        }
        let p=self.pages.last_mut()?;
        let g=Glyph {metric,tex:p.tex,x:p.x+1,y:p.y+1};
        unsafe {
            (gl.BindTexture)(0xDE1,p.tex); (gl.PixelStorei)(0xCF5,1);
            let rgba: Vec<u8> = alpha.iter().flat_map(|a| [255,255,255,*a]).collect();
            (gl.TexSubImage2D)(0xDE1,0,g.x,g.y,metric.width,metric.height,0x1908,0x1401,rgba.as_ptr().cast());
            (gl.PixelStorei)(0xCF5,4);
        }
        p.x+=w; p.row=p.row.max(h); self.glyphs.insert((code,pixels),g); Some(g)
    }
}
impl Renderer {
    pub fn native_glyph(&mut self, code: u8, left: f32, top: f32, height: f32, colour: C4) -> bool {
        if !enabled() { return false }
        let Some(g) = self.native_font.get(&self.gl,code,pixels(height,self.size.1)) else { return false };
        if g.tex==0 { return true }
        let m=g.metric;
        let x=((left+1.0)*self.size.0 as f32*0.5).round()+m.left as f32;
        let y=((1.0-top)*self.size.1 as f32*0.5).round()+m.ascent as f32+m.top as f32;
        let (l,r)=(2.0*x/self.size.0 as f32-1.0,2.0*(x+m.width as f32)/self.size.0 as f32-1.0);
        let (t,b)=(1.0-2.0*y/self.size.1 as f32,1.0-2.0*(y+m.height as f32)/self.size.1 as f32);
        let (u,v,du,dv)=(g.x as f32/SIDE as f32,g.y as f32/SIDE as f32,m.width as f32/SIDE as f32,m.height as f32/SIDE as f32);
        self.flat(T::None); self.mode.tex=g.tex;
        self.quad([[l,t,0.0,u,v],[l,b,0.0,u,v+dv],[r,b,0.0,u+du,v+dv],[r,t,0.0,u+du,v]],colour);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_font_has_native_sizes_coverage_and_real_advances() {
        install("native-font-test",Some(include_bytes!("../plugins/modern-ui/fonts/manrope.ttf")));
        assert!(enabled());
        for size in [12,16,26,52,93] {
            let (m,alpha)=raster(b'M',size).unwrap();
            assert!(m.width>0 && m.width<=96 && m.height>0);
            assert!(alpha.iter().any(|a| *a>0 && *a<255));
            assert!(measure(b'M',size).unwrap().advance > measure(b'i',size).unwrap().advance);
            assert_eq!(m.advance,measure(b'M',size).unwrap().advance);
        }
        assert_eq!(pixels(0.11,600),26);
        assert_eq!(pixels(0.065,600),16);
        let path=FONT.with(|s| s.borrow().face.as_ref().unwrap().path.clone());
        install("",None); assert!(!enabled()); assert!(!path.exists(),"released fonts are removed");
    }
}
