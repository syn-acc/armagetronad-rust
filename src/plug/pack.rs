//! A plugin's package: a zip, or a maker's own folder, held to the rules of PLUGINS.md. Nothing in it is trusted.
use super::json::Json;
use std::collections::BTreeMap;

pub const API: f64 = 6.0;
const MOST_FILES: usize = 512;
const MOST_PACKED: usize = 8_000_000;
const MOST_UNPACKED: usize = 32_000_000;
pub type Files = BTreeMap<String, Vec<u8>>;
type R<T> = Result<T, String>;

// ---- zip ----
struct Bits<'a> { b: &'a [u8], at: usize, bit: u32, n: u32 }
impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<u32> {
        while self.n < n { self.bit |= (*self.b.get(self.at)? as u32) << self.n; self.at += 1; self.n += 8 }
        let v = self.bit & ((1u32 << n) - 1); self.bit >>= n; self.n -= n;
        Some(v)
    }
    fn sym(&mut self, h: &Huff) -> Option<usize> {
        let (mut code, mut first, mut at) = (0usize, 0usize, 0usize);
        for l in 1..16 { code |= self.take(1)? as usize; let c = h.0[l] as usize; if code < first + c { return Some(h.1[at + code - first] as usize) } at += c; first = (first + c) << 1; code <<= 1 }
        None
    }
}
struct Huff([u16; 16], Vec<u16>);
impl Huff {
    fn new(l: &[u8]) -> Option<Huff> {
        let mut n = [0u16; 16]; for x in l { n[*x as usize] += 1 } n[0] = 0;
        let mut left = 1i32; for c in &n[1..] { left = left * 2 - *c as i32; if left < 0 { return None } }
        let mut v = vec![]; for k in 1..16 { for (i, x) in l.iter().enumerate() { if *x == k { v.push(i as u16) } } }
        Some(Huff(n, v))
    }
}
/// Unpacks deflate data that has to come out at exactly `size` bytes.
fn inflate(b: &[u8], size: usize) -> Option<Vec<u8>> {
    const LB: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const DB: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    let (mut s, mut o) = (Bits { b, at: 0, bit: 0, n: 0 }, Vec::with_capacity(size.min(1 << 20)));
    loop {
        let last = s.take(1)?;
        let (lit, dist) = match s.take(2)? {
            0 => {
                s.bit = 0; s.n = 0;
                let h = b.get(s.at..s.at + 4)?; let n = u16::from_le_bytes([h[0], h[1]]);
                if n != !u16::from_le_bytes([h[2], h[3]]) { return None }
                let d = b.get(s.at + 4..s.at + 4 + n as usize)?; s.at += 4 + n as usize;
                if o.len() + d.len() > size { return None }
                o.extend_from_slice(d);
                if last == 1 { break }
                continue;
            }
            1 => { let mut l = [8u8; 288]; l[144..256].fill(9); l[256..280].fill(7); (Huff::new(&l)?, Huff::new(&[5; 30])?) }
            2 => {
                let (n, d, c) = (s.take(5)? as usize + 257, s.take(5)? as usize + 1, s.take(4)? as usize + 4);
                let mut l = [0u8; 19];
                for k in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].iter().take(c) { l[*k] = s.take(3)? as u8 }
                let h = Huff::new(&l)?;
                let mut l: Vec<u8> = vec![];
                while l.len() < n + d { match s.sym(&h)? { k @ 0..=15 => l.push(k as u8), 16 => { let v = *l.last()?; let r = s.take(2)? as usize + 3; l.resize(l.len() + r, v) } k => { let r = if k == 17 { s.take(3)? as usize + 3 } else { s.take(7)? as usize + 11 }; l.resize(l.len() + r, 0) } } }
                if l.len() != n + d || n > 286 { return None }
                (Huff::new(&l[..n])?, Huff::new(&l[n..])?)
            }
            _ => return None,
        };
        loop {
            match s.sym(&lit)? {
                k @ 0..=255 => { if o.len() >= size { return None } o.push(k as u8) }
                256 => break,
                k => {
                    let k = k - 257;
                    let e = if !(8..28).contains(&k) { 0 } else { k as u32 / 4 - 1 };
                    let n = *LB.get(k)? as usize + s.take(e)? as usize;
                    let k = s.sym(&dist)?;
                    let d = *DB.get(k)? as usize + s.take(if k < 4 { 0 } else { k as u32 / 2 - 1 })? as usize;
                    if d > o.len() || o.len() + n > size { return None }
                    for _ in 0..n { o.push(o[o.len() - d]) }
                }
            }
        }
        if last == 1 { break }
    }
    if o.len() == size { Some(o) } else { None }
}
fn crc32(b: &[u8]) -> u32 {
    let t: [u32; 256] = std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }));
    !b.iter().fold(!0u32, |c, x| t[((c ^ *x as u32) & 255) as usize] ^ (c >> 8))
}
/// One part of a path; not one of the names Windows takes for devices either.
/// A name that Windows takes as a plain file's: no hidden file, no way up, no device.
pub fn part_ok(p: &str) -> bool {
    if p.is_empty() || p.starts_with('.') || p.ends_with('.') { return false }
    let s = p.split('.').next().unwrap_or("").trim_end().to_ascii_lowercase();
    !(["con", "prn", "aux", "nul"].contains(&&*s) || s.len() == 4 && (s.starts_with("com") || s.starts_with("lpt")) && s.as_bytes()[3].is_ascii_digit())
}
fn name_ok(n: &str) -> bool { n.len() <= 100 && n.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-./".contains(&c)) && n.split('/').all(part_ok) }

pub fn unzip(b: &[u8]) -> R<Files> {
    if b.len() > MOST_PACKED { return Err("the package is larger than 8 MB".into()) }
    let bad = || "the package is damaged".to_string();
    let u16 = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize).ok_or_else(bad);
    let u32 = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize).ok_or_else(bad);
    let end = (0..=b.len().saturating_sub(22)).rev().take(65536).find(|i| b[*i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let n = u16(end + 10)?;
    let mut at = u32(end + 16)?;
    if u16(end + 4)? != 0 || u16(end + 6)? != 0 || u16(end + 8)? != n { return Err(bad()) }
    if n > MOST_FILES { return Err("the package has more than 512 files".into()) }
    let (mut o, mut seen, mut total) = (Files::new(), std::collections::BTreeSet::new(), 0);
    for _ in 0..n {
        if at > end || !b[at..end].starts_with(b"PK\x01\x02") { return Err(bad()) }
        let (flags, method, crc, packed, size, name, local) = (u16(at + 8)?, u16(at + 10)?, u32(at + 16)?, u32(at + 20)?, u32(at + 24)?, u16(at + 28)?, u32(at + 42)?);
        let next = at + 46 + name + u16(at + 30)? + u16(at + 32)?;
        if next > end { return Err(bad()) }
        let name = String::from_utf8_lossy(&b[at + 46..at + 46 + name]).into_owned();
        at = next;
        // a folder's own entry
        if size == 0 && name.strip_suffix('/').is_some_and(name_ok) { continue }
        if !name_ok(&name) || !seen.insert(name.to_ascii_lowercase()) { return Err("the package has a file name that is not allowed".into()) }
        if flags & 1 != 0 || !(method == 8 || method == 0 && packed == size) { return Err("the package is packed in a way that is not allowed".into()) }
        total += size;
        if total > MOST_UNPACKED { return Err("the package is larger than 32 MB unpacked".into()) }
        if !b.get(local..).is_some_and(|b| b.starts_with(b"PK\x03\x04")) { return Err(bad()) }
        let from = local + 30 + u16(local + 26)? + u16(local + 28)?;
        let d = b.get(from..from + packed).ok_or_else(bad)?;
        let d = if method == 0 { d.to_vec() } else { inflate(d, size).ok_or_else(bad)? };
        if crc32(&d) as usize != crc { return Err(bad()) }
        o.insert(name, d);
    }
    Ok(o)
}
/// The same out of a folder, for whoever makes a plugin.
pub fn folder(dir: &std::path::Path) -> R<Files> {
    let (mut o, mut todo, mut total) = (Files::new(), vec![(dir.to_path_buf(), String::new())], 0);
    while let Some((d, at)) = todo.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| e.to_string())?.flatten() {
            let name = format!("{at}{}", e.file_name().to_string_lossy());
            if e.file_name().to_string_lossy().starts_with('.') { continue }
            if !name_ok(&name) { return Err(format!("the name {} is not allowed", plain(&name, 100))) }
            let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
            if m.is_dir() { todo.push((e.path(), name + "/")); continue }
            if !m.is_file() { continue }
            total += m.len() as usize;
            if o.len() >= MOST_FILES || total > MOST_UNPACKED { return Err("it has more than 512 files or 32 MB".into()) }
            o.insert(name, std::fs::read(e.path()).map_err(|e| e.to_string())?);
        }
    }
    Ok(o)
}

