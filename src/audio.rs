//! The original two sounds, mixed as eSoundMixer did: nearest sample, one volume per ear.
use crate::win::*;
use std::sync::Mutex;

static CYCLE: &[u8] = include_bytes!("snd/cyclrun.wav");
static BANG: &[u8] = include_bytes!("snd/expl.wav");
const RATE: f64 = 22050.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Engine, Turn, Spark, Boom }
#[derive(Clone, Copy)]
struct Voice { kind: Kind, key: u32, at: f64, speed: f64, l: f32, r: f32, live: bool }
/// How many voices sound at once; the quietest are left out.
pub static MOST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(10);
static VOICES: Mutex<Vec<Voice>> = Mutex::new(vec![]);

fn samples(k: Kind) -> &'static [u8] { let b = if k == Kind::Engine { CYCLE } else { BANG }; &b[44..] }
fn rate(k: Kind) -> f64 { if k == Kind::Engine { 22050.0 } else { 11025.0 } }

/// Plugins' sounds: in place of the engine, the turn, the spark and the explosion, and those they play themselves.
type Sound = (Vec<f32>, f64);
static SKIN: Mutex<[Option<Sound>; 6]> = Mutex::new([None, None, None, None, None, None]);
static BALANCE: Mutex<(f32, f64)> = Mutex::new((1.0, 1.0));
/// Plugin-only game gain, separate from menu/feedback volume. Original banks
/// and disabling the plugin restore unity gain without rewriting user settings.
pub fn balance(game: f32, watched_turn: f64) { if let Ok(mut b) = BALANCE.lock() { *b = (game, watched_turn); } }
pub fn watched_turn_gain() -> f64 { BALANCE.lock().map_or(1.0, |b| b.1) }
/// A plugin's sound for moving in a menu (0) and for choosing (1). The original has none.
pub fn menu(i: usize) { let s = SKIN.lock().ok().and_then(|k| k[4 + i].clone()); if let Some(s) = s { play(s, 1.0) } }
struct Extra { s: std::sync::Arc<Sound>, at: f64, loud: f32 }
static EXTRA: Mutex<Vec<Extra>> = Mutex::new(vec![]);
pub fn skin(i: usize, s: Option<Sound>) { if let Ok(mut k) = SKIN.lock() { k[i] = s.filter(|s| !s.0.is_empty()) } }
pub fn play(s: Sound, loud: f64) { if let Ok(mut e) = EXTRA.lock() { if e.len() < 16 && !s.0.is_empty() { e.push(Extra { s: s.into(), at: 0.0, loud: loud as f32 }) } } }
/// The sound at a place between two samples.
fn between(s: &[f32], at: f64) -> f32 { let (i, f) = (at as usize, at.fract() as f32); let a = s.get(i).copied().unwrap_or(0.0); a + (s.get(i + 1).copied().unwrap_or(0.0) - a) * f }

/// Sets a voice's pitch and ears; it starts when it is not there yet.
pub fn set(kind: Kind, key: u32, speed: f64, l: f64, r: f64) {
    let Ok(mut v) = VOICES.lock() else { return };
    let (l, r) = (l.clamp(0.0, 0.25) as f32, r.clamp(0.0, 0.25) as f32);
    if let Some(x) = v.iter_mut().find(|x| x.kind == kind && x.key == key) { x.speed = speed; x.l = l; x.r = r; x.live = true }
    else if kind == Kind::Engine { v.push(Voice { kind, key, at: 0.0, speed, l, r, live: true }) }
}
/// Starts a single sound, or starts it over.
pub fn hit(kind: Kind, key: u32) {
    let Ok(mut v) = VOICES.lock() else { return };
    v.retain(|x| x.kind != kind || x.key != key);
    if v.len() < 64 { v.push(Voice { kind, key, at: 0.0, speed: match kind { Kind::Turn => 5.0, Kind::Spark => 4.0, _ => 1.0 }, l: 0.0, r: 0.0, live: true }) }
}
/// Engines nobody set since the last call stop.
pub fn sweep() { if let Ok(mut v) = VOICES.lock() { v.retain(|x| x.live || x.kind != Kind::Engine); for x in v.iter_mut() { x.live = false } } }
pub fn silence() { if let Ok(mut v) = VOICES.lock() { v.clear() } }

