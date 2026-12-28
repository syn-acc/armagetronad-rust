//! Optional, data-driven menu geometry. Used only when a plugin supplies `layout`.
use super::*;
use crate::plug::pack::Layout;

thread_local! {
    static LAYOUTS: std::cell::RefCell<(Option<Layout>, std::collections::BTreeMap<String, Layout>, String)> = const { std::cell::RefCell::new((None, std::collections::BTreeMap::new(), String::new())) };
}
pub fn install(s: &crate::plug::pack::Style) {
    LAYOUTS.with(|l| *l.borrow_mut() = (s.layout, s.screens.clone(), s.subtitle.clone().unwrap_or_default()));
}
pub fn layout(id: &str) -> Option<Layout> { LAYOUTS.with(|l| { let l = l.borrow(); l.1.get(id).copied().or(l.0) }) }
pub fn enabled() -> bool { layout("").is_some() }

impl Menu {
    fn footer(&self) -> Option<usize> { (self.id != "main" && self.items.last().is_some_and(|i| matches!(i.kind, Kind::Exit))).then(|| self.items.len() - 1) }
    fn offset(&self, i: usize, l: Layout) -> f32 {
        (0..=i).map(|n| {
            let row = if n == 0 { 0.0 } else if n == 1 && self.home { l.row_gap.max(l.primary_size) } else { l.row_gap };
            row + if self.items[n].gap { l.group_gap } else { 0.0 }
        }).sum()
    }
    fn footer_y(&self, l: Layout) -> f32 {
        let Some(i) = self.footer() else { return l.bottom };
        if i == 0 { l.top } else { (l.top - self.offset(i - 1, l) - l.row_gap - l.group_gap).max(l.bottom) }
    }
    fn skin_bottom(&self, l: Layout) -> f32 { if self.footer().is_some() { self.footer_y(l) + l.row_gap + l.group_gap } else { l.bottom } }
    pub(super) fn skin_y(&self, i: usize, l: Layout) -> f32 {
        if self.footer() == Some(i) { self.footer_y(l) } else { l.top - self.offset(i, l) + self.off }
    }
    pub(super) fn skin_scroll(&mut self, l: Layout) {
        if self.items.is_empty() { return }
        let end = self.footer().map_or(self.items.len() - 1, |i| i.saturating_sub(1));
        let bottom = self.skin_bottom(l).min(l.top);
        let max = (self.offset(end, l) - (l.top - bottom)).max(0.0);
        self.off = self.off.clamp(0.0, max);
        if self.footer() != Some(self.sel) {
            let y = self.skin_y(self.sel, l);
            self.off = (self.off + if y < bottom { bottom - y } else if y > l.top { l.top - y } else { 0.0 }).clamp(0.0, max);
        }
    }
    pub(super) fn skin_under(&self, x: f32, y: f32) -> Option<usize> {
        self.hits.iter().find(|(_, [l, b, r, t])| x >= *l && x <= *r && y >= *b && y <= *t).map(|(i, _)| *i)
    }
}

fn width(s: &str, h: f32, size: (i32, i32)) -> f32 { display_width(&plain(s),h,size) }
fn fitted(s: &str, h: f32, room: f32, size: (i32, i32)) -> f32 { fit_height(&plain(s),h,room,size) }
fn label(r: &mut Renderer, x: f32, y: f32, h: f32, s: &str, c: C4, cursor: Option<(u8, usize)>, codes: Codes) {
    r.text(x, y, h * 0.5 * r.size.1 as f32 / r.size.0 as f32, h, s, -1, c, cursor, codes);
}