// ---- pictures and sounds ----
pub type Picture = (i32, i32, Vec<u8>);
/// A PNG as BGRA, top row first. Plugins' pictures never reach Windows' own readers.
pub fn png(b: &[u8]) -> R<Picture> {
    let bad = || "a damaged PNG".to_string();
    if !b.starts_with(b"\x89PNG\r\n\x1a\n") { return Err("not a PNG".into()) }
    let be = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let (mut i, mut head, mut pal, mut clear, mut data) = (8, None, vec![], vec![], vec![]);
    while let Some(h) = b.get(i..i + 8) {
        let (n, k) = (be(h), &h[4..8]);
        let d = b.get(i + 8..(i + 8).checked_add(n).ok_or_else(bad)?).ok_or_else(bad)?;
        match k { b"IHDR" if n == 13 => head = Some((be(d), be(&d[4..]), d[8], d[9], d[12])), b"PLTE" => pal = d.to_vec(), b"tRNS" => clear = d.to_vec(), b"IDAT" => data.extend_from_slice(d), b"IEND" => break, _ => {} }
        i += 12 + n;
    }
    let (w, h, depth, kind, laced) = head.ok_or_else(bad)?;
    if w == 0 || h == 0 || w > 2048 || h > 2048 { return Err("a PNG may be 2048 x 2048 at most".into()) }
    let ch = match (kind, depth) { (0, 1 | 2 | 4 | 8) => 1, (2, 8) => 3, (3, 1 | 2 | 4 | 8) => 1, (4, 8) => 2, (6, 8) => 4, _ => return Err("save the PNG with 8 bits a channel".into()) };
    if laced != 0 { return Err("save the PNG without interlacing".into()) }
    let (row, bpp) = ((w * ch * depth as usize).div_ceil(8), ch);
    let raw = inflate(data.get(2..).ok_or_else(bad)?, (row + 1) * h).ok_or_else(bad)?;
    let (mut last, mut o) = (vec![0u8; row], Vec::with_capacity(w * h * 4));
    for l in raw.chunks(row + 1) {
        let mut c = l[1..].to_vec();
        for x in 0..row {
            let (a, u, d) = (if x >= bpp { c[x - bpp] as i32 } else { 0 }, last[x] as i32, if x >= bpp { last[x - bpp] as i32 } else { 0 });
            let p = match l[0] { 0 => 0, 1 => a, 2 => u, 3 => (a + u) / 2, 4 => { let p = a + u - d; let (x, y, z) = ((p - a).abs(), (p - u).abs(), (p - d).abs()); if x <= y && x <= z { a } else if y <= z { u } else { d } } _ => return Err(bad()) };
            c[x] = c[x].wrapping_add(p as u8);
        }
        for x in 0..w {
            let v = if depth < 8 { let k = x * depth as usize; (c[k / 8] >> (8 - depth as usize - k % 8)) & ((1 << depth) - 1) } else { c[x * ch] };
            o.extend(match kind {
                0 => { let g = (v as u32 * 255 / ((1u32 << depth) - 1)) as u8; [g, g, g, if clear.len() == 2 && clear[1] == v { 0 } else { 255 }] }
                3 => { let p = pal.get(v as usize * 3..v as usize * 3 + 3).ok_or_else(bad)?; [p[2], p[1], p[0], clear.get(v as usize).copied().unwrap_or(255)] }
                4 => [v, v, v, c[x * 2 + 1]],
                _ => { let p = &c[x * ch..]; [p[2], p[1], p[0], if ch == 4 { p[3] } else { 255 }] }
            });
        }
        last = c;
    }
    Ok((w as i32, h as i32, o))
}
/// A WAV as one channel from -1 to 1, and its rate.
pub fn wav(b: &[u8]) -> R<(Vec<f32>, f64)> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" { return Err("not a WAV".into()) }
    let (mut i, mut form, mut data) = (12, None, None);
    while let Some(h) = b.get(i..i + 8) {
        let n = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as usize;
        let d = &b[i + 8..(i + 8).saturating_add(n).min(b.len())];
        if &h[..4] == b"fmt " && d.len() >= 16 { form = Some((u16::from_le_bytes([d[0], d[1]]), d[2] as usize, u32::from_le_bytes([d[4], d[5], d[6], d[7]]), d[14])) }
        if &h[..4] == b"data" { data = Some(d) }
        i = (i + 8).saturating_add(n + n % 2);
    }
    match (form, data) {
        (Some((1, ch @ 1..=2, rate @ 8000..=48000, bits @ (8 | 16))), Some(d)) => {
            let w = bits as usize / 8;
            if d.len() / (w * ch) > 48000 * 30 { return Err("a sound may be 30 seconds at most".into()) }
            Ok((d.chunks_exact(w * ch).map(|f| f.chunks(w).map(|s| if w == 1 { (s[0] as f32 - 128.0) / 128.0 } else { i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0 }).sum::<f32>() / ch as f32).collect(), rate as f64))
        }
        _ => Err("save the WAV as PCM, 8 or 16 bit, mono or stereo, 8000 to 48000 Hz".into()),
    }
}

