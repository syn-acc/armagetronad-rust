//! OpenGL entry points, loaded at start.
#![allow(non_snake_case)]
use crate::win::*;
use std::ffi::c_void;
macro_rules! gl { ($($n:ident($($a:ty),*) $(-> $r:ty)?;)*) => {
    pub struct Gl { $(pub $n: unsafe extern "system" fn($($a),*) $(-> $r)?,)* }
    impl Gl { pub fn load() -> Result<Gl, String> { Ok(Gl { $($n: {
        let p = find(concat!("gl", stringify!($n), "\0"));
        if p.is_null() { return Err(format!("This graphics driver has no gl{} (OpenGL 3.0 is needed).", stringify!($n))) }
        unsafe { std::mem::transmute::<H, unsafe extern "system" fn($($a),*) $(-> $r)?>(p) }
    },)* }) } }
} }
fn find(n: &str) -> H {
    unsafe {
        let p = wglGetProcAddress(n.as_ptr());
        if (p as isize) > 3 || (p as isize) < -1 { return p }
        GetProcAddress(GetModuleHandleW(wide("opengl32.dll").as_ptr()), n.as_ptr())
    }
}
type P = *const c_void;
gl! {
    Viewport(i32, i32, i32, i32); Finish(); Clear(u32); ClearColor(f32, f32, f32, f32); Enable(u32); Disable(u32); BlendFunc(u32, u32); DepthMask(u8); DepthFunc(u32); PolygonOffset(f32, f32); LineWidth(f32);
    DrawArrays(u32, i32, i32); GenTextures(i32, *mut u32); DeleteTextures(i32, *const u32); BindTexture(u32, u32); TexParameteri(u32, u32, i32); GenerateMipmap(u32);
    TexImage2D(u32, i32, i32, i32, i32, i32, u32, u32, P); ReadPixels(i32, i32, i32, i32, u32, u32, *mut u8); PixelStorei(u32, i32);
    TexSubImage2D(u32, i32, i32, i32, i32, i32, u32, u32, P);
    GenBuffers(i32, *mut u32); BindBuffer(u32, u32); BufferData(u32, isize, P, u32);
    CreateShader(u32) -> u32; ShaderSource(u32, i32, *const *const u8, *const i32); CompileShader(u32);
    CreateProgram() -> u32; AttachShader(u32, u32); BindAttribLocation(u32, u32, *const u8); LinkProgram(u32); GetProgramiv(u32, u32, *mut i32); UseProgram(u32);
    GetUniformLocation(u32, *const u8) -> i32; UniformMatrix4fv(i32, i32, u8, *const f32);
    EnableVertexAttribArray(u32); VertexAttribPointer(u32, i32, u32, u8, i32, P);
    GenFramebuffers(i32, *mut u32); BindFramebuffer(u32, u32);
    GenRenderbuffers(i32, *mut u32); BindRenderbuffer(u32, u32); RenderbufferStorage(u32, u32, i32, i32); FramebufferRenderbuffer(u32, u32, u32, u32);
}
pub fn vsync(on: bool) {
    let p = find("wglSwapIntervalEXT\0");
    if !p.is_null() { unsafe { std::mem::transmute::<H, extern "system" fn(i32) -> i32>(p)(on as i32); } }
}
