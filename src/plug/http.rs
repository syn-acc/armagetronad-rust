//! HTTPS by Windows itself (WinHTTP), and its SHA-256 and ECDSA. Redirects, cookies and sign-ins are off.
use crate::win::{wide, H};
use std::{ptr::null, ptr::null_mut, time::{Duration, Instant}};

#[link(name = "winhttp")] extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> H;
    fn WinHttpConnect(s: H, host: *const u16, port: u16, r: u32) -> H;
    fn WinHttpOpenRequest(c: H, verb: *const u16, path: *const u16, v: *const u16, refer: *const u16, accept: *const *const u16, flags: u32) -> H;
    fn WinHttpSetOption(h: H, o: u32, b: *const u32, n: u32) -> i32;
    fn WinHttpSetTimeouts(h: H, a: i32, b: i32, c: i32, d: i32) -> i32;
    fn WinHttpSendRequest(r: H, head: *const u16, hn: u32, body: *const u8, n: u32, total: u32, ctx: usize) -> i32;
    fn WinHttpReceiveResponse(r: H, x: H) -> i32;
    fn WinHttpQueryHeaders(r: H, what: u32, name: *const u16, b: *mut u32, n: *mut u32, i: *mut u32) -> i32;
    fn WinHttpReadData(r: H, b: *mut u8, n: u32, got: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: H) -> i32;
}
#[link(name = "bcrypt")] extern "system" {
    fn BCryptOpenAlgorithmProvider(h: *mut H, id: *const u16, p: *const u16, f: u32) -> i32;
    fn BCryptCloseAlgorithmProvider(h: H, f: u32) -> i32;
    fn BCryptCreateHash(a: H, h: *mut H, o: *mut u8, on: u32, s: *const u8, sn: u32, f: u32) -> i32;
    fn BCryptHashData(h: H, b: *const u8, n: u32, f: u32) -> i32;
    fn BCryptFinishHash(h: H, o: *mut u8, n: u32, f: u32) -> i32;
    fn BCryptDestroyHash(h: H) -> i32;
    fn BCryptImportKeyPair(a: H, i: H, kind: *const u16, k: *mut H, b: *const u8, n: u32, f: u32) -> i32;
    fn BCryptVerifySignature(k: H, pad: H, hash: *const u8, hn: u32, sig: *const u8, sn: u32, f: u32) -> i32;
    fn BCryptDestroyKey(k: H) -> i32;
}
#[link(name = "shell32")] extern "system" { fn ShellExecuteW(h: H, op: *const u16, f: *const u16, p: *const u16, d: *const u16, show: i32) -> H; }
/// Opens a site in the player's browser. Only for addresses that start with https://.
pub fn browse(url: &str) { if url.starts_with("https://") { unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(url).as_ptr(), null(), null(), 1); } } }

struct Handle(H);
impl Drop for Handle { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }

/// `host` may be "localhost:port", which goes there without encryption, if RCL_PLUGINS_DEV is set: for makers and tests.
/// `post` is JSON text. The answer's status and body; None when there was none in time, or more than `most` bytes.
pub fn request(host: &str, path: &str, post: Option<&str>, token: &str, most: usize, secs: u64) -> Option<(u32, Vec<u8>)> {
    request_kind(host, path, post, token, most, secs, if post.is_some() { 1 } else { 0 })
}
/// 0 GET, 1 JSON POST, 2 form POST, 3 DELETE. The caller validates the host.
pub fn request_kind(host: &str, path: &str, post: Option<&str>, token: &str, most: usize, secs: u64, kind: u8) -> Option<(u32, Vec<u8>)> {
    if kind > 3 { return None }
    let end = Instant::now() + Duration::from_secs(secs);
    let (name, port, safe) = match host.strip_prefix("localhost:") { Some(p) => { std::env::var_os("RCL_PLUGINS_DEV")?; ("127.0.0.1", p.parse().ok()?, false) } None => (host, 443, true) };
    let mut head = String::from("Accept: application/json\r\n");
    if post.is_some() { head += if kind == 2 { "Content-Type: application/x-www-form-urlencoded\r\n" } else { "Content-Type: application/json\r\n" } }
    if !token.is_empty() { head += &format!("Authorization: Bearer {token}\r\n") }
    unsafe {
        let s = Handle(WinHttpOpen(wide("RCL").as_ptr(), if safe { 4 } else { 1 }, null(), null(), 0));
        if s.0.is_null() { return None }
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 1000 * secs.min(15) as i32);
        let c = Handle(WinHttpConnect(s.0, wide(name).as_ptr(), port, 0));
        if c.0.is_null() { return None }
        let r = Handle(WinHttpOpenRequest(c.0, wide(if kind == 3 { "DELETE" } else if post.is_some() { "POST" } else { "GET" }).as_ptr(), wide(path).as_ptr(), null(), null(), null(), if safe { 0x800000 } else { 0 }));
        // cookies, redirects and sign-ins off
        if r.0.is_null() || WinHttpSetOption(r.0, 63, &7, 4) == 0 { return None }
        let (h, b) = (wide(&head), post.unwrap_or("").as_bytes());
        if WinHttpSendRequest(r.0, h.as_ptr(), h.len() as u32 - 1, b.as_ptr(), b.len() as u32, b.len() as u32, 0) == 0 || WinHttpReceiveResponse(r.0, null_mut()) == 0 { return None }
        let (mut code, mut n) = (0u32, 4u32);
        if WinHttpQueryHeaders(r.0, 19 | 0x20000000, null(), &mut code, &mut n, null_mut()) == 0 { return None }
        let (mut o, mut buf) = (vec![], [0u8; 16384]);
        loop {
            let mut got = 0;
            if Instant::now() > end || WinHttpReadData(r.0, buf.as_mut_ptr(), buf.len() as u32, &mut got) == 0 { return None }
            if got == 0 { return Some((code, o)) }
            o.extend_from_slice(&buf[..got as usize]);
            if o.len() > most { return None }
        }
    }
}
pub fn sha256(b: &[u8]) -> Option<[u8; 32]> {
    unsafe {
        let (mut a, mut h, mut o) = (null_mut(), null_mut(), [0u8; 32]);
        if BCryptOpenAlgorithmProvider(&mut a, wide("SHA256").as_ptr(), null(), 0) != 0 { return None }
        let ok = BCryptCreateHash(a, &mut h, null_mut(), 0, null(), 0, 0) == 0 && BCryptHashData(h, b.as_ptr(), b.len() as u32, 0) == 0 && BCryptFinishHash(h, o.as_mut_ptr(), 32, 0) == 0;
        if !h.is_null() { BCryptDestroyHash(h); }
        BCryptCloseAlgorithmProvider(a, 0);
        ok.then_some(o)
    }
}
/// ECDSA over P-256: 64 bytes of signature and of public key, by the SHA-256 of `b`.
pub fn signed(b: &[u8], sig: &[u8], key: &[u8]) -> bool {
    let Some(hash) = sha256(b).filter(|_| sig.len() == 64 && key.len() == 64) else { return false };
    let blob: Vec<u8> = 0x31534345u32.to_le_bytes().into_iter().chain(32u32.to_le_bytes()).chain(key.iter().copied()).collect();
    unsafe {
        let (mut a, mut k) = (null_mut(), null_mut());
        if BCryptOpenAlgorithmProvider(&mut a, wide("ECDSA_P256").as_ptr(), null(), 0) != 0 { return false }
        let ok = BCryptImportKeyPair(a, null_mut(), wide("ECCPUBLICBLOB").as_ptr(), &mut k, blob.as_ptr(), blob.len() as u32, 0) == 0 && BCryptVerifySignature(k, null_mut(), hash.as_ptr(), 32, sig.as_ptr(), 64, 0) == 0;
        if !k.is_null() { BCryptDestroyKey(k); }
        BCryptCloseAlgorithmProvider(a, 0);
        ok
    }
}
pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
pub fn unhex(s: &str) -> Option<Vec<u8>> { if s.len() % 2 != 0 || !s.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) { return None } (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect() }