// ---- plugin.json ----
pub const MAY: [(&str, &str); 12] = [
    ("hud", "draw over the game and the menus"), ("game", "see what the score table and your gauges show"), ("chat", "read, change and hide chat lines"), ("menu", "add pages to the menu"), ("settings", "remember its own settings"),
    ("credentials", "store and read its own sign-in in Windows Credential Manager"), ("sound", "play its sounds"), ("web", "use the internet, only at"), ("join", "take you to a server when you press its button or key"), ("server", "know which server you are on, and the ticket it gave you"),
    ("config", "change settings beyond how the game looks and sounds, with its presets"),
    ("practice", "see every cycle, in local games only"),
];
#[derive(Clone, Default, Debug)]
pub struct Info { pub id: String, pub name: String, pub version: String, pub author: String, pub licence: String, pub summary: String, pub may: Vec<String>, pub hosts: Vec<String>, pub needs: Vec<(String, String)>, pub actions: Vec<(String, String)> }
impl Info { pub fn may(&self, k: &str) -> bool { self.may.iter().any(|m| m == k) } }

/// Text for the game's font: Latin-1, no control characters, and never the start of a colour code.
pub fn plain(s: &str, most: usize) -> String {
    let mut o = String::new();
    for c in s.chars().filter(|c| !c.is_control()).take(most) { let c = if c as u32 > 255 { '?' } else { c }; o.push(if c == 'x' && o.ends_with('0') { 'X' } else { c }) }
    o
}
pub fn id_ok(s: &str) -> bool { (2..=40).contains(&s.len()) && !s.starts_with('-') && s.bytes().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'-')) && part_ok(s) }
pub fn key_ok(s: &str) -> bool { (1..=32).contains(&s.len()) && s.bytes().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_')) }
/// "1.2.3" as something to compare.
pub fn version(s: &str) -> Option<[u32; 3]> { let v: Option<Vec<u32>> = s.split('.').map(|p| if (1..=6).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_digit()) { p.parse().ok() } else { None }).collect(); v?.try_into().ok() }
fn host_ok(s: &str) -> bool {
    // a stand-in on this PC is for makers, and has to be asked for: see http.rs
    if let Some(p) = s.strip_prefix("localhost:") { return p.parse::<u16>().is_ok() }
    let v: Vec<&str> = s.split('.').collect();
    s.len() <= 100 && v.len() > 1 && v.iter().all(|p| !p.is_empty() && !p.starts_with('-') && !p.ends_with('-') && p.bytes().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'-'))) && v[v.len() - 1].bytes().all(|c| c.is_ascii_lowercase()) && !["local", "localhost", "internal", "lan"].contains(&v[v.len() - 1])
}
/// "rclva" or "rclva 1.2.0", one after the other with commas in between.
pub fn wants(s: &str) -> Vec<(String, String)> { s.split(',').filter_map(|w| { let (a, b) = w.trim().split_once(' ').unwrap_or((w.trim(), "0.0.0")); if id_ok(a) && version(b.trim()).is_some() { Some((a.to_string(), b.trim().to_string())) } else { None } }).take(20).collect() }