fn fill(b: &mut [i16]) {
    let mut m = vec![0f32; b.len()];
    let game_gain = BALANCE.lock().map_or(1.0, |b| b.0);
    if let (Ok(mut v), Ok(skin)) = (VOICES.lock(), SKIN.lock()) {
        v.sort_by(|a, b| (b.l + b.r).total_cmp(&(a.l + a.r)));
        let most = MOST.load(std::sync::atomic::Ordering::Relaxed);
        for (i, x) in v.iter_mut().enumerate() {
            if i >= most { x.l = 0.0; x.r = 0.0 }
            if let Some((s, hz)) = &skin[x.kind as usize] {
                let step = x.speed / match x.kind { Kind::Turn => 5.0, Kind::Spark => 4.0, _ => 1.0 } * hz / RATE;
                for o in m.chunks_mut(2) {
                    if x.at as usize >= s.len() { if x.kind == Kind::Engine { x.at %= s.len() as f64 } else { break } }
                    let q = between(s, x.at) * 32768.0;
                    o[0] += q * x.l * game_gain; o[1] += q * x.r * game_gain;
                    x.at += step;
                }
                continue;
            }
            let (s, step) = (samples(x.kind), x.speed * rate(x.kind) / RATE);
            for o in m.chunks_mut(2) {
                if x.at as usize >= s.len() { if x.kind == Kind::Engine { x.at %= s.len() as f64 } else { break } }
                let q = (s[x.at as usize] as f32 - 128.0) * 256.0;
                o[0] += q * x.l * game_gain; o[1] += q * x.r * game_gain;
                x.at += step;
            }
        }
        v.retain(|x| x.kind == Kind::Engine || (x.at as usize) < skin[x.kind as usize].as_ref().map_or(samples(x.kind).len(), |s| s.0.len()));
    }
    if let Ok(mut e) = EXTRA.lock() {
        for x in e.iter_mut() { for o in m.chunks_mut(2) { let q = between(&x.s.0, x.at) * 32768.0 * x.loud * 0.5; o[0] += q; o[1] += q; x.at += x.s.1 / RATE } }
        e.retain(|x| (x.at as usize) < x.s.0.len());
    }
    for (o, x) in b.iter_mut().zip(m) { *o = x.clamp(-32000.0, 32000.0) as i16 }
}
pub fn start() {
    std::thread::spawn(|| unsafe {
        const N: usize = 1024; // 23 ms
        let f = WAVEFMT { tag: 1, ch: 2, rate: RATE as u32, bps: RATE as u32 * 4, align: 4, bits: 16, extra: 0 };
        let mut h = std::ptr::null_mut();
        if waveOutOpen(&mut h, u32::MAX, &f, 0, 0, 0) != 0 { return }
        let mut data = vec![[0i16; N]; 3];
        let mut hd: Vec<WAVEHDR> = data.iter_mut().map(|d| WAVEHDR { data: d.as_mut_ptr(), len: N as u32 * 2, rec: 0, user: 0, flags: 0, loops: 0, next: 0, res: 0 }).collect();
        for x in &mut hd { waveOutPrepareHeader(h, x, std::mem::size_of::<WAVEHDR>() as u32); x.flags |= 1 }
        loop {
            for i in 0..3 {
                if std::ptr::read_volatile(&hd[i].flags) & 1 != 0 {
                    fill(&mut data[i]);
                    hd[i].flags &= !1;
                    if waveOutWrite(h, &mut hd[i], std::mem::size_of::<WAVEHDR>() as u32) != 0 { return }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn original_sounds_play_and_end() {
        for (b, r) in [(CYCLE, 22050u32), (BANG, 11025)] { assert_eq!((&b[36..40], &b[24..28], b[34]), (&b"data"[..], &r.to_le_bytes()[..], 8)); }
        set(Kind::Engine, 1, 1.0, 0.2, 0.1); hit(Kind::Boom, 2); set(Kind::Boom, 2, 1.0, 0.25, 0.25);
        let mut b = vec![0i16; 44100 * 3]; fill(&mut b);
        assert!(b[..4000].iter().any(|x| x.unsigned_abs() > 1500));
        assert_eq!(VOICES.lock().unwrap().len(), 1, "the explosion is over, the engine runs on");
        sweep(); sweep(); assert!(VOICES.lock().unwrap().is_empty());

        // Mix existing source samples at both levels. Game audio doubles while
        // menu feedback is byte-identical; resetting the bank restores unity.
        let turn=crate::plug::pack::wav(include_bytes!("../plugins/modern-ui/sound/turn.wav")).unwrap();
        let focus=crate::plug::pack::wav(include_bytes!("../plugins/modern-ui/sound/menu_move.wav")).unwrap();
        skin(Kind::Turn as usize,Some(turn));
        let game=|gain| {
            silence();EXTRA.lock().unwrap().clear();balance(gain,4.0);
            hit(Kind::Turn,1);set(Kind::Turn,1,5.0,0.1,0.05);
            let mut out=vec![0;2000];fill(&mut out);out
        };
        let (quiet,louder)=(game(1.0),game(2.0));
        assert!(quiet.iter().any(|x|x.abs()>100));
        assert!(quiet.iter().zip(&louder).all(|(a,b)|(*b as i32-2*(*a as i32)).abs()<=1));
        assert!(louder.iter().all(|x|x.unsigned_abs()<32000));
        assert_eq!(watched_turn_gain(),4.0);
        let menu=|gain| {
            silence();EXTRA.lock().unwrap().clear();balance(gain,4.0);play(focus.clone(),1.0);
            let mut out=vec![0;2000];fill(&mut out);out
        };
        assert_eq!(menu(1.0),menu(2.0));
        balance(1.0,1.0);skin(Kind::Turn as usize,None);EXTRA.lock().unwrap().clear();silence();
        assert_eq!(watched_turn_gain(),1.0);
    }
}
