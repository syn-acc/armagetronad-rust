//! The few Windows calls we need, declared by hand so there is no dependency.
#![allow(non_snake_case, clippy::upper_case_acronyms)]
use std::ffi::c_void;
pub type H = *mut c_void;
#[repr(C)] pub struct WNDCLASSW { pub style: u32, pub proc_: extern "system" fn(H, u32, usize, isize) -> isize, pub a: i32, pub b: i32, pub inst: H, pub icon: H, pub cursor: H, pub brush: H, pub menu: *const u16, pub name: *const u16 }
#[repr(C)] #[derive(Default, Clone, Copy)] pub struct RECT { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }
#[repr(C)] pub struct MSG { pub h: H, pub m: u32, pub w: usize, pub l: isize, pub t: u32, pub x: i32, pub y: i32, pub p: u32 }
#[repr(C)] pub struct PFD { pub size: u16, pub ver: u16, pub flags: u32, pub kind: u8, pub color: u8, pub x: [u8; 13], pub depth: u8, pub stencil: u8, pub aux: u8, pub layer: u8, pub res: u8, pub m: [u32; 3] }
#[repr(C)] pub struct WAVEFMT { pub tag: u16, pub ch: u16, pub rate: u32, pub bps: u32, pub align: u16, pub bits: u16, pub extra: u16 }
#[repr(C)] pub struct WAVEHDR { pub data: *mut i16, pub len: u32, pub rec: u32, pub user: usize, pub flags: u32, pub loops: u32, pub next: usize, pub res: usize }
#[link(name = "user32")] extern "system" {
    pub fn RegisterClassW(c: *const WNDCLASSW) -> u16;
    pub fn CreateWindowExW(ex: u32, c: *const u16, t: *const u16, s: u32, x: i32, y: i32, w: i32, h: i32, p: H, m: H, i: H, l: H) -> H;
    pub fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn PeekMessageW(m: *mut MSG, h: H, a: u32, b: u32, r: u32) -> i32;
    pub fn TranslateMessage(m: *const MSG) -> i32;
    pub fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32;
    pub fn DispatchMessageW(m: *const MSG) -> isize;
    pub fn GetDC(h: H) -> H;
    pub fn ClipCursor(r: *const RECT) -> i32;
    pub fn GetForegroundWindow() -> H;
    pub fn ClientToScreen(h: H, p: *mut RECT) -> i32;
    pub fn GetKeyState(k: i32) -> i16;
    pub fn GetClientRect(h: H, r: *mut RECT) -> i32;
    pub fn GetWindowRect(h: H, r: *mut RECT) -> i32;
    pub fn AdjustWindowRect(r: *mut RECT, s: u32, m: i32) -> i32;
    pub fn LoadCursorW(i: H, n: usize) -> H;
    pub fn LoadIconW(i: H, n: usize) -> H;
    pub fn SetProcessDPIAware() -> i32;
    pub fn GetSystemMetrics(i: i32) -> i32;
    pub fn SetWindowLongPtrW(h: H, i: i32, v: isize) -> isize;
    pub fn SetWindowPos(h: H, a: H, x: i32, y: i32, w: i32, hh: i32, f: u32) -> i32;
    pub fn MonitorFromWindow(h: H, f: u32) -> H;
    pub fn ShowWindow(h: H, n: i32) -> i32;
    pub fn GetMonitorInfoW(h: H, m: *mut i32) -> i32;
    pub fn EnumDisplaySettingsW(d: *const u16, n: u32, m: *mut u16) -> i32;
    pub fn OpenClipboard(h: H) -> i32;
    pub fn GetClipboardData(f: u32) -> H;
    pub fn CloseClipboard() -> i32;
    pub fn MessageBoxW(h: H, t: *const u16, c: *const u16, f: u32) -> i32;
}
#[link(name = "gdi32")] extern "system" {
    pub fn ChoosePixelFormat(d: H, p: *const PFD) -> i32;
    pub fn SetPixelFormat(d: H, i: i32, p: *const PFD) -> i32;
    pub fn SwapBuffers(d: H) -> i32;
}
#[link(name = "opengl32")] extern "system" {
    pub fn wglCreateContext(d: H) -> H;
    pub fn wglMakeCurrent(d: H, c: H) -> i32;
    pub fn wglGetProcAddress(n: *const u8) -> H;
}
#[link(name = "kernel32")] extern "system" {
    pub fn GetModuleHandleW(n: *const u16) -> H;
    pub fn GetCurrentProcess() -> H;
    pub fn TerminateProcess(p: H, code: u32) -> i32;
    pub fn GetProcAddress(m: H, n: *const u8) -> H;
    pub fn GetLocalTime(t: *mut [u16; 8]);
    pub fn GlobalLock(h: H) -> *const u16;
    pub fn GlobalUnlock(h: H) -> i32;
}
#[link(name = "dwmapi")] extern "system" { fn DwmSetWindowAttribute(h: H, a: u32, v: *const i32, n: u32) -> i32; }
#[link(name = "winmm")] extern "system" {
    pub fn waveOutOpen(h: *mut H, d: u32, f: *const WAVEFMT, c: usize, i: usize, fl: u32) -> u32;
    pub fn waveOutPrepareHeader(h: H, w: *mut WAVEHDR, s: u32) -> u32;
    pub fn waveOutWrite(h: H, w: *mut WAVEHDR, s: u32) -> u32;
    pub fn timeBeginPeriod(p: u32) -> u32;
}
/// Windows says 59 or 119 for a monitor of 59.94 or 119.88 Hz, and 0 or 1 when it does not know.
fn rate(hz: u32) -> u32 { match hz { 0 | 1 => 60, 23 | 29 | 47 | 59 | 74 | 99 | 119 | 143 | 164 | 239 | 359 => hz + 1, _ => hz } }
/// Pictures a second for a monitor of `hz`: three to each of its own, or what `MAX_FPS` asks for, at the nearest multiple. 0: no limit.
pub fn pace(most: f64, hz: u32) -> f64 {
    let hz = hz as f64;
    if most < 0.0 { 0.0 } else if most < 1.0 { hz * 3.0 } else { hz * (most / hz).round().max(1.0) }
}
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

