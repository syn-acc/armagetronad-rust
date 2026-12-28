//! Source-client browser presentation, enabled only by an installed menu layout.
use super::*;

const TOP: f32 = 0.445;
const GAP: f32 = 0.078;
const BOTTOM: f32 = -0.61;
const VISIBLE: usize = 14;

impl Browser {
    fn skin_first(&self) -> usize { self.m.off.max(0.0) as usize }
    fn skin_scroll(&mut self) {
        let first = self.skin_first();
        if self.m.sel > 0 {
            let row = self.m.sel - 1;
            self.m.off = if row < first { row as f32 } else if row >= first + VISIBLE { (row + 1 - VISIBLE) as f32 } else { first as f32 };
        }
        self.m.off = self.m.off.min(self.show.len().saturating_sub(VISIBLE) as f32);
    }
    fn skin_row(&self, x: f32, y: f32) -> Option<usize> {
        if !(-0.94..=0.92).contains(&x) || !(BOTTOM..=TOP + GAP * 0.45).contains(&y) { return None }
        let row = ((TOP - y) / GAP).round() as usize + self.skin_first();
        (row < self.show.len()).then_some(row + 1)
    }
    pub fn point(&mut self, x: f32, y: f32) -> bool {
        if !skinned() || self.m.sel == 0 { return false }
        let x = x / self.view_aspect;
        let old = self.m.sel;
        if let Some(row) = self.skin_row(x, y) { self.m.sel = row; self.navigated = true; }
        old != self.m.sel
    }
    /// A star changes a bookmark, never joins; clicking search explicitly takes text focus.
    pub fn click(&mut self, button: u16, x: f32, y: f32, cfg: &mut Cfg) -> Option<String> {
        if !skinned() { return self.key(match button { 0x201 => 13, 0x203 => 27, 0x204 => 0x26, 0x205 => 0x28, _ => 0 }, '\0', cfg) }
        let x = x / self.view_aspect;
        if button == 0x203 { return Some("close".into()) }
        if button == 0x204 || button == 0x205 {
            self.navigated = true;
            let focused = self.m.sel == 0;
            if focused { self.m.off = (self.m.off + if button == 0x204 { -3.0 } else { 3.0 }).max(0.0).min(self.show.len().saturating_sub(VISIBLE) as f32); }
            else { return self.key(if button == 0x204 { 0x26 } else { 0x28 }, '\0', cfg) }
            return None
        }
        if button != 0x201 { return None }
        if (-0.925..0.925).contains(&x) && (0.61..0.70).contains(&y) { if x > 0.82 { self.find.clear(); self.reset_list(); self.sort(cfg); } self.search_forced = true; self.m.sel = 0; self.m.cur = self.find.chars().count(); return None }
        if (-0.90..-0.70).contains(&x) && (-0.96..-0.87).contains(&y) { return Some("close".into()) }
        if (0.62..0.92).contains(&x) && (-0.96..-0.87).contains(&y) { self.refresh(); return None }
        if (0.49..0.57).contains(&y) {
            let key = if x > 0.68 { 1 } else if x > 0.38 { 2 } else { 0 };
            self.ascending = if self.key == key { !self.ascending } else { false }; self.key = key;
            self.reset_list(); self.sort(cfg); return None
        }
        if let Some(row) = self.skin_row(x, y) {
            self.m.sel = row; self.navigated = true;
            if x < -0.84 { self.act(0, 'b', cfg); return None }
            return self.key(13, '\0', cfg)
        }
        None
    }
    pub(super) fn reset_list(&mut self) { self.m.off = 0.0; self.navigated = false; if self.m.sel != 0 { self.m.sel = 1 } }
    fn refresh(&mut self) { if self.now() - self.last_refresh > 2.0 { self.last_refresh = self.now(); self.ask_all(); self.call(); } }
    fn draw_loading(&self, r: &mut Renderer) {
        let ink=dressed().text; let accent=[0.89,1.0,0.22];
        text(r,1.0,-0.55,0.05,0.07,if self.lan.is_some() {"finding nearby servers"} else {"finding servers"},1.4,ink);
        text(r,1.0,-0.55,-0.09,0.03,"escape / cancel",1.4,ink);
        let scale=(r.size.1 as f32/600.0).max(1.0);
        let (dx,dy)=(scale*2.0/r.size.0 as f32,scale*2.0/r.size.1 as f32);
        let phase=if crate::win::menu_motion() {(self.now() as f32*65.0)%150.0} else {95.0};
        let route=[(0.0f32,0.0f32),(36.0,0.0),(36.0,7.0),(63.0,7.0),(63.0,0.0),(105.0,0.0)];
        let mut walked=0.0;
        for points in route.windows(2) {
            let ((x,y),(x2,y2))=(points[0],points[1]); let (vx,vy)=(x2-x,y2-y); let len=vx.abs()+vy.abs();
            for (a,b,alpha) in [(0.0,1.0,0.38),(((phase-walked-32.0)/len).max(0.0),((phase-walked)/len).min(1.0),0.96)] {
                if b<=a {continue}
                let (x1,y1,x2,y2)=(-0.55+dx*(x+a*vx),-0.021+dy*(y+a*vy),-0.55+dx*(x+b*vx),-0.021+dy*(y+b*vy));
                r.rect(x1.min(x2)-dx*0.6,y1.min(y2)-dy*0.6,x1.max(x2)+dx*0.6,y1.max(y2)+dy*0.6,[accent[0],accent[1],accent[2],alpha]);
            }
            walked+=len;
        }
    }
    pub(super) fn draw_skin(&mut self, r: &mut Renderer, frame: u32) {
        if self.loading { self.draw_loading(r); return }
        self.skin_scroll(); self.view_aspect = aspect_w(r.size);
        let a = self.view_aspect; let d = dressed(); let ink = d.text;
        let muted = [0.57,0.64,0.76]; let accent = [0.89,1.0,0.22];
        let line = [0.16,0.20,0.29,1.0];
        r.rect(-1.0,-1.0,1.0,1.0,[0.016,0.020,0.024,1.0]);
        text(r,a,-0.90,0.855,0.078,"server browser",1.8,ink);
        let count = if self.find.is_empty() { format!("{} {}",self.show.len(),if self.show.len()==1 {"server"} else {"servers"}) } else { format!("{} of {} servers",self.show.len(),self.all.len()) };
        text(r,a,-0.90,0.765,0.034,&count,1.8,muted);
        r.rect(-0.925*a,0.61,0.925*a,0.70,[0.035,0.045,0.075,1.0]);
        let c = if self.m.sel==0 { accent } else { [0.16,0.20,0.29] };
        r.rect(-0.925*a,0.61,0.925*a,0.613,[c[0],c[1],c[2],1.0]);
        let shown = if self.find.is_empty() { "search servers or players" } else { &self.find };
        text(r,a,-0.89,0.655,0.038,shown,1.56,if self.find.is_empty() {muted} else {ink});
        if self.m.sel==0 && frame&32==0 {
            let before: String=self.find.chars().take(self.m.cur).collect();
            let cursor=(-0.89*a + display_width(&before,0.038,r.size)).min(0.72*a);
            r.rect(cursor,0.638,cursor+2.0/r.size.0 as f32,0.675,[accent[0],accent[1],accent[2],1.0]);
        }
        text(r,a,0.85,0.655,0.030,if self.find.is_empty() {"/"} else {"x"},0.05,muted);
        for (x,name,key) in [(-0.80,"server",0),(0.43,"users",2),(0.71,"ping",1)] {
            text(r,a,x,0.535,0.031,name,0.15,if self.key==key {accent} else {muted});
            if self.key==key {
                let (cx,cy,dy)=((x+0.153)*a,0.535,if (key==2)==self.ascending {0.006} else {-0.006});
                r.flat(T::None); r.tri([[cx-0.006*a,cy-dy,0.0,0.0,0.0],[cx+0.006*a,cy-dy,0.0,0.0,0.0],[cx,cy+dy,0.0,0.0,0.0]],[[accent[0],accent[1],accent[2],1.0];3]);
            }
        }
        r.rect(-0.925*a,0.49,0.925*a,0.492,line);
        for (row,index) in self.show.iter().enumerate().skip(self.skin_first()).take(VISIBLE) {
            let s=&self.all[*index]; let y=TOP-(row-self.skin_first()) as f32*GAP; let on=self.m.sel==row+1;
            if on { r.rect(-0.925*a,y-0.039,0.925*a,y+0.039,[0.04,0.05,0.065,1.0]); r.rect(-0.925*a,y-0.039,-0.925*a+1.0/r.size.0 as f32,y+0.039,[0.65,0.72,0.83,0.8]); }
            let color=if s.kept {accent} else {muted}; let color=[color[0],color[1],color[2],1.0];
            r.flat(T::None);
            let (cx,dy)=(-0.875*a,0.014); let dx=dy*r.size.1 as f32/r.size.0 as f32;
            for i in 0..10 { let point=|i:usize| { let angle=std::f32::consts::TAU*i as f32/10.0+std::f32::consts::FRAC_PI_2; let k=if i%2==0 {1.0} else {0.4}; [cx+angle.cos()*dx*k,y+angle.sin()*dy*k,0.0] }; r.line(point(i),point(i+1),color,color,false); }
            let h=crate::menu::text_height().min(0.055);
            text(r,a,-0.80,y,h,&s.name,1.16,ink);
            text(r,a,0.43,y,h,&if s.known && !s.dead() {format!("{}/{}",s.users,s.most)} else {"-".into()},0.23,ink);
            text(r,a,0.71,y,h,&if s.known && !s.dead() {format!("{} ms",(s.ping*1000.0) as u32)} else {"-".into()},0.21,ink);
        }
        if self.show.is_empty() { text(r,a,-0.8,TOP,0.05,if self.loading {"finding servers..."} else {"no matching servers"},1.6,muted); }
        r.rect(-0.925*a,-0.68,0.925*a,-0.678,line);
        if let Some(s)=self.m.sel.checked_sub(1).and_then(|i|self.show.get(i)).map(|i|&self.all[*i]) {
            let names=s.names.lines().filter(|s|!s.is_empty()).collect::<Vec<_>>().join(", ");
            text(r,a,-0.9,-0.735,0.031,&format!("players  /  {}",if names.is_empty() {"no one playing yet"} else {&names}),1.8,muted);
            let mut details=if s.polling() {"checking connection"} else if s.dead() {"unreachable"} else if s.users>=s.most {"server full"} else {""}.to_string();
            for value in [&s.release,&s.options] { if !value.is_empty() { if !details.is_empty() {details+="  /  ";} details+=value; } }
            text(r,a,-0.9,-0.795,0.029,&details,1.8,muted); text(r,a,-0.9,-0.85,0.027,&s.url,1.8,muted);
        } else { text(r,a,-0.9,-0.735,0.031,if self.find.is_empty() {"refresh to check for available servers"} else {"try another search or clear the field"},1.8,muted); }
        text(r,a,-0.9,-0.91,0.045,"back",0.25,muted); text(r,a,0.64,-0.91,0.045,"refresh",0.28,muted);
        text(r,a,-0.44,-0.91,0.028,"click to join / scroll to browse",1.0,muted);
    }
}
fn text(r:&mut Renderer,a:f32,x:f32,y:f32,h:f32,s:&str,room:f32,color:[f32;3]) {
    let mut value=s.to_string();
    let width=|s:&str| display_width(&plain(s),h,r.size);
    if width(&value)>room*a { while !value.is_empty() && width(&(value.clone()+"..."))>room*a {value.pop();} value+="..."; }
    r.text(x*a,y,h*0.5*r.size.1 as f32/r.size.0 as f32,h,&value,-1,[color[0],color[1],color[2],1.0],None,Codes::Use);
}
