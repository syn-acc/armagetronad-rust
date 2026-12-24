//! Plugin-owned sign-ins. Never config, logs, or another application's records.
use crate::win::{wide, H};
use std::ptr::{null_mut, write_volatile};

#[repr(C)]
struct Credential {
    flags: u32, kind: u32, target: *mut u16, comment: *mut u16, written: [u32; 2],
    bytes: u32, blob: *mut u8, persist: u32, count: u32, attributes: H,
    alias: *mut u16, user: *mut u16,
}
#[link(name = "advapi32")] extern "system" {
    fn CredReadW(target: *const u16, kind: u32, flags: u32, out: *mut *mut Credential) -> i32;
    fn CredWriteW(value: *const Credential, flags: u32) -> i32;
    fn CredDeleteW(target: *const u16, kind: u32, flags: u32) -> i32;
    fn CredFree(value: H);
}
fn target(id: &str, key: &str) -> Option<Vec<u16>> {
    (super::pack::id_ok(id) && super::pack::key_ok(key)).then(|| wide(&format!("Retrocycles/plugins/{id}/{key}")))
}
pub fn get(id: &str, key: &str) -> Option<String> {
    let name = target(id, key)?;
    unsafe {
        let mut saved: *mut Credential = null_mut();
        if CredReadW(name.as_ptr(), 1, 0, &mut saved) == 0 || saved.is_null() { return None }
        let c = &*saved;
        let result = if c.bytes <= 2000 && !c.blob.is_null() {
            let b = std::slice::from_raw_parts(c.blob, c.bytes as usize);
            if !b.is_empty() && b.iter().all(u8::is_ascii_graphic) { String::from_utf8(b.to_vec()).ok() } else { None }
        } else { None };
        if !c.blob.is_null() { for i in 0..c.bytes as usize { write_volatile(c.blob.add(i), 0); } }
        CredFree(saved.cast());
        result
    }
}
pub fn put(id: &str, key: &str, value: &str) -> bool {
    let Some(mut name) = target(id, key) else { return false };
    if value.len() > 2000 || !value.bytes().all(|c| c.is_ascii_graphic()) { return false }
    let mut user = wide(id);
    let c = Credential { flags: 0, kind: 1, target: name.as_mut_ptr(), comment: null_mut(), written: [0; 2], bytes: value.len() as u32, blob: value.as_ptr() as *mut u8, persist: 2, count: 0, attributes: null_mut(), alias: null_mut(), user: user.as_mut_ptr() };
    unsafe { CredWriteW(&c, 0) != 0 }
}
pub fn remove(id: &str, key: &str) -> bool {
    let Some(name) = target(id, key) else { return false };
    unsafe { if CredDeleteW(name.as_ptr(), 1, 0) != 0 { return true } }
    // A missing record is already clear. If deletion is denied, invalidate it.
    get(id, key).is_none() || put(id, key, "")
}
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() { if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { out.push(b as char) } else { out += &format!("%{b:02X}") } }
    out
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn records_are_namespaced_and_inputs_are_bounded() {
        assert_ne!(target("one", "account"), target("two", "account"));
        assert!(target("../one", "account").is_none());
        assert!(target("one", "../../other").is_none());
        assert!(!put("one", "account", &"x".repeat(2001)));
        assert!(!put("one", "account", "a\r\nb"));
        assert_eq!(encode("Ellis & +"), "Ellis%20%26%20%2B");
    }
}