pub enum In { Key(u32, u16, bool), Char(char), Close, Blur, Focus, /// the mouse, from the bottom at -1 to the top at 1; only while a plugin wants it in the menus
    Mouse(f32, f32) }
use std::cell::RefCell;
thread_local! { static SHIFT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn shift() -> bool { SHIFT.with(|s| s.get()) }
thread_local! { pub static INPUT: RefCell<Vec<In>> = const { RefCell::new(vec![]) }; }
/// Does anybody want to know where the mouse is?
pub static MOUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
extern "system" fn proc_(h: H, m: u32, w: usize, l: isize) -> isize {
    let push = |i| INPUT.with(|q| q.borrow_mut().push(i));
    let code = (l >> 16 & 0x1ff) as u16; // where the key sits, whatever its letter
    // mouse buttons are keys with codes of their own
    let button = |n: u16, d: bool| push(In::Key(0, 0x200 + n, d));
    // Shift is followed through its own messages
    if w == 0x10 && matches!(m, 0x100 | 0x101) { SHIFT.with(|s| s.set(m == 0x100)) } else if m == 8 { SHIFT.with(|s| s.set(false)) }
    match m {
        0x10 => { push(In::Close); return 0 }                                   // WM_CLOSE
        0x100 | 0x104 => { if l & (1 << 30) == 0 { push(In::Key(w as u32, code, true)) } if m == 0x100 || w == 0x79 || w == 13 { return 0 } }
        0x101 | 0x105 => push(In::Key(w as u32, code, false)),
        // the menus repeat a held key themselves
        0x102 if l & (1 << 30) != 0 => return 0,
        0x102 => { if let Some(c) = char::from_u32(w as u32) { push(In::Char(c)) } return 0 }
        0x200 if MOUSE.load(std::sync::atomic::Ordering::Relaxed) => {
            let mut r = RECT::default(); unsafe { GetClientRect(h, &mut r); }
            if r.b > 0 && r.r > 0 { push(In::Mouse((l as i16) as f32 * 2.0 / r.r as f32 - 1.0, 1.0 - ((l >> 16) as i16) as f32 * 2.0 / r.b as f32)) }
        }
        0x201 | 0x202 => button(1, m == 0x201),
        0x204 | 0x205 => button(3, m == 0x204),
        0x207 | 0x208 => button(2, m == 0x207),
        0x20A => { let n = if (w >> 16) as i16 > 0 { 4 } else { 5 }; button(n, true); button(n, false) }
        0x106 if w == 13 => return 0,
        8 => push(In::Blur),
        7 => push(In::Focus),
        0x14 => return 1,
        _ => {}
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

pub struct Window { pub h: H, pub dc: H, full: Option<RECT> }
const STYLE: u32 = 0x00CF0000; // WS_OVERLAPPEDWINDOW
impl Window {
    pub fn open(title: &str, w: i32, h: i32, visible: bool) -> Result<Window, String> {
        unsafe {
            SetProcessDPIAware();
            timeBeginPeriod(1);
            let inst = GetModuleHandleW(std::ptr::null());
            let (cn, n) = (wide("rclrust"), std::ptr::null_mut());
            let c = WNDCLASSW { style: 0x23, proc_, a: 0, b: 0, inst, icon: LoadIconW(inst, 1), cursor: LoadCursorW(n, 32512), brush: n, menu: std::ptr::null(), name: cn.as_ptr() };
            RegisterClassW(&c);
            let mut r = RECT { l: 0, t: 0, r: w, b: h };
            AdjustWindowRect(&mut r, STYLE, 0);
            let (ww, hh) = (r.r - r.l, r.b - r.t);
            let (x, y) = ((GetSystemMetrics(0) - ww) / 2, (GetSystemMetrics(1) - hh) / 2);
            let win = CreateWindowExW(0, cn.as_ptr(), wide(title).as_ptr(), STYLE | if visible { 0x10000000 } else { 0 }, x.max(0), y.max(0), ww, hh, n, n, inst, n);
            if win.is_null() { return Err("Windows would not open a window.".into()) }
            let dc = GetDC(win);
            let mut p: PFD = std::mem::zeroed();
            p.size = std::mem::size_of::<PFD>() as u16; p.ver = 1; p.flags = 0x25; p.color = 32;
            let f = ChoosePixelFormat(dc, &p);
            if f == 0 || SetPixelFormat(dc, f, &p) == 0 { return Err("No OpenGL pixel format.".into()) }
            let gl = wglCreateContext(dc);
            if gl.is_null() || wglMakeCurrent(dc, gl) == 0 { return Err("OpenGL did not start. Is the graphics driver installed?".into()) }
            Ok(Window { h: win, dc, full: None })
        }
    }
    pub fn pump(&self) -> Vec<In> {
        unsafe {
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, 1) != 0 { TranslateMessage(&m); DispatchMessageW(&m); }
        }
        INPUT.with(|q| std::mem::take(&mut *q.borrow_mut()))
    }
    pub fn post(&self, k: &str) {
        // without this mark a release would write its letter again
        const UP: isize = 0xC000_0000;
        let (kind, rest) = k.split_at(1);
        unsafe {
            if kind == "t" { for c in rest.encode_utf16() { PostMessageW(self.h, 0x102, c as usize, 0); } }
            else if let Ok(v) = rest.parse::<usize>() {
                // k: a key by its number (n: the same, let go); d and u: down and up by position
                match kind { "m" => PostMessageW(self.h, 0x200, 0, v as isize), "b" => PostMessageW(self.h, v as u32, 0, 0), "n" => PostMessageW(self.h, 0x101, v, UP), "d" => PostMessageW(self.h, 0x100, 0, (v << 16) as isize), "u" => PostMessageW(self.h, 0x101, 0, (v << 16) as isize | UP), _ => PostMessageW(self.h, 0x100, v, 0) };
            }
        }
    }
    pub fn size(&self) -> (i32, i32) { let mut r = RECT::default(); unsafe { GetClientRect(self.h, &mut r); } (r.r, r.b) }
    /// Away at once, without the fading Windows does.
    pub fn hide(&self) { unsafe { DwmSetWindowAttribute(self.h, 3, &1, 4); ShowWindow(self.h, 0); } }
    /// How often the monitor the window is on shows a new picture, in Hz.
    pub fn hz(&self) -> u32 {
        // the monitor with its name behind the ten numbers, and what it is set to
        let (mut mi, mut dm) = ([0i32; 26], [0u16; 110]);
        mi[0] = 104; dm[34] = 220;
        unsafe { if GetMonitorInfoW(MonitorFromWindow(self.h, 2), mi.as_mut_ptr()) == 0 || EnumDisplaySettingsW(mi[10..].as_ptr().cast(), !0, dm.as_mut_ptr()) == 0 { return 60 } }
        rate(dm[92] as u32 | (dm[93] as u32) << 16)
    }
    pub fn fullscreen(&mut self) {
        unsafe {
            if let Some(r) = self.full.take() {
                SetWindowLongPtrW(self.h, -16, (STYLE | 0x10000000) as isize);
                SetWindowPos(self.h, std::ptr::null_mut(), r.l, r.t, r.r - r.l, r.b - r.t, 0x24);
            } else {
                let mut r = RECT::default();
                GetWindowRect(self.h, &mut r);
                self.full = Some(r);
                let mut mi = [0i32; 10]; mi[0] = 40;
                GetMonitorInfoW(MonitorFromWindow(self.h, 2), mi.as_mut_ptr());
                SetWindowLongPtrW(self.h, -16, 0x90000000u32 as isize);
                SetWindowPos(self.h, std::ptr::null_mut(), mi[1], mi[2], mi[3] - mi[1], mi[4] - mi[2], 0x24);
            }
        }
    }
    pub fn resize(&self, w: i32, h: i32) {
        if self.full.is_some() { return }
        unsafe { let mut r = RECT { l: 0, t: 0, r: w, b: h }; AdjustWindowRect(&mut r, STYLE, 0); SetWindowPos(self.h, std::ptr::null_mut(), 0, 0, r.r - r.l, r.b - r.t, 0x16); }
    }
    /// Keeps the mouse inside the window while it is in front.
    pub fn hold(&self, on: bool) {
        unsafe {
            if !on { ClipCursor(std::ptr::null()); return }
            // Windows lets go by itself when another window comes to the front
            if GetForegroundWindow() != self.h { return }
            let (w, h) = self.size();
            let mut r = RECT::default();
            ClientToScreen(self.h, &mut r);
            (r.r, r.b) = (r.l + w, r.t + h);
            ClipCursor(&r);
        }
    }
    pub fn is_full(&self) -> bool { self.full.is_some() }
}
pub fn paste() -> String {
        let mut s = String::new();
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 { return s }
            let h = GetClipboardData(13);
            if !h.is_null() {
                let p = GlobalLock(h);
                if !p.is_null() {
                    let mut i = 0;
                    while i < 200 && *p.add(i) != 0 { if let Some(c) = char::from_u32(*p.add(i) as u32) { if !c.is_control() { s.push(c) } } i += 1 }
                    GlobalUnlock(h);
                }
            }
            CloseClipboard();
        }
        s
}
pub fn ctrl() -> bool { unsafe { GetKeyState(0x11) < 0 } }
pub fn alt() -> bool { unsafe { GetKeyState(0x12) < 0 } }
pub fn alert(s: &str) { unsafe { MessageBoxW(std::ptr::null_mut(), wide(s).as_ptr(), wide("RCL").as_ptr(), 0x10); } }

/// Ends the program at once, without waiting for the sound and the graphics driver to tidy up. Everything must be saved by now.
pub fn end() -> ! { unsafe { TerminateProcess(GetCurrentProcess(), 0); } std::process::exit(0) }
pub fn clock() -> (u32, u32) { let mut t = [0u16; 8]; unsafe { GetLocalTime(&mut t) } (t[4] as u32, t[5] as u32) }

#[cfg(test)]
mod tests {
    #[test] fn pictures_come_in_multiples_of_the_monitor() {
        use super::{pace, rate};
        for (says, hz) in [(119, 120), (120, 120), (59, 60), (143, 144), (165, 165), (0, 60)] { assert_eq!(rate(says), hz); assert_eq!(pace(0.0, rate(says)), hz as f64 * 3.0) }
        assert_eq!([240.0, 300.0, 299.0, 1000.0, 30.0, -1.0].map(|m| pace(m, 120)), [240.0, 360.0, 240.0, 960.0, 120.0, 0.0]);
    }
}