impl Ui {
    pub(super) fn draw_skin(&mut self, r: &mut Renderer, cfg: &Cfg, now: f64, ts: f32) -> bool {
        let Some(m) = self.stack.last_mut().filter(|m| !m.is_line()) else { return false };
        let Some(l) = layout(if m.id == "main" && !m.home { "pause" } else { &m.id }) else { return false };
        if m.items.is_empty() { return true }
        m.skin_scroll(l);
        m.hits.clear();
        m.corner_hit = [0.90 - 48.0/r.size.0 as f32, 0.87 - 48.0/r.size.1 as f32, 0.90 + 48.0/r.size.0 as f32, 0.87 + 48.0/r.size.1 as f32];
        let d = dressed();
        let motion = crate::win::menu_motion();
        let age = now - *m.entered.get_or_insert(now);
        let entrance = if motion { (-age.max(0.0) as f32 * l.enter_rate).exp() } else { 0.0 };
        let title_x = l.left + l.enter_offset * entrance;
        let x = if l.plain { l.left } else { title_x };
        let fade = if l.plain { 1.0 } else { 1.0 - 0.75 * entrance };
        let low = |s: &str| if d.lower { s.to_lowercase() } else { s.into() };
        let target = m.skin_y(m.sel, l);
        let focus = m.focus.get_or_insert(target);
        *focus += (target - *focus) * if motion { 1.0 - (-ts.clamp(0.0, 0.1) * l.focus_rate).exp() } else { 1.0 };
        if let Some(c) = d.mark.filter(|_| !l.plain) {
            let c = [c[0], c[1], c[2], fade];
            r.rect(l.left - 0.030, *focus - 0.017, l.left - 0.026, *focus + 0.017, c);
            r.rect(l.left - 0.030, *focus - 0.017, l.left - 0.016, *focus - 0.017 + 3.0 / r.size.1 as f32, c);
        }
        let bottom = m.skin_bottom(l).min(l.top);
        for i in 0..m.items.len() {
            let y = m.skin_y(i, l);
            if m.footer() != Some(i) && (y < bottom - 0.0001 || y > l.top + 0.0001) { continue }
            let it = &m.items[i];
            let on = i == m.sel;
            let rgb = if on { d.on } else { d.text };
            let c = [rgb[0], rgb[1], rgb[2], fade];
            let name = if m.id=="display" && matches!(&it.kind,Kind::Do(a) if a=="apply") && m.items.iter().any(|i| i.kind.name().starts_with(".DISPLAY_")) && !cfg.display_pending() { "applied".into() } else { low(&it.text) };
            let h = if m.home && i == 0 { l.primary_size } else { l.text_size };
            let mut cur = None;
            let mut codes = Codes::Use;
            let value = match &it.kind {
                Kind::Sub(_) | Kind::Do(_) | Kind::Exit | Kind::Note => None,
                Kind::Toggle(k) => Some(low(&t(if cfg.b(k) { "menuitem_toggle_on" } else { "menuitem_toggle_off" }))),
                Kind::Pick(k, v) => Some(low(&pick(cfg, k, v).map_or_else(|| cfg.s(k).to_string(), |i| v[i].1.clone()))),
                Kind::Num(k, ..) => Some(if let Some((key, draft)) = self.number.as_ref().filter(|(key, _)| key == k) { let _ = key; cur = Some((1, draft.len())); draft.clone() } else { num(cfg.f(k)) }),
                Kind::Color(k) => Some(cfg.i(k).to_string()),
                Kind::Text(k, ..) => {
                    if on { cur = Some((if self.frame & 32 != 0 { 2 } else { 1 }, m.cur)); codes = Codes::Show }
                    if k == "USER_1" || k == ".USER" { codes = Codes::Ignore }
                    Some(if k == ".PASS" { "*".repeat(cfg.s(k).chars().count()) } else { cfg.s(k).to_string() })
                }
                Kind::Key(a) => Some(if on && self.grab.is_some() { low(&t("input_press_any_key")) } else {
                    let k: Vec<_> = cfg.binds.iter().filter(|b| b.1 == *a).map(|b| binds::shown(b.0)).collect();
                    low(&if k.is_empty() { t("input_items_unbound") } else { k.join(", ") })
                }),
            };
            let column = l.value_column * aspect_w(r.size);
            let size = fitted(&name, h, if value.is_some() { column - 0.04 } else { 0.90 - x }, r.size);
            label(r, x, y, size, &name, c, None, Codes::Use);
            let mut right = x + width(&name, size, r.size);
            if let Some(value) = value {
                let mut mid = x + column;
                if let (true, Kind::Num(k, lo, hi, _)) = (d.sliders, &it.kind) {
                    let (a, b) = (mid, (mid + 0.25 * aspect_w(r.size)).min(0.60));
                    let at = a + (b - a) * ((cfg.f(k) - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
                    let px = 1.0 / r.size.1 as f32;
                    r.rect(a, y - px, b, y + px, [0.34, 0.40, 0.45, fade * 0.6]);
                    r.rect(a, y - px, at, y + px, [c[0], c[1], c[2], fade * 0.7]);
                    r.rect(at - 2.0 / r.size.0 as f32, y - 0.012, at + 2.0 / r.size.0 as f32, y + 0.012, c);
                    if on { self.rail = (a, b) }
                    mid = b + 0.03;
                }
                let size = fitted(&value, h, 0.90 - mid, r.size);
                label(r, mid, y, size, &value, c, cur, codes);
                right = (mid + width(&value, size, r.size)).max(right);
            }
            if !matches!(it.kind, Kind::Note) { m.hits.push((i, [x - 0.01, y - h * 0.36 - 0.003, right + 0.01, y + h * 0.36 + 0.003])); }
        }
        let title = low(&m.title);
        let subtitle = if m.home { LAYOUTS.with(|s| s.borrow().2.clone()) } else { String::new() };
        let sub_width = width(&subtitle, l.subtitle_size, r.size);
        let h = fitted(&title, l.title_size, (0.9 - x).min(1.34) - if subtitle.is_empty() { 0.0 } else { sub_width + 0.028 }, r.size);
        label(r, title_x, l.title_y, h, &title, d.title, None, Codes::Use);
        if !subtitle.is_empty() { label(r, x + width(&title, h, r.size) + 0.028, l.title_y - 0.24 * (h - l.subtitle_size), l.subtitle_size, &subtitle, [0.65, 0.72, 0.83, 1.0], None, Codes::Use); }
        let end = m.footer().map_or(m.items.len() - 1, |i| i.saturating_sub(1));
        for (show, y, dir) in [(m.skin_y(end, l) < bottom - 0.001, bottom, -1.0), (m.off > 0.001, l.top, 1.0)] {
            if show { let (dx, dy) = (16.0 / r.size.0 as f32, 8.0 / r.size.1 as f32); let c = [0.40, 0.49, 0.57, 0.8]; r.flat(T::None); for x in [-dx, dx] { r.line([0.88 + x, y - dir * dy, 0.0], [0.88, y + dir * dy, 0.0], c, c, false); } }
        }
        let it = &m.items[m.sel];
        let mut help = it.help.clone();
        if let Kind::Pick(k, v) = &it.kind { if let Some(i) = pick(cfg, k, v) { if !v[i].2.is_empty() { help += "\n"; help += &v[i].2 } } }
        if m.help_changed.as_ref().is_none_or(|(sel,text,_)| *sel!=m.sel || text!=&help) {m.help_changed=Some((m.sel,help.clone(),now));}
        let help_alpha=(now-m.help_changed.as_ref().unwrap().2-0.5).clamp(0.0,1.0) as f32;
        let mut f = Field::new(r.size, l.help_x, l.help_y, l.help_size * 0.5 * r.size.1 as f32 / r.size.0 as f32, l.help_size).color(d.help, help_alpha).own(r.size);
        r.write(&mut f, &low(&help), Codes::Use);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Skin;
    impl Skin {
        fn new() -> Self {
            let s = crate::plug::pack::style(include_bytes!("../../plugins/modern-ui/style.json")).unwrap();
            dress(&s); lay(include_str!("../../plugins/modern-ui/menus.txt"));
            Self
        }
    }
    impl Drop for Skin { fn drop(&mut self) { dress(&Default::default()); lay(""); } }
    #[test]
    fn aesthetics_home_keeps_a_larger_primary_row_in_both_font_modes() {
        let _skin = Skin::new(); let mut cfg = Cfg::new(); let mut ui = Ui::default(); ui.enter("main", &mut cfg);
        let m = &mut ui.stack[0]; m.scroll(1.0);
        assert!((m.y(0) - 0.09).abs() < 1e-6);
        let l = layout("main").unwrap();
        assert!((m.y(1) - (0.09 - l.primary_size)).abs() < 1e-6);
        assert!(l.primary_size > l.text_size * 1.6);
        assert_eq!((l.left, l.title_y, l.title_size), (-0.78, 0.48, 0.215));
        assert!(Menu::build("mui_settings", &cfg, false, false).items.iter().any(|i| i.kind.name() == "plugins"));
        let small=crate::plug::pack::style(include_bytes!("../../plugins/modern-ui/presets/font.small/style.json")).unwrap();
        dress(&small);let l=layout("main").unwrap();
        assert!(l.primary_size > l.text_size * 1.6);
        assert!(layout("camera").unwrap().text_size < 0.0975);
    }
    #[test]
    fn source_settings_and_pause_have_no_added_competitive_or_plugin_actions() {
        let _skin=Skin::new();let cfg=Cfg::new();
        let home=Menu::build("main",&cfg,false,false);
        assert_eq!(home.items.iter().map(|i|i.kind.name()).collect::<Vec<_>>(),vec!["play","mui_settings","quit"]);
        assert!(include_str!("../../plugins/modern-ui/menus.txt").contains("! plug:modern-ui:help mui_help mui_help_help !game"));
        let pause=Menu::build("main",&cfg,true,false);
        assert!(!pause.items.iter().any(|i| i.kind.name()=="plugins"));
        let settings=Menu::build("mui_settings",&cfg,true,false);
        assert!(!settings.items.iter().any(|i| i.kind.name()=="plugins"));
        assert!(layout("camera").unwrap().plain);
        assert!(layout("display").unwrap().plain);
        assert!(!layout("plugin:modern-ui:cameras").unwrap().plain);
        assert_eq!(layout("plugin:modern-ui:cameras").unwrap().top,0.43);
    }
    #[test]
    fn long_pages_keep_back_visible_and_scroll_both_ends_into_view() {
        let _skin = Skin::new(); let l = layout("keys_all").unwrap();
        let mut m = Menu::new("keys_all", "controls".into());
        for i in 0..100 { m.add(Kind::Key(format!("action{i}")), format!("action{i}"), String::new()); }
        m.add(Kind::Exit, "back".into(), String::new());
        let mut ui = Ui::default(); ui.push(m); let m = &mut ui.stack[0];
        m.sel = 99; m.scroll(1.0);
        assert!(m.y(99) >= m.skin_bottom(l) - 1e-6);
        assert_eq!(m.y(100), l.bottom);
        let offset = m.off; m.sel = 100; m.scroll(1.0); assert_eq!(m.off, offset);
        m.sel = 0; m.scroll(1.0); assert_eq!(m.off, 0.0); assert_eq!(m.y(0), l.top);
    }
    #[test]
    fn hover_and_click_require_the_visible_horizontal_bounds() {
        let _skin = Skin::new(); let mut cfg = Cfg::new(); let mut ui = Ui::default(); ui.enter("main", &mut cfg);
        ui.stack[0].hits = vec![(0, [-0.79, 0.05, -0.65, 0.13]), (1, [-0.79, -0.05, -0.50, 0.01])];
        ui.point(0.7, -0.02, &cfg); assert_eq!(ui.stack[0].sel, 0);
        assert_eq!(ui.click(0x201, 0.7, 0.09), 0);
        ui.point(-0.70, -0.02, &cfg); assert_eq!(ui.stack[0].sel, 1);
        assert_eq!(ui.click(0x201, -0.70, -0.02), 13);
    }
    #[test]
    fn preset_refresh_keeps_the_selected_label_when_lua_callbacks_are_recycled() {
        let mut old=Menu::new("plugin:test:cameras","cameras".into());
        let mut new=Menu::new("plugin:test:cameras","cameras".into());
        for (i,name) in ["legacy","balanced","elevated","apply elevated"].iter().enumerate() {
            old.add(Kind::Do(format!("plug:press test {i}")),name.to_string(),String::new());
            new.add(Kind::Do(format!("plug:press test {}",3-i)),name.to_string(),String::new());
        }
        old.sel=2; new.restore_selection(&old); assert_eq!(new.sel,2);
        old.sel=3; new.items[3].text="applied".into();new.restore_selection(&old);assert_eq!(new.sel,3);
    }
    #[test]
    fn typed_numbers_apply_on_enter_and_escape_cancels() {
        let _skin = Skin::new(); let mut cfg = Cfg::new(); let mut ui = Ui::default();
        let mut m = Menu::new("camera", "camera".into()); m.add(Kind::Num("START_FOV_1".into(), 30.0, 160.0, 1.0), "fov".into(), String::new()); ui.push(m);
        let before = cfg.f("START_FOV_1"); ui.act(13, '\0', &mut cfg); ui.number.as_mut().unwrap().1 = "105".into();
        assert_eq!(cfg.f("START_FOV_1"), before); assert_eq!(ui.act(13, '\0', &mut cfg), Out::Set("START_FOV_1".into())); assert_eq!(cfg.f("START_FOV_1"), 105.0);
        ui.act(13, '\0', &mut cfg); ui.number.as_mut().unwrap().1 = "90".into(); ui.act(27, '\0', &mut cfg); assert_eq!(cfg.f("START_FOV_1"), 105.0);
    }
    #[test]
    fn disabling_the_skin_restores_original_layout() {
        { let _skin = Skin::new(); assert!(enabled()); }
        assert!(!enabled()); let cfg = Cfg::new(); let m = Menu::build("main", &cfg, false, false);
        assert!((m.y(0) - 0.59).abs() < 1e-6); assert!(!dressed().mouse);
    }
}