pub fn info(f: &Files, id: &str) -> R<Info> {
    let j = f.get("plugin.json").filter(|b| b.len() <= 16000).and_then(|b| Json::parse(b)).filter(|j| matches!(j, Json::Obj(_))).ok_or("its plugin.json is missing or cannot be read")?;
    if !id_ok(id) || j.get("id").str() != id { return Err("its id is not allowed, or not the file's name".into()) }
    if ![Json::Num(API), Json::Num(5.0), Json::Num(4.0), Json::Num(3.0), Json::Num(2.0)].contains(j.get("api")) { return Err("it was made for another version of the client".into()) }
    let mut o = Info { id: id.into(), version: j.get("version").str().into(), ..Default::default() };
    if version(&o.version).is_none() { return Err("its version is not three plain numbers".into()) }
    for (k, most, to) in [("name", 40, &mut o.name), ("author", 80, &mut o.author), ("licence", 80, &mut o.licence), ("summary", 160, &mut o.summary)] {
        let s = j.get(k).str();
        *to = plain(s, most);
        if s.trim().is_empty() || s.chars().count() > most || s.chars().any(char::is_control) { return Err(format!("its {k} is missing or too long")) }
    }
    let list = |k: &str| match j.get(k) { Json::Null => Ok(vec![]), Json::List(v) if v.len() <= 20 => Ok(v.clone()), _ => Err(format!("its {k} is not a list, or longer than 20")) };
    for m in list("permissions")? { if !MAY.iter().any(|x| x.0 == m.str()) { return Err("it asks for a permission this client does not know".into()) } o.may.push(m.str().into()) }
    for h in list("hosts")? { if !host_ok(h.str()) { return Err("one of its hosts is not a site's name".into()) } o.hosts.push(h.str().into()) }
    if o.may("web") == o.hosts.is_empty() { return Err("the permission web and the list of hosts go together".into()) }
    for n in list("needs")? { let w = wants(n.str()); if w.len() != 1 || w[0].0 == id { return Err("one of its needs is not a plugin's id".into()) } o.needs.extend(w) }
    for a in list("actions")? { let (k, n) = (a.get("id").str(), a.get("name").str()); if !key_ok(k) || n.is_empty() || n.chars().count() > 40 { return Err("one of its actions has no good id or name".into()) } o.actions.push((k.into(), plain(n, 40))) }
    let script = f.get("main.lua");
    if script.is_some_and(|s| s.len() > 256_000) { return Err("its main.lua is larger than 256 KB".into()) }
    if script.is_none() && !(o.may.iter().all(|m| m == "config") && o.actions.is_empty()) { return Err("it asks for permissions but has no main.lua".into()) }
    // reading, then using, a file that is wrong is one step too late
    let mut dots = 0;
    for (n, b) in f {
        let of = |e: String| format!("{n}: {e}");
        let last = n.rsplit('/').next().unwrap_or("");
        if n.ends_with(".png") { let p = png(b).map_err(of)?; dots += p.0 * p.1; if dots > 32 << 20 { return Err("its pictures are too large together".into()) } } else if n.ends_with(".wav") { wav(b).map_err(of)?; } else if last == "style.json" { style(b).map_err(of)?; } else if last == "arena.json" { crate::arena::read(b).map_err(of)?; }
        else if n == "language.txt" { language(b).map_err(of)?; }
        else if last == "sound.json" { sound_bank(b).map_err(of)?; }
        else if n == "font.json" { font_metrics(b).map_err(of)?; }
        else if n == "font-native.json" {
            let path=native_font(b).map_err(of)?;
            let data=f.get(&path).ok_or("native font file is missing")?;
            if data.len()>4*1024*1024 || !data.starts_with(&[0,1,0,0]) && !data.starts_with(b"OTTO") {return Err("native font must be a bounded OpenType/TrueType file".into())}
        }
    }
    Ok(o)
}
pub fn native_font(b: &[u8]) -> R<String> {
    let j=Json::parse(b).ok_or("invalid native font description")?;
    let path=j.get("file").str();
    if !path.starts_with("fonts/") || !path.ends_with(".ttf") || !name_ok(path) {return Err("native font must name a TTF inside fonts/".into())}
    Ok(path.into())
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundBank { pub kind: &'static str, pub game_gain: f32, pub watched_turn_gain: f64 }
pub fn sound_bank(b: &[u8]) -> R<SoundBank> {
    let j = Json::parse(b).ok_or("invalid sound bank")?;
    let kind = match j.get("bank").str() { "original" => "original", "silent" => "silent", "plugin" => "plugin", _ => return Err("sound bank must be original, silent or plugin".into()) };
    let gain = |name| match j.get(name) {
        Json::Null => Ok(1.0),
        Json::Num(n) if n.is_finite() && (0.0..=4.0).contains(n) => Ok(*n),
        _ => Err(format!("{name} must be between 0 and 4")),
    };
    Ok(SoundBank { kind, game_gain: gain("game_gain")? as f32, watched_turn_gain: gain("watched_turn_gain")? })
}
/// Optional advances exported from the source font, not guessed from its ink.
pub struct FontMetrics { pub glyphs: Box<[(f32, f32); 256]>, pub aspect: f32, pub size: (f32, f32), pub height_scale: f32, pub top_offset: f32 }
pub fn font_metrics(b: &[u8]) -> R<FontMetrics> {
    let j = Json::parse(b).ok_or("invalid font metrics")?;
    let number = |j: &Json| match j { Json::Num(n) if n.is_finite() => Some(*n as f32), _ => None };
    let aspect = number(j.get("cell_aspect")).filter(|n| (0.25..=2.0).contains(n)).ok_or("invalid cell aspect")?;
    let w = number(j.get("width")).filter(|n| *n >= 256.0 && *n <= 2048.0 && *n % 16.0 == 0.0).ok_or("invalid font width")?;
    let h = number(j.get("height")).filter(|n| *n >= 128.0 && *n <= 2048.0 && *n % 8.0 == 0.0).ok_or("invalid font height")?;
    let height_scale = match j.get("height_scale") { Json::Null => 1.0, v => number(v).filter(|n| (0.5..=4.0).contains(n)).ok_or("invalid font height scale")? };
    let top_offset = match j.get("top_offset") { Json::Null => 0.0, v => number(v).filter(|n| (-1.0..=1.0).contains(n)).ok_or("invalid font top offset")? };
    if ((w / 16.0) / (h / 8.0) - aspect).abs() > 0.001 { return Err("font cell aspect does not match its dimensions".into()) }
    let Json::List(g) = j.get("glyphs") else { return Err("missing glyph metrics".into()) };
    if g.len() != 256 { return Err("256 glyph metrics required".into()) }
    let mut glyphs = Box::new([(0.0, 0.0); 256]);
    for (i, g) in g.iter().enumerate() {
        let Json::List(g) = g else { return Err("invalid glyph metric".into()) };
        if g.len() != 2 { return Err("glyph metric requires offset and advance".into()) }
        let a = number(&g[0]).filter(|a| (-2.0..=2.0).contains(a)).ok_or("invalid glyph offset")?;
        let n = number(&g[1]).filter(|n| (0.0..=4.0).contains(n)).ok_or("invalid glyph advance")?;
        glyphs[i] = (a, n);
    }
    Ok(FontMetrics { glyphs, aspect, size: (w, h), height_scale, top_offset })
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Style { pub colors: Vec<(String, [f32; 3])>, pub mouse: Option<bool>, pub left: Option<bool>, pub proportional: Option<bool>, pub rows: Option<f32>, pub lower: Option<bool>, pub sliders: Option<bool>, pub heading: Option<f32>, pub edge: Option<f32>, pub layout: Option<Layout>, pub screens: std::collections::BTreeMap<String, Layout>, pub subtitle: Option<String> }
/// Menu coordinates use -1..1. Typography is independent of row spacing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layout {
    pub left: f32, pub top: f32, pub bottom: f32, pub row_gap: f32, pub group_gap: f32,
    pub text_size: f32, pub primary_size: f32, pub title_size: f32, pub title_y: f32,
    pub subtitle_size: f32, pub value_column: f32, pub help_x: f32, pub help_y: f32, pub help_size: f32,
    pub enter_rate: f32, pub focus_rate: f32, pub enter_offset: f32, pub plain: bool,
}
impl Default for Layout {
    fn default() -> Self { Self { left: -0.55, top: 0.60, bottom: -0.645, row_gap: 0.078, group_gap: 0.04, text_size: 0.078, primary_size: 0.11, title_size: 0.0936, title_y: 0.7936, subtitle_size: 0.058, value_column: 0.70, help_x: -0.95, help_y: -0.64, help_size: 0.043, enter_rate: 9.0, focus_rate: 20.0, enter_offset: 0.025, plain: false } }
}
fn layout(j: &Json, mut l: Layout) -> R<Layout> {
    let Json::Obj(v) = j else { return Err("layout must be an object".into()) };
    for (k, v) in v {
        if k == "plain" { let Json::Bool(b) = v else { return Err("layout plain must be a boolean".into()) }; l.plain = *b; continue }
        let Json::Num(n) = v else { return Err(format!("layout {k} must be a number")) };
        let (to, lo, hi) = match k.as_str() {
            "left" => (&mut l.left, -0.95, 0.3), "top" => (&mut l.top, -0.5, 0.8), "bottom" => (&mut l.bottom, -0.85, 0.4),
            "row_gap" => (&mut l.row_gap, 0.04, 0.25), "group_gap" => (&mut l.group_gap, 0.0, 0.25),
            "text_size" => (&mut l.text_size, 0.025, 0.15), "primary_size" => (&mut l.primary_size, 0.025, 0.25),
            "title_size" => (&mut l.title_size, 0.03, 0.3), "title_y" => (&mut l.title_y, -0.4, 0.9),
            "subtitle_size" => (&mut l.subtitle_size, 0.025, 0.10), "value_column" => (&mut l.value_column, 0.15, 1.2),
            "help_x" => (&mut l.help_x, -0.95, 0.3), "help_y" => (&mut l.help_y, -0.95, 0.8), "help_size" => (&mut l.help_size, 0.025, 0.10),
            "enter_rate" => (&mut l.enter_rate, 1.0, 60.0), "focus_rate" => (&mut l.focus_rate, 1.0, 60.0), "enter_offset" => (&mut l.enter_offset, 0.0, 0.1),
            _ => return Err(format!("there is no layout {k}")),
        };
        if !n.is_finite() || !(lo..=hi).contains(n) { return Err(format!("layout {k} is outside {lo} to {hi}")) }
        *to = *n as f32;
    }
    if l.bottom >= l.top { return Err("layout bottom must be below top".into()) }
    Ok(l)
}
pub const COLORS: [&str; 8] = ["mark", "title", "text", "selected", "help", "arrows", "panel", "bar"];
pub fn color(s: &str) -> Option<[f32; 3]> { let h = s.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|c| c.is_ascii_hexdigit()))?; let n = u32::from_str_radix(h, 16).ok()?; Some([16, 8, 0].map(|k| (n >> k & 255) as f32 / 255.0)) }
pub fn style(b: &[u8]) -> R<Style> {
    let Some(Json::Obj(v)) = Json::parse(b) else { return Err("cannot be read".into()) };
    let mut o = Style::default();
    if let Some((_, v)) = v.iter().find(|(k, _)| k == "layout") { o.layout = Some(layout(v, Layout::default())?); }
    if let Some((_, Json::Obj(screens))) = v.iter().find(|(k, _)| k == "screens") {
        if screens.len() > 80 || o.layout.is_none() { return Err("screens requires layout and at most 80 menus".into()) }
        for (name, v) in screens { if name.len() > 80 || name.chars().any(char::is_control) { return Err("invalid screen name".into()) } o.screens.insert(name.clone(), layout(v, o.layout.unwrap())?); }
    }
    for (k, v) in v { match v { Json::Bool(m) if k == "mouse" => o.mouse = Some(m), Json::Bool(m) if k == "left" => o.left = Some(m), Json::Bool(m) if k == "proportional" => o.proportional = Some(m), Json::Bool(m) if k == "lower" => o.lower = Some(m), Json::Bool(m) if k == "sliders" => o.sliders = Some(m),
        Json::Obj(_) if k == "layout" || k == "screens" => {},
        Json::Str(s) if k == "subtitle" && s.len() <= 60 && !s.chars().any(char::is_control) => o.subtitle = Some(plain(&s, 60)),
        Json::Num(n) if k == "heading" => { if !(1.0..=4.0).contains(&n) { return Err("heading is a number from 1 to 4".into()) } o.heading = Some(n as f32) }
        Json::Num(n) if k == "edge" => { if !(0.02..=0.4).contains(&n) { return Err("edge is a number from 0.02 to 0.4".into()) } o.edge = Some(n as f32) }
        Json::Num(n) if k == "rows" => { if !(0.4..=1.5).contains(&n) { return Err("rows is a number from 0.4 to 1.5".into()) } o.rows = Some(n as f32) } Json::Str(s) if COLORS.contains(&&*k) => o.colors.push((k, color(&s).ok_or("a colour is \"#RRGGBB\"")?)), _ => return Err(format!("there is no {}", plain(&k, 40))) } }
    Ok(o)
}
/// `name<tab or space>text` lines, the names being those of the game's lang.txt. Data only: a line cannot name another file.
pub fn language(b: &[u8]) -> R<Vec<(String, String)>> {
    let mut o = vec![];
    for (i, l) in String::from_utf8_lossy(b).lines().enumerate() {
        let l = l.trim_start();
        if l.is_empty() || l.starts_with('#') { continue }
        let (k, v) = l.split_once(['\t', ' ']).unwrap_or((l, ""));
        if k == "include" || !k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') { return Err(format!("line {} does not start with a text's name", i + 1)) }
        o.push((k.into(), v.trim().chars().map(|c| if c as u32 > 255 { '?' } else { c }).collect()));
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn native_font_description_stays_inside_the_plugin() {
        assert_eq!(native_font(br#"{"file":"fonts/manrope.ttf"}"#).unwrap(),"fonts/manrope.ttf");
        for b in [br#"{"file":"../font.ttf"}"#.as_slice(),br#"{"file":"fonts/../font.ttf"}"#,br#"{"file":"C:/font.ttf"}"#,br#"{"file":"fonts/font.exe"}"#] {assert!(native_font(b).is_err());}
    }
    #[test] fn competitive_geometry_font_and_sound_data_are_bounded() {
        let s = style(include_bytes!("../../plugins/modern-ui/style.json")).unwrap();
        assert_eq!(s.screens["main"].left, -0.78);
        for bad in [r#"{"layout":[]}"#, r#"{"layout":{"text_size":-1}}"#, r#"{"layout":{"left":1e999}}"#,
            r#"{"layout":{"bottom":0.4,"top":0.3}}"#, r#"{"layout":{"text_size":"big"}}"#,
            r#"{"screens":{"main":{}}}"#, r#"{"layout":{},"screens":[]}"#, r#"{"layout":{"unknown":1}}"#] {
            assert!(style(bad.as_bytes()).is_err(), "{bad}");
        }
        let bytes = include_bytes!("../../plugins/modern-ui/font.json");
        let font = font_metrics(bytes).unwrap(); assert_eq!(font.size, (2048.0,2048.0));
        assert_eq!((font.height_scale, font.top_offset), (2.0, 0.25));
        assert!(font.glyphs[b'W' as usize].1 > font.glyphs[b'i' as usize].1);
        let text = std::str::from_utf8(bytes).unwrap();
        for bad in [text.replace("\"cell_aspect\":0.5", "\"cell_aspect\":0"),
            text.replace("\"height_scale\":2", "\"height_scale\":5"),
            text.replace("\"top_offset\":0.25", "\"top_offset\":2"),
            text.replace("2048", "2049"), text.replace("\"glyphs\":[", "\"glyphs\":[[0,99],"), "{}".into()] {
            assert!(font_metrics(bad.as_bytes()).is_err());
        }
        assert_eq!(sound_bank(br#"{"bank":"original"}"#).unwrap().kind, "original");
        assert_eq!(sound_bank(br#"{"bank":"silent"}"#).unwrap().kind, "silent");
        assert_eq!(sound_bank(br#"{"bank":"plugin","game_gain":2,"watched_turn_gain":4}"#).unwrap(), SoundBank { kind: "plugin", game_gain: 2.0, watched_turn_gain: 4.0 });
        for bad in [r#"{"bank":"plugin","game_gain":5}"#, r#"{"bank":"plugin","watched_turn_gain":-1}"#, r#"{"bank":"plugin","game_gain":"2"}"#] { assert!(sound_bank(bad.as_bytes()).is_err()); }
        for bad in [r#"{"bank":"unknown"}"#, r#"{"bank":0}"#, "{}", "[]"] { assert!(sound_bank(bad.as_bytes()).is_err()); }
    }
    #[test] fn pictures_read_as_windows_reads_them() {
        for p in ["font", "font_extra", "font_s", "floor", "floor_a", "floor_b", "rim_wall", "dir_wall", "sky", "shadow", "cycle_body", "cycle_wheel"] {
            let b = std::fs::read(format!("src/tex/{p}.png")).unwrap();
            assert!(png(&b) == Ok(crate::tex::decode(&b).unwrap()), "{p}");
        }
    }
    #[test] fn names_hosts_and_versions() {
        for n in ["a/b.png", "main.lua"] { assert!(name_ok(n), "{n}") }
        for n in ["", "../a", "a/../b", "/a", "a//b", "a\\b", "c:x", ".a", "a.", "CON", "nul.txt", "x/com1.png", "a b", "\u{e4}"] { assert!(!name_ok(n), "{n}") }
        for h in ["retrocyclesleague.com", "a-b.example.co", "localhost:8000"] { assert!(host_ok(h), "{h}") }
        for h in ["com", "127.0.0.1", "10.0.0.1", "a..b", "a.com/x", "a.com:80", "A.com", "u@a.com", "router.local", "localhost", "[::1]", "-a.com"] { assert!(!host_ok(h), "{h}") }
        assert_eq!((version("1.2.3"), version("1.2"), version("1.2.x"), version("1.2.1234567")), (Some([1, 2, 3]), None, None, None));
        assert_eq!(wants("rclva 1.2.0, my-ui,../x"), [("rclva".to_string(), "1.2.0".to_string()), ("my-ui".into(), "0.0.0".into())]);
        assert_eq!(plain("0xff0000a\n\u{1f600}", 40), "0Xff0000a?");
    }
    /// The 400 packages src/plug/test/packages.py makes, each with what has to be said about it.
    #[test] fn bad_packages_are_refused() {
        let Ok(dir) = std::env::var("RCL_PACKAGES") else { return };
        let (mut n, mut wrong) = (0, 0);
        for l in std::fs::read_to_string(format!("{dir}/cases.txt")).unwrap().lines() {
            let (name, want) = l.split_once('\t').unwrap();
            let b = std::fs::read(format!("{dir}/{name}.rclp")).unwrap();
            let got = match unzip(&b).and_then(|f| info(&f, "sample")) { Ok(_) => "ok".to_string(), Err(e) => e };
            n += 1;
            if want != "any" && !got.contains(want) { wrong += 1; println!("{name}: wanted {want}, got {got}") }
        }
        println!("{n} packages"); assert!(n > 100 && wrong == 0);
    }
}
