//! Packed aesthetics lifecycle, scoreboard, real replay-time and gameplay tests.
use super::*;
const MENU: Place = Place { game: false, online: false, level: 2, between: true };

#[test]
#[ignore = "requires a packaged modern-ui.rclp in RCL_AESTHETICS"]
fn aesthetics_copy_rescan_enable_uses_only_the_package_and_stock_defaults() {
    let _one=one();
    let dir=std::env::temp_dir().join(format!("rcl-aesthetics-copy-{}",std::process::id()));
    let _=std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir).unwrap();
    let mut cfg=Cfg::new();
    let mut p=Plugins::at(dir.clone(),&cfg); p.settle(MENU);
    assert!(p.all.is_empty());
    std::fs::copy(std::env::var("RCL_AESTHETICS").unwrap(),dir.join("modern-ui.rclp")).unwrap();
    p.scan(&cfg); p.settle(MENU);
    assert!(p.find("modern-ui").is_some() && !p.runs("modern-ui"),"copying discovers the plugin without silently enabling it");
    p.switch("modern-ui",true,&mut cfg); p.settle(MENU);
    assert!(p.runs("modern-ui"),"{}",p.all[0].why);
    assert_eq!(cfg.i("MAX_FPS"),360);
    let menus=String::from_utf8(p.all[0].files["menus.txt"].clone()).unwrap();
    crate::menu::lay(&menus);
    let mut ui=crate::menu::Ui::default(); ui.enter("mui_graphics",&mut cfg);
    for key in [".FLOOR_STYLE", ".BIKE_FINISH"] {
        assert_eq!(cfg.s(key),"1");
        assert!(ui.stack[0].items.iter().any(|i|i.kind.name()==key));
    }
    assert_eq!(cfg.i("FLOOR_DETAIL"),3);
    assert_eq!(cfg.i("TEXTURE_MODE_2"),9987);
    p.quit(); drop(p);
    let mut p=Plugins::at(dir.clone(),&cfg); p.settle(MENU);
    assert!(p.runs("modern-ui"));
    crate::menu::lay(""); p.quit(); std::fs::remove_dir_all(dir).unwrap();
}

