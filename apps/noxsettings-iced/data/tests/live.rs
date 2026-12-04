//! Read-only checks against the real system: `cargo test -p data -- --ignored --nocapture`.
//! They only read state (pactl list, wpa_cli status, swaymsg get_outputs).

#[test]
#[ignore]
fn live_audio() {
    let a = data::audio::load().expect("pactl works");
    println!("default output: {:?}", a.output.default_device().map(|d| (&d.title, d.volume)));
    for d in &a.output.devices { println!("  out {:?} {:?} {:?}", d.title, d.kind, d.description); }
    for d in &a.input.devices { println!("  in  {:?} {:?} {:?}", d.title, d.kind, d.description); }
    for s in &a.streams { println!("  app {} - {} {:?}", s.app, s.media, s.volume); }
    for c in &a.cards { println!("  card {} [{}] {:?}", c.description, c.active, c.profiles.iter().map(|p| &p.description).collect::<Vec<_>>()); }
    println!("voice isolation: {}", a.voice_isolation);
    assert!(!a.output.devices.is_empty());
}

#[test]
#[ignore]
fn live_network() {
    let n = data::network::load();
    println!("{:#?}", n.wired);
    if let Some(w) = &n.wifi {
        println!("wifi {} {} {:?} {:?} ip={:?}", w.interface, w.state_label(), w.ssid, w.frequency, w.ip);
        for s in &w.saved { println!("  saved {:?}", s); }
        for ap in w.access_points.iter().take(8) { println!("  ap {:?}", ap); }
    }
    println!("error={:?} blocked={} airplane={}", n.wifi_error, n.wifi_blocked, n.airplane);
}

#[test]
#[ignore]
fn live_displays() {
    let d = data::display::load().expect("swaymsg works");
    for o in &d.outputs {
        println!("{} [{}] {} at {},{} scale {} {:?} wallpaper={:?}", o.name, o.id, o.mode.to_sway(), o.x, o.y, o.scale, o.transform, d.wallpaper(&o.id));
        println!("  resolutions: {:?}", o.resolutions());
    }
    println!("library: {:?}", data::display::wallpaper_library());
}

/// Writes, but only values identical to the current ones (nothing visibly
/// changes), plus a voice-isolation load/unload. Checks defaults are kept.
#[test]
#[ignore]
fn live_writes_without_changes() {
    use data::audio::{self, Direction};
    let before = audio::load().unwrap();
    let out = before.output.default_device().unwrap().clone();
    audio::set_volume(Direction::Output, &out.name, out.volume.level).expect("set same volume");
    for c in &before.cards {
        audio::set_card_profile(&c.name, &c.active).expect("set same profile");
    }
    audio::set_voice_isolation(true).expect("load echo-cancel");
    let mid = audio::load().unwrap();
    println!("voice isolation loaded: {} inputs: {:?}", mid.voice_isolation, mid.input.devices.iter().map(|d| &d.title).collect::<Vec<_>>());
    assert!(mid.voice_isolation);
    audio::set_voice_isolation(false).expect("unload echo-cancel");
    let after = audio::load().unwrap();
    assert!(!after.voice_isolation);
    assert_eq!(after.output.default, before.output.default, "default output unchanged");
    assert_eq!(after.input.default, before.input.default, "default input unchanged");
    assert!((after.output.default_device().unwrap().volume.level - out.volume.level).abs() < 0.01);

    let d = data::display::load().unwrap();
    data::display::apply(&d.outputs).expect("re-apply current outputs");
    let again = data::display::load().unwrap();
    assert_eq!(again.outputs, d.outputs, "outputs unchanged after re-apply");
    let first = &d.outputs[0];
    let wp = d.wallpaper(&first.id).unwrap().to_path_buf();
    data::display::set_wallpaper(&first.id, &wp).expect("set same wallpaper");
    println!("display + wallpaper commands accepted by sway");

    if let Some(w) = data::network::load().wifi {
        data::network::scan(&w.interface).or_else(|e| if e.message.contains("BUSY") { Ok(()) } else { Err(e) }).expect("scan");
        println!("wifi scan accepted");
    }
}