/// One plugin of the shared list.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry { pub id: String, pub name: String, pub version: String, pub author: String, pub summary: String, pub sha: String, pub size: usize, pub reviewed: bool }
#[derive(Clone, Default, Debug)]
pub struct List { pub serial: f64, pub all: Vec<Entry> }
const URL: &str = "raw.githubusercontent.com/syn-acc/rcl-plugins/main";
const KEY: &str = "53033f1cb929fc1b411ad962618c1afe6295626c717003132dcc82f845248aad3c8a0e828bb1f831d2c0a32e2a73bced2cf941d2dcd131aec383a0d09893fead";
/// Where the list is and whose signature it carries. No settings file has a say in it; a test may name a stand-in on this PC.
fn source() -> (String, String) { match (std::env::var("RCL_PLUGINS_URL"), std::env::var("RCL_PLUGINS_KEY")) { (Ok(u), Ok(k)) if u.starts_with("localhost:") => (u, k), _ => (URL.into(), KEY.into()) } }
fn fetch(path: &str, most: usize, secs: u64) -> Option<Vec<u8>> { let u = source().0; let (h, p) = u.split_once('/').unwrap_or((&u, "")); request(h, &format!("/{p}{}{path}", if p.is_empty() { "" } else { "/" }), None, "", most, secs).filter(|r| r.0 == 200).map(|r| r.1) }
impl List {
    /// Reads the file; None unless the signature holds. An entry that makes no sense is left out.
    pub fn read(b: &[u8]) -> Option<List> { Self::check(b, &unhex(&source().1)?) }
    fn check(b: &[u8], key: &[u8]) -> Option<List> {
        use super::{json::Json, pack::*};
        const TAG: &[u8] = b"RCL plugins 1 ";
        let rest = b.strip_prefix(TAG)?;
        if rest.get(128) != Some(&b'\n') { return None }
        let (sig, text) = (unhex(std::str::from_utf8(&rest[..128]).ok()?)?, &rest[129..]);
        if !signed(&[TAG, text].concat(), &sig, key) { return None }
        let j = Json::parse(text)?;
        let mut o = List { serial: match j.get("serial") { Json::Num(n) => *n, _ => return None }, all: vec![] };
        for e in j.get("plugins").list().iter().take(2000) {
            let s = |k: &str, n: usize| plain(e.get(k).str(), n);
            let x = Entry { id: s("id", 40), name: s("name", 40), version: s("version", 30), author: s("author", 80), summary: s("summary", 160), sha: s("sha256", 64), size: e.get("size").num() as usize, reviewed: *e.get("ranked") == Json::Bool(true) };
            if matches!(e.get("api"), Json::Num(n) if *n == API || *n == 5.0 || *n == 4.0 || *n == 3.0 || *n == 2.0) && id_ok(&x.id) && version(&x.version).is_some() && unhex(&x.sha).is_some_and(|h| h.len() == 32) && (1..=8_000_000).contains(&x.size) && !o.all.iter().any(|y| y.id == x.id) { o.all.push(x) }
        }
        o.all.sort_by_key(|e| e.name.to_lowercase());
        Some(o)
    }
    /// The newest list, and its file; never one older than what we have.
    pub fn get(serial: f64) -> Result<(List, Vec<u8>), String> {
        let b = fetch("list.txt", 1 << 20, 10).ok_or("The plugin list did not answer.")?;
        List::read(&b).filter(|l| l.serial >= serial).map(|l| (l, b)).ok_or("The plugin list is not signed as it should be, so it was not used.".into())
    }
}
impl Entry {
    pub fn get(&self) -> Result<Vec<u8>, String> {
        let b = fetch(&format!("packages/{}-{}.rclp", self.id, self.version), self.size, 60).ok_or(format!("{} could not be downloaded.", self.name))?;
        if b.len() == self.size && sha256(&b).is_some_and(|h| hex(&h) == self.sha) { Ok(b) } else { Err(format!("{} is not what the list says it is, so it was not installed.", self.name)) }
    }
}
/// Written beside its place, then moved there: never half a file.
pub fn write(p: &std::path::Path, b: &[u8]) -> bool { let t = p.with_extension("part"); std::fs::write(&t, b).is_ok() && std::fs::rename(&t, p).is_ok() }

#[cfg(test)]
mod tests {
    use super::*;
    /// The list that is out there today, as signed on 2026-12-23.
    const LIST: &[u8] = include_bytes!("test/list.txt");
    #[test] fn only_the_signed_list_counts() {
        let key = unhex(KEY).unwrap();
        assert_eq!(hex(&sha256(b"abc").unwrap()), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(List::check(LIST, &key).unwrap().serial, 1.0);
        for i in [20, 140, 150, LIST.len() - 2] { let mut b = LIST.to_vec(); b[i] ^= 1; assert!(List::check(&b, &key).is_none(), "{i}") }
        let mut k = key.clone(); k[3] ^= 1; assert!(List::check(LIST, &k).is_none());
        for n in [0, 14, 100, 142, 143] { assert!(List::check(&LIST[..n], &key).is_none()) }
    }
}
