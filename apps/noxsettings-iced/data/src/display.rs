//! Displays and wallpapers through sway (`swaymsg`). Replaces the
//! hyprctl/nwg-displays backend of the Arch settings app.
//!
//! Changes apply live with `swaymsg output ...`. Saving writes
//! `~/.config/sway/noxsettings.conf` (outputs addressed by make/model/serial,
//! so they survive being plugged into another port) and makes sure the sway
//! config includes it at the end, after its own output lines.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::command::{self, Error};
use crate::environment;

const INCLUDE_LINE: &str = "include ~/.config/sway/noxsettings.conf";
const IMAGE_EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    /// Refresh rate in mHz (165001 = 165.001 Hz)
    pub refresh: u32,
}

impl Mode {
    /// sway's syntax: 1920x1080@165.001Hz
    pub fn to_sway(self) -> String {
        format!("{}x{}@{}.{:03}Hz", self.width, self.height, self.refresh / 1000, self.refresh % 1000)
    }

    pub fn resolution_label(self) -> String {
        format!("{} × {}", self.width, self.height)
    }

    pub fn refresh_label(self) -> String {
        format!("{} Hz", (self.refresh as f32 / 1000.0).round() as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transform {
    Normal,
    Rotate90,
    Rotate180,
    Rotate270,
}

impl Transform {
    pub const ALL: [Transform; 4] = [Transform::Normal, Transform::Rotate90, Transform::Rotate180, Transform::Rotate270];

    fn from_sway(s: &str) -> Self {
        match s {
            "90" => Transform::Rotate90,
            "180" => Transform::Rotate180,
            "270" => Transform::Rotate270,
            _ => Transform::Normal,
        }
    }

    pub fn to_sway(self) -> &'static str {
        match self {
            Transform::Normal => "normal",
            Transform::Rotate90 => "90",
            Transform::Rotate180 => "180",
            Transform::Rotate270 => "270",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Transform::Normal => "Normal",
            Transform::Rotate90 => "90°",
            Transform::Rotate180 => "180°",
            Transform::Rotate270 => "270°",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    /// Connector, e.g. DP-3 (changes if the cable moves)
    pub name: String,
    /// "make model serial", how sway can address this exact monitor
    pub id: String,
    pub make: String,
    pub model: String,
    pub enabled: bool,
    pub mode: Mode,
    /// Every supported mode, best first
    pub modes: Vec<Mode>,
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    pub transform: Transform,
    pub adaptive_sync: bool,
}

impl Output {
    /// Resolutions this output supports, largest first, no duplicates
    pub fn resolutions(&self) -> Vec<(u32, u32)> {
        let mut r: Vec<(u32, u32)> = Vec::new();
        for m in &self.modes {
            if !r.contains(&(m.width, m.height)) {
                r.push((m.width, m.height));
            }
        }
        r
    }

    /// Refresh rates available at a resolution, highest first
    pub fn refresh_rates(&self, width: u32, height: u32) -> Vec<Mode> {
        self.modes.iter().copied().filter(|m| m.width == width && m.height == height).collect()
    }

    /// The `output` command that recreates this output's state
    fn sway_settings(&self) -> String {
        if !self.enabled {
            return "disable".to_string();
        }
        format!(
            "enable mode {} position {} {} scale {} transform {} adaptive_sync {}",
            self.mode.to_sway(),
            self.x,
            self.y,
            self.scale,
            self.transform.to_sway(),
            if self.adaptive_sync { "on" } else { "off" },
        )
    }
}

#[derive(Debug, Clone, Default)]
pub struct Displays {
    pub outputs: Vec<Output>,
    /// Wallpaper per output id, as last saved
    pub wallpapers: HashMap<String, PathBuf>,
    /// `output * bg ...` from the sway config, used where no override is set
    pub default_wallpaper: Option<PathBuf>,
}

impl Displays {
    pub fn wallpaper(&self, output_id: &str) -> Option<&Path> {
        self.wallpapers.get(output_id).or(self.default_wallpaper.as_ref()).map(PathBuf::as_path)
    }
}

// ---------------------------------------------------------------- reading

#[derive(Deserialize)]
struct RawMode {
    width: u32,
    height: u32,
    refresh: u32,
}

#[derive(Deserialize)]
struct RawRect {
    x: i32,
    y: i32,
}

#[derive(Deserialize)]
struct RawOutput {
    name: String,
    #[serde(default)]
    make: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    serial: String,
    active: bool,
    #[serde(default)]
    scale: Option<f32>,
    #[serde(default)]
    transform: Option<String>,
    #[serde(default)]
    adaptive_sync_status: Option<String>,
    rect: RawRect,
    current_mode: Option<RawMode>,
    #[serde(default)]
    modes: Vec<RawMode>,
}

pub fn load() -> Result<Displays, Error> {
    let json = command::run("swaymsg", &["-r", "-t", "get_outputs"])?;
    let outputs = parse_outputs(&json).map_err(|e| Error::new("swaymsg", format!("unexpected output: {e}")))?;
    let saved = std::fs::read_to_string(environment::sway_outputs()).unwrap_or_default();
    let config = std::fs::read_to_string(environment::sway_config()).unwrap_or_default();
    Ok(Displays {
        wallpapers: parse_backgrounds(&saved).into_iter().filter(|(id, _)| id != "*").collect(),
        default_wallpaper: parse_backgrounds(&config).remove("*"),
        outputs,
    })
}

fn parse_outputs(json: &str) -> Result<Vec<Output>, serde_json::Error> {
    let raw: Vec<RawOutput> = serde_json::from_str(json)?;
    Ok(raw
        .into_iter()
        .map(|o| {
            let to_mode = |m: &RawMode| Mode { width: m.width, height: m.height, refresh: m.refresh };
            let mut modes: Vec<Mode> = o.modes.iter().map(to_mode).collect();
            modes.sort_by(|a, b| (b.width * b.height, b.refresh).cmp(&(a.width * a.height, a.refresh)));
            modes.dedup();
            let mode = o.current_mode.as_ref().map(to_mode).or(modes.first().copied()).unwrap_or(Mode {
                width: 0,
                height: 0,
                refresh: 0,
            });
            Output {
                id: [o.make.as_str(), o.model.as_str(), o.serial.as_str()].join(" ").trim().to_string(),
                name: o.name,
                make: o.make,
                model: o.model,
                enabled: o.active,
                mode,
                modes,
                x: o.rect.x,
                y: o.rect.y,
                scale: o.scale.filter(|s| *s > 0.0).unwrap_or(1.0),
                transform: Transform::from_sway(o.transform.as_deref().unwrap_or("normal")),
                adaptive_sync: o.adaptive_sync_status.as_deref() == Some("enabled"),
            }
        })
        .collect())
}

/// Split a config line into words, keeping "quoted strings" together
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `output <id> bg <path> <mode>` lines -> id => path (later lines win)
fn parse_backgrounds(config: &str) -> HashMap<String, PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut map = HashMap::new();
    for line in config.lines() {
        let w = words(line.trim());
        if w.len() >= 4 && w[0] == "output" && w[2] == "bg" && !w[3].starts_with('#') {
            let path = match w[3].strip_prefix("~/") {
                Some(rest) => PathBuf::from(&home).join(rest),
                None => PathBuf::from(&w[3]),
            };
            map.insert(w[1].clone(), path);
        }
    }
    map
}

// ---------------------------------------------------------------- changing

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn swaymsg(cmd: &str) -> Result<(), Error> {
    let out = command::run("swaymsg", &[cmd])?;
    // swaymsg prints sway's error but still exits 0 for some failures
    if out.contains("\"success\": false") || out.starts_with("Error") {
        return Err(Error::new("swaymsg", out.trim()));
    }
    Ok(())
}

/// Apply every output's settings live (all at once, so positions that
/// depend on each other don't fight)
pub fn apply(outputs: &[Output]) -> Result<(), Error> {
    let cmd: Vec<String> = outputs
        .iter()
        .map(|o| format!("output {} {}", quote(&o.id), o.sway_settings()))
        .collect();
    if cmd.is_empty() {
        return Ok(());
    }
    swaymsg(&cmd.join("; "))
}

pub fn set_wallpaper(output_id: &str, path: &Path) -> Result<(), Error> {
    swaymsg(&format!("output {} bg {} fill", quote(output_id), quote(&path.to_string_lossy())))
}

/// Write noxsettings.conf and make sure the sway config includes it
pub fn save(displays: &Displays) -> Result<(), Error> {
    let path = environment::sway_outputs();
    std::fs::write(&path, render(displays)).map_err(|e| Error::new("save displays", format!("{}: {e}", path.display())))?;
    ensure_included()
}

fn render(displays: &Displays) -> String {
    let mut s = String::from(
        "# Written by noxsettings (Settings > Displays). Edits here are overwritten\n\
         # the next time display settings are saved; included from the sway config.\n\n",
    );
    for o in &displays.outputs {
        let _ = writeln!(s, "# {}", o.name);
        let _ = writeln!(s, "output {} {}", quote(&o.id), o.sway_settings());
        if let Some(bg) = displays.wallpapers.get(&o.id) {
            let _ = writeln!(s, "output {} bg {} fill", quote(&o.id), quote(&bg.to_string_lossy()));
        }
    }
    s
}

fn ensure_included() -> Result<(), Error> {
    let path = environment::sway_config();
    let config = std::fs::read_to_string(&path).map_err(|e| Error::new("sway config", e.to_string()))?;
    if config.lines().any(|l| l.trim() == INCLUDE_LINE) {
        return Ok(());
    }
    let mut new = config;
    if !new.ends_with('\n') {
        new.push('\n');
    }
    new.push_str("\n# Display and wallpaper settings saved by noxsettings (must stay after the\n# output lines above so they take precedence)\n");
    new.push_str(INCLUDE_LINE);
    new.push('\n');
    std::fs::write(&path, new).map_err(|e| Error::new("sway config", e.to_string()))
}

// ---------------------------------------------------------------- wallpapers

/// Images offered as wallpapers: ~/Pictures/Wallpapers, then sway's own
pub fn wallpaper_library() -> Vec<PathBuf> {
    let mut all = Vec::new();
    for dir in [environment::wallpaper_dir(), PathBuf::from("/usr/share/backgrounds/sway")] {
        let mut found: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| is_image(p))
            .collect();
        found.sort();
        all.extend(found);
    }
    all
}

fn is_image(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Ask for an image with a file dialog (zenity). None if cancelled.
pub fn pick_image() -> Result<Option<PathBuf>, Error> {
    let filter = format!("Images | {}", IMAGE_EXTENSIONS.map(|e| format!("*.{e}")).join(" "));
    match command::run("zenity", &["--file-selection", "--title=Choose a wallpaper", &format!("--file-filter={filter}")]) {
        Ok(out) => Ok(Some(PathBuf::from(out.trim()))),
        // zenity exits 1 when cancelled
        Err(e) if e.message.contains("exit status: 1") || e.message.is_empty() => Ok(None),
        Err(e) => Err(e),
    }
}

/// Copy an image into ~/Pictures/Wallpapers (so it survives the original
/// moving) and return the copy. Reuses an identical file; adds -N on a
/// name clash.
pub fn import_wallpaper(src: &Path) -> Result<PathBuf, Error> {
    let err = |e: std::io::Error| Error::new("import wallpaper", e.to_string());
    let dir = environment::wallpaper_dir();
    if src.parent() == Some(dir.as_path()) {
        return Ok(src.to_path_buf());
    }
    std::fs::create_dir_all(&dir).map_err(err)?;
    let bytes = std::fs::read(src).map_err(err)?;
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("wallpaper");
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("png");
    for n in 0.. {
        let name = if n == 0 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") };
        let dest = dir.join(name);
        match std::fs::read(&dest) {
            Ok(existing) if existing == bytes => return Ok(dest),
            Ok(_) => continue,
            Err(_) => {
                std::fs::write(&dest, &bytes).map_err(err)?;
                return Ok(dest);
            }
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUTS: &str = r#"[
      {"name":"HDMI-A-1","make":"BNQ","model":"BenQ EX240N","serial":"ETX8P03703SL0","active":true,"scale":1.0,
       "transform":"normal","adaptive_sync_status":"disabled","rect":{"x":0,"y":0,"width":1920,"height":1080},
       "current_mode":{"width":1920,"height":1080,"refresh":165003},
       "modes":[{"width":1920,"height":1080,"refresh":60000},{"width":3840,"height":2160,"refresh":60000},
                {"width":1920,"height":1080,"refresh":165003},{"width":1920,"height":1080,"refresh":60000}]},
      {"name":"DP-3","make":"HKC OVERSEAS LIMITED","model":"24E3","serial":"0000000000001","active":false,
       "rect":{"x":1920,"y":0,"width":0,"height":0},"current_mode":null,"modes":[{"width":1920,"height":1080,"refresh":165001}]}
    ]"#;

    #[test]
    fn outputs() {
        let o = parse_outputs(OUTPUTS).unwrap();
        assert_eq!(o[0].id, "BNQ BenQ EX240N ETX8P03703SL0");
        assert_eq!(o[0].mode.to_sway(), "1920x1080@165.003Hz");
        assert_eq!(o[0].resolutions(), [(3840, 2160), (1920, 1080)]);
        let rates: Vec<_> = o[0].refresh_rates(1920, 1080).iter().map(|m| m.refresh).collect();
        assert_eq!(rates, [165003, 60000], "sorted, duplicates removed");
        assert!(!o[1].enabled);
        assert_eq!(o[1].mode.refresh, 165001, "inactive output falls back to its best mode");
        assert_eq!(o[1].scale, 1.0);
    }

    #[test]
    fn sway_commands() {
        let o = parse_outputs(OUTPUTS).unwrap();
        assert_eq!(
            o[0].sway_settings(),
            "enable mode 1920x1080@165.003Hz position 0 0 scale 1 transform normal adaptive_sync off"
        );
        assert_eq!(o[1].sway_settings(), "disable");
    }

    #[test]
    fn backgrounds() {
        let cfg = "output * bg /usr/share/backgrounds/sway/Sway_Wallpaper_Blue_1920x1080.png fill\n\
                   output \"BNQ BenQ EX240N ETX8P03703SL0\" bg \"/home/u/Pictures/Wallpapers/my pic.png\" fill\n\
                   output $primary mode 1920x1080@165Hz\n";
        let bg = parse_backgrounds(cfg);
        assert_eq!(bg["*"], PathBuf::from("/usr/share/backgrounds/sway/Sway_Wallpaper_Blue_1920x1080.png"));
        assert_eq!(bg["BNQ BenQ EX240N ETX8P03703SL0"], PathBuf::from("/home/u/Pictures/Wallpapers/my pic.png"));
        assert_eq!(bg.len(), 2);
    }

    #[test]
    fn render_round_trips_backgrounds() {
        let outputs = parse_outputs(OUTPUTS).unwrap();
        let mut d = Displays { outputs, ..Displays::default() };
        d.wallpapers.insert("BNQ BenQ EX240N ETX8P03703SL0".into(), PathBuf::from("/tmp/a \"b\".png"));
        let text = render(&d);
        assert!(text.contains("output \"HKC OVERSEAS LIMITED 24E3 0000000000001\" disable"));
        let bg = parse_backgrounds(&text);
        assert_eq!(bg.len(), 1);
    }

    #[test]
    fn word_splitting() {
        assert_eq!(words("output \"a b\" bg x"), ["output", "a b", "bg", "x"]);
        assert_eq!(words("  a   b "), ["a", "b"]);
    }
}