fn installed(name: &str) -> (Plugins, Cfg, PathBuf) {
    let dir = std::env::temp_dir().join(format!("rcl-aesthetics-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let package = std::fs::read(std::env::var("RCL_AESTHETICS").expect("RCL_AESTHETICS package path")).unwrap();
    std::fs::write(dir.join("modern-ui.rclp"), package).unwrap();
    let mut cfg = Cfg::new();
    cfg.set("RCL_PLUGINS_ON", "modern-ui");
    let mut plugins = Plugins::at(dir.clone(), &cfg);
    plugins.snap = Rc::new(Snap { width: 1920.0, fps: 60, ..Default::default() });
    plugins.settle(MENU);
    let p = &plugins.all[plugins.find("modern-ui").unwrap()];
    assert!(p.running, "{}", p.why);
    assert!(!p.host.info.may("web") && !p.host.info.may("credentials"));
    (plugins, cfg, dir)
}

#[test]
#[ignore = "requires a packaged modern-ui.rclp in RCL_AESTHETICS"]
fn aesthetics_exit_disable_and_reenable_keep_the_plugin() {
    let _one = one();
    let (mut p, mut cfg, dir) = installed("lifecycle");
    for page in ["", "help", "cameras", "walls"] {
        assert!(!p.page("modern-ui", page).unwrap().is_empty());
        assert!(p.runs("modern-ui"), "closing a page does not disable or remove it");
    }
    let i = p.find("modern-ui").unwrap();
    let menus = String::from_utf8(p.all[i].files["menus.txt"].clone()).unwrap();
    crate::menu::lay(&menus);
    let settings=crate::menu::Menu::build("mui_settings",&cfg,false,false);
    assert!(settings.items.iter().any(|i| i.kind.name()=="plugins"));
    let pause=crate::menu::Menu::build("main",&cfg,true,false);
    assert!(!pause.items.iter().any(|i| i.kind.name()=="plugins"));
    crate::menu::lay("");
    p.switch("modern-ui", false, &mut cfg);
    p.settle(MENU);
    assert!(!p.runs("modern-ui") && p.find("modern-ui").is_some());
    assert!(dir.join("modern-ui.rclp").exists());
    assert!(p.all[i].host.replaces.is_empty());
    assert!(!p.replaces("explosions") && cfg.b("EXPLOSION"), "disabling restores the player's effect setting");
    p.switch("modern-ui", true, &mut cfg);
    p.settle(MENU);
    assert!(p.runs("modern-ui"));
    assert!(p.replaces("explosions") && cfg.b("EXPLOSION"), "effect suppression does not rewrite settings");
    p.quit();
    drop(p);
    let mut p = Plugins::at(dir.clone(), &cfg);
    p.snap = Rc::new(Snap { width: 1440.0, fps: 60, ..Default::default() });
    p.settle(MENU);
    assert!(p.runs("modern-ui"), "enabled state survives a clean restart");
    p.quit();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "requires a packaged modern-ui.rclp in RCL_AESTHETICS"]
fn aesthetics_menu_animation_and_gameplay_stay_within_host_limits() {
    let _one = one();
    let (mut p, _, dir) = installed("drawing");
    for frame in 0..4800 {
        Rc::make_mut(&mut p.snap).clock=frame as f64/60.0;
        Rc::make_mut(&mut p.snap).motion=true;
        Rc::make_mut(&mut p.snap).scale=1.0;
        Rc::make_mut(&mut p.snap).menu="main".into();
        if frame % 60 == 0 { p.every(c"on_tick", &[]); }
        let draws = p.draw(c"on_frame_menu");
        assert!(!draws.is_empty(), "frame {frame}: {}", p.all[0].why);
        p.frame();
        assert!(p.runs("modern-ui"), "frame {frame}: {}", p.all[0].why);
    }
    p.snap = Rc::new(Snap { time: Some(1.0), width: 1440.0, fps: 60,
        me: Some(Me { name: "Test Player".into(), alive: true, speed: 50.0,
            rubber: 0.4, rubber_max: 5.0, brakes: 0.8, ..Default::default() }),
        shows: vec!["HUD", "SPEED", "RUBBER", "BRAKE", "SCORE", "ALIVE", "PING", "FPS", "TIME"],
        ..Default::default() });
    for _ in 0..240 {
        assert!(!p.draw(c"on_frame_hud").is_empty());
        assert!(p.draw(c"on_frame_menu").is_empty());
        p.frame();
    }
    assert!(p.replaces("scores"), "the plugin draws the authoritative score snapshot");
    assert!(p.replaces("explosions"));
    assert!(p.runs("modern-ui"), "{}", p.all[0].why);
    p.quit();
    std::fs::remove_dir_all(dir).unwrap();
}

fn standings() -> (Vec<crate::hud::Row>, Vec<crate::hud::TeamRow>) {
    use crate::hud::{Row, TeamRow};
    let teams = [("Team purple",1730,[10.0,3.0,15.0]), ("Team orange",1550,[15.0,7.0,0.0]),
        ("Team ugly",1760,[5.0,10.0,7.0]), ("Team gold",2060,[15.0,13.0,0.0]), ("Team blue",-10,[2.0,7.0,15.0])]
        .into_iter().enumerate().map(|(i,(name,score,color))| TeamRow { id:i as u16+1, name:name.into(), score, color:color.map(|c|c/15.0) }).collect();
    let players = [("olive",780,4), ("maGiFl",710,3), ("ellis",550,1), ("Googol",510,1),
        ("GooSeD",510,2), ("Toasty",240,3), ("Kane",220,2), ("reserve",0,5)]
        .into_iter().enumerate().map(|(i,(name,score,team))| Row { id:i as u16+1, name:name.into(), score, team,
            color:[1.0,0.0,1.0], ping:0.020+i as f64*0.010, alive:i==0, active:i!=7, me:i==0, ..Default::default() }).collect();
    (players,teams)
}
fn board_text(p: &mut Plugins) -> Vec<(String, f32, f32, [f32;4])> {
    let drawings=p.draw(c"on_frame_hud");
    assert!(p.runs("modern-ui"), "{}",p.all[0].why);
    p.frame();
    drawings.into_iter().flat_map(|(_,_,draws)|draws).filter_map(|d| match d {
        Draw::Text(x,y,_,s,c)=>Some((s,x,y,c)),_=>None
    }).collect()
}

#[test]
#[ignore = "requires a packaged modern-ui.rclp in RCL_AESTHETICS"]
fn aesthetics_scoreboard_uses_complete_snapshots_without_inferred_kills_or_deaths() {
    let _one=one();
    let (mut p,_,dir)=installed("scoreboard");
    crate::native_font::install("scoreboard-test",Some(&p.all[0].files["fonts/manrope.ttf"]));
    p.snap=Rc::new(Snap { scoreboard:standings(), scores:true, width:1920.0, scale:1.0, time:Some(240.0), ..Default::default() });
    // Joining halfway through a match: no earlier on_death or on_round calls.
    let text=board_text(&mut p);
    let has=|s:&str| text.iter().any(|t|t.0==s);
    for s in ["scoreboard","this match","780","2060","away","riding","out","8 riders  /  ping in ms"] {assert!(has(s),"missing {s}");}
    assert!(!has("kills") && !has("deaths"));
    let player=text.iter().find(|t|t.0=="olive").unwrap();
    let gold=text.iter().find(|t|t.0=="Team gold").unwrap();
    assert_eq!(player.3,gold.3,"rider uses actual team colour, not personal colour");
    assert!(player.1>gold.1);
    let order=["Team gold","Team ugly","Team purple","Team orange","Team blue"].map(|n|text.iter().find(|t|t.0==n).unwrap().2);
    assert!(order.windows(2).all(|y|y[0]<y[1]),"all five teams ranked vertically");

    // Distinct IDs can have identical display names; membership stays correct.
    let s=Rc::make_mut(&mut p.snap);
    s.scoreboard.1[0].name="same name".into(); s.scoreboard.1[3].name="same name".into();
    s.scoreboard.0[0].team=1; s.scoreboard.0[0].score=-12;
    let text=board_text(&mut p);
    let player=text.iter().find(|t|t.0=="olive").unwrap();
    assert!(player.3[2]>0.99 && player.3[0]<0.70,"team switch matches by ID even with duplicate names");
    assert!(text.iter().any(|t|t.0=="-12"));

    // Match reset and roster changes replace the table; no accumulated counters.
    let s=Rc::make_mut(&mut p.snap); s.scoreboard.0.truncate(1); s.scoreboard.0[0].score=0; s.scoreboard.0[0].team=0; s.scoreboard.1.clear();
    let text=board_text(&mut p);
    assert!(text.iter().any(|t|t.0=="1 riders  /  ping in ms"));
    assert!(!text.iter().any(|t|["780","2060","-12","teams","kills","deaths"].contains(&t.0.as_str())));
    let player=text.iter().find(|t|t.0=="olive").unwrap(); assert_eq!(player.3,[1.0,0.0,1.0,1.0]);

    // Keep the local rider visible below the first 20, even without game.me().
    let s=Rc::make_mut(&mut p.snap);
    s.scoreboard.0=(0..25).map(|i|crate::hud::Row {id:i+1,name:format!("rider {i}"),score:25-i as i32,me:i==24,active:true,..Default::default()}).collect();
    let text=board_text(&mut p);
    assert!(text.iter().any(|t|t.0=="rider 24"));
    assert!(!text.iter().any(|t|t.0=="rider 19"));
    assert!(text.iter().any(|t|t.0=="25 riders  /  ping in ms"));
    for row in &mut Rc::make_mut(&mut p.snap).scoreboard.0 { row.name=format!("a long player name that must fit the scoreboard {}",row.id); }
    for frame in 0..240 {
        if frame % 6 == 0 { Rc::make_mut(&mut p.snap).scoreboard.0[0].ping+=0.001; }
        board_text(&mut p);
    }
    crate::native_font::install("",None);
    p.quit();std::fs::remove_dir_all(dir).unwrap();
}

/// Optional real OpenGL/DirectWrite capture of the same five-team fixture as
/// the source client. It is test-only, never a production score substitute.
#[test]
#[ignore = "requires RCL_AESTHETICS and RCL_AESTHETICS_CAPTURE_DIR plus a graphics context"]
fn aesthetics_scoreboard_render_capture() {
    let _one=one();
    let Some(out)=std::env::var_os("RCL_AESTHETICS_CAPTURE_DIR") else {return};
    let out=PathBuf::from(out);std::fs::create_dir_all(&out).unwrap();
    let (mut p,cfg,dir)=installed("scoreboard-render");
    for (width,height) in [(800,600),(1280,800),(1920,1080)] {
        let _window=crate::win::Window::open("Aesthetics scoreboard test",width,height,false).unwrap();
        let mut r=crate::render::Renderer::new().unwrap();r.size=(width,height);
        let mut look=super::look::Look::default();super::look::apply(&mut look,&p.running(),&cfg,&mut r);
        p.snap=Rc::new(Snap {scoreboard:standings(),scores:true,width:1080.0*width as f32/height as f32,scale:height as f32/1080.0,time:Some(240.0),..Default::default()});
        super::app::plug_draw(&mut p,&mut r,&mut crate::menu::Ui::default(),c"on_frame_hud");
        let pixels=r.frame(&[0.0;16],true);
        crate::write_bmp(out.join(format!("scoreboard-{width}x{height}.bmp")).to_str().unwrap(),width,height,&pixels).unwrap();
        assert!(crate::native_font::enabled() && p.runs("modern-ui"));p.frame();
    }
    crate::native_font::install("",None);p.quit();std::fs::remove_dir_all(dir).unwrap();
}
