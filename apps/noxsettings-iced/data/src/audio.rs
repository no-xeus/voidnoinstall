//! Audio through PipeWire's PulseAudio interface (`pactl`): devices,
//! volumes, per-app streams, sound card profiles, plus two extras ported
//! from the Arch settings app: "Listen to input" (pw-loopback) and voice
//! isolation (module-echo-cancel with WebRTC processing).

use std::collections::HashMap;

use serde::Deserialize;

use crate::command::{self, Error};
use crate::environment;

/// pactl's 100 % volume
const NORM: f64 = 65536.0;

const ECHO_CANCEL: &str = "module-echo-cancel";
const VOICE_SOURCE: &str = "noxsettings_voice_isolation_source";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Output,
    Input,
}

/// What a device is, so the UI can pick an icon
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Speakers,
    Hdmi,
    Headphones,
    Microphone,
    LineIn,
    Virtual,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volume {
    /// 1.0 = 100 %; can exceed 1.0 if something boosted it
    pub level: f32,
    pub muted: bool,
}

#[derive(Debug, Clone)]
pub struct Device {
    /// pactl name, used to address it
    pub name: String,
    /// Short label, e.g. "Line Out" or "Razer Seiren V3 Mini"
    pub title: String,
    /// Longer description, e.g. the sound card
    pub description: String,
    pub kind: DeviceKind,
    pub volume: Volume,
}

/// Every device in one direction plus which one is the default
#[derive(Debug, Clone, Default)]
pub struct Endpoint {
    pub devices: Vec<Device>,
    pub default: Option<String>,
}

impl Endpoint {
    pub fn default_device(&self) -> Option<&Device> {
        let name = self.default.as_ref()?;
        self.devices.iter().find(|d| &d.name == name)
    }
}

/// An application playing sound
#[derive(Debug, Clone)]
pub struct Stream {
    pub index: u32,
    pub app: String,
    pub media: String,
    pub volume: Volume,
}

#[derive(Debug, Clone)]
pub struct Profile {
    pub name: String,
    pub description: String,
    pub available: bool,
    pub priority: u32,
}

/// A sound card and the profiles it can run (e.g. which HDMI output)
#[derive(Debug, Clone)]
pub struct Card {
    pub name: String,
    pub description: String,
    /// Available profiles plus the active one, highest priority first
    pub profiles: Vec<Profile>,
    pub active: String,
}

#[derive(Debug, Clone, Default)]
pub struct Audio {
    pub output: Endpoint,
    pub input: Endpoint,
    pub streams: Vec<Stream>,
    pub cards: Vec<Card>,
    pub voice_isolation: bool,
}

impl Audio {
    pub fn endpoint(&self, dir: Direction) -> &Endpoint {
        match dir {
            Direction::Output => &self.output,
            Direction::Input => &self.input,
        }
    }

    pub fn endpoint_mut(&mut self, dir: Direction) -> &mut Endpoint {
        match dir {
            Direction::Output => &mut self.output,
            Direction::Input => &mut self.input,
        }
    }
}

// ---------------------------------------------------------------- reading

pub fn load() -> Result<Audio, Error> {
    let list = |what: &str| command::run("pactl", &["-f", "json", "list", what]);
    let info = command::run("pactl", &["-f", "json", "info"])?;
    parse(&info, &list("sinks")?, &list("sources")?, &list("sink-inputs")?, &list("cards")?, &list("modules")?)
        .map_err(|e| Error::new("pactl", format!("unexpected output: {e}")))
}

#[derive(Deserialize)]
struct RawInfo {
    default_sink_name: Option<String>,
    default_source_name: Option<String>,
}

#[derive(Deserialize)]
struct RawChannel {
    value: f64,
}

#[derive(Deserialize)]
struct RawPort {
    name: String,
    description: String,
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Deserialize)]
struct RawNode {
    name: String,
    description: String,
    mute: bool,
    volume: HashMap<String, RawChannel>,
    #[serde(default)]
    properties: HashMap<String, serde_json::Value>,
    #[serde(default)]
    ports: Vec<RawPort>,
    #[serde(default)]
    active_port: Option<String>,
}

#[derive(Deserialize)]
struct RawStream {
    index: u32,
    mute: bool,
    volume: HashMap<String, RawChannel>,
    #[serde(default)]
    properties: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct RawProfile {
    description: String,
    priority: u32,
    available: bool,
}

#[derive(Deserialize)]
struct RawCard {
    name: String,
    #[serde(default)]
    properties: HashMap<String, serde_json::Value>,
    profiles: HashMap<String, RawProfile>,
    active_profile: Option<String>,
}

#[derive(Deserialize)]
struct RawModule {
    name: String,
    #[serde(default)]
    argument: Option<String>,
}

fn prop<'a>(props: &'a HashMap<String, serde_json::Value>, key: &str) -> Option<&'a str> {
    props.get(key).and_then(|v| v.as_str()).filter(|s| !s.is_empty())
}

fn level(channels: &HashMap<String, RawChannel>) -> f32 {
    if channels.is_empty() {
        return 0.0;
    }
    let sum: f64 = channels.values().map(|c| c.value).sum();
    (sum / channels.len() as f64 / NORM) as f32
}

fn device(raw: RawNode, dir: Direction) -> Device {
    let port = raw
        .active_port
        .as_ref()
        .and_then(|a| raw.ports.iter().find(|p| &p.name == a));
    let usb = prop(&raw.properties, "device.bus") == Some("usb");
    let is_virtual = prop(&raw.properties, "device.api").is_none();
    let port_kind = port.map(|p| p.kind.to_ascii_lowercase()).unwrap_or_default();

    let kind = match dir {
        _ if is_virtual => DeviceKind::Virtual,
        Direction::Output if port_kind == "hdmi" => DeviceKind::Hdmi,
        Direction::Output if port_kind == "headphones" || usb => DeviceKind::Headphones,
        Direction::Output => DeviceKind::Speakers,
        Direction::Input if port_kind == "line" => DeviceKind::LineIn,
        Direction::Input => DeviceKind::Microphone,
    };

    // USB devices are best known by product name; built-in cards by port
    // ("Line Out", "Rear Microphone"); HDMI also gets the monitor's name.
    let product = prop(&raw.properties, "device.product.name").or(prop(&raw.properties, "device.description"));
    let title = match (kind, port, product) {
        (DeviceKind::Virtual, _, _) => raw.description.clone(),
        (DeviceKind::Hdmi, Some(p), _) => match prop(&raw.properties, "node.nick") {
            Some(nick) => format!("{} - {nick}", p.description),
            None => p.description.clone(),
        },
        _ if usb => product.unwrap_or(&raw.description).to_string(),
        (_, Some(p), _) => p.description.clone(),
        (_, None, _) => raw.description.clone(),
    };
    let description = match kind {
        DeviceKind::Virtual => "Virtual device".to_string(),
        _ => prop(&raw.properties, "device.description").unwrap_or(&raw.description).to_string(),
    };

    Device {
        title,
        description,
        kind,
        volume: Volume { level: level(&raw.volume), muted: raw.mute },
        name: raw.name,
    }
}

pub fn parse(
    info: &str,
    sinks: &str,
    sources: &str,
    sink_inputs: &str,
    cards: &str,
    modules: &str,
) -> Result<Audio, serde_json::Error> {
    let info: RawInfo = serde_json::from_str(info)?;
    let sinks: Vec<RawNode> = serde_json::from_str(sinks)?;
    let sources: Vec<RawNode> = serde_json::from_str(sources)?;
    let inputs: Vec<RawStream> = serde_json::from_str(sink_inputs)?;
    let cards: Vec<RawCard> = serde_json::from_str(cards)?;
    let modules: Vec<RawModule> = serde_json::from_str(modules)?;

    let output = Endpoint {
        devices: sinks.into_iter().map(|s| device(s, Direction::Output)).collect(),
        default: info.default_sink_name,
    };
    let input = Endpoint {
        devices: sources
            .into_iter()
            // Skip "Monitor of ..." sources: they record an output
            .filter(|s| prop(&s.properties, "device.class") != Some("monitor") && !s.name.ends_with(".monitor"))
            .map(|s| device(s, Direction::Input))
            .collect(),
        default: info.default_source_name,
    };

    let streams = inputs
        .into_iter()
        .filter(|s| prop(&s.properties, "media.class").is_none_or(|c| c.starts_with("Stream/Output")))
        .map(|s| Stream {
            index: s.index,
            app: prop(&s.properties, "application.name")
                .or(prop(&s.properties, "application.process.binary"))
                .or(prop(&s.properties, "node.name"))
                .unwrap_or("Unknown app")
                .to_string(),
            media: prop(&s.properties, "media.name").unwrap_or_default().to_string(),
            volume: Volume { level: level(&s.volume), muted: s.mute },
        })
        .collect();

    let cards = cards
        .into_iter()
        .map(|c| {
            let active = c.active_profile.unwrap_or_default();
            let mut profiles: Vec<Profile> = c
                .profiles
                .into_iter()
                .filter(|(name, p)| p.available || *name == active)
                .map(|(name, p)| Profile { name, description: p.description, available: p.available, priority: p.priority })
                .collect();
            profiles.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.name.cmp(&b.name)));
            Card {
                description: prop(&c.properties, "device.description").unwrap_or(&c.name).to_string(),
                name: c.name,
                profiles,
                active,
            }
        })
        .collect();

    let voice_isolation = modules.iter().any(|m| {
        m.name == ECHO_CANCEL && m.argument.as_deref().is_some_and(|a| a.contains(VOICE_SOURCE))
    });

    Ok(Audio { output, input, streams, cards, voice_isolation })
}

// ---------------------------------------------------------------- changing

fn percent(level: f32) -> String {
    format!("{}%", (level.max(0.0) * 100.0).round() as u32)
}

fn kind(dir: Direction) -> &'static str {
    match dir {
        Direction::Output => "sink",
        Direction::Input => "source",
    }
}

pub fn set_default(dir: Direction, device: &str) -> Result<(), Error> {
    command::run("pactl", &[format!("set-default-{}", kind(dir)).as_str(), device]).map(drop)
}

pub fn set_volume(dir: Direction, device: &str, level: f32) -> Result<(), Error> {
    command::run("pactl", &[format!("set-{}-volume", kind(dir)).as_str(), device, &percent(level)]).map(drop)
}

pub fn set_mute(dir: Direction, device: &str, muted: bool) -> Result<(), Error> {
    command::run("pactl", &[format!("set-{}-mute", kind(dir)).as_str(), device, if muted { "1" } else { "0" }]).map(drop)
}

pub fn set_stream_volume(index: u32, level: f32) -> Result<(), Error> {
    command::run("pactl", &["set-sink-input-volume", index.to_string().as_str(), &percent(level)]).map(drop)
}

pub fn set_stream_mute(index: u32, muted: bool) -> Result<(), Error> {
    command::run("pactl", &["set-sink-input-mute", index.to_string().as_str(), if muted { "1" } else { "0" }]).map(drop)
}

pub fn set_card_profile(card: &str, profile: &str) -> Result<(), Error> {
    command::run("pactl", &["set-card-profile", card, profile]).map(drop)
}

// ---------------------------------------------------------------- extras

/// Hear the default input through the default output. The returned process
/// runs until killed; restart it when either default changes.
pub fn listen_to_input(source: &str, sink: &str) -> Result<std::process::Child, Error> {
    command::spawn("pw-loopback", &["-n", "noxsettings-listen-to-input", "-C", source, "-P", sink])
}

fn voice_isolation_flag() -> std::path::PathBuf {
    environment::state_dir().join("voice-isolation.enabled")
}

/// Load or unload the echo-cancel module. It adds a "Voice Isolation"
/// input (WebRTC noise suppression, gain control, echo cancellation) that
/// can then be picked like any microphone. A runtime module disappears at
/// logout, so a flag file remembers the choice for `restore()`.
pub fn set_voice_isolation(enabled: bool) -> Result<(), Error> {
    if enabled {
        load_voice_isolation()?;
        let flag = voice_isolation_flag();
        if let Some(dir) = flag.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(&flag, b"").map_err(|e| Error::new("voice isolation", e.to_string()))
    } else {
        let _ = std::fs::remove_file(voice_isolation_flag());
        command::run("pactl", &["unload-module", ECHO_CANCEL]).map(drop)
    }
}

fn load_voice_isolation() -> Result<(), Error> {
    command::run(
        "pactl",
        &[
            "load-module",
            ECHO_CANCEL,
            &format!("source_name={VOICE_SOURCE}"),
            "source_properties=node.description=Voice-Isolation",
            "sink_name=noxsettings_voice_isolation_sink",
            "sink_properties=node.description=Voice-Isolation-Sink",
            "aec_method=webrtc",
            "aec_args=\"webrtc.gain_control=1 webrtc.noise_suppression=1 webrtc.high_pass_filter=1 webrtc.voice_detection=1\"",
        ],
    )
    .map(drop)
}

/// Re-apply settings that don't survive a logout (run at login via
/// `noxsettings --restore`). Waits up to 20 s for PipeWire to come up.
pub fn restore() -> Result<(), Error> {
    if !voice_isolation_flag().exists() {
        return Ok(());
    }
    for _ in 0..20 {
        if command::run("pactl", &["info"]).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    if load()?.voice_isolation {
        return Ok(());
    }
    load_voice_isolation()
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: &str = r#"{"default_sink_name":"alsa_output.analog","default_source_name":"alsa_input.usb-mic"}"#;
    const SINKS: &str = r#"[
      {"name":"alsa_output.hdmi","description":"HDA ATI HDMI Digital Stereo (HDMI 3)","mute":false,
       "volume":{"front-left":{"value":26214},"front-right":{"value":26214}},
       "properties":{"device.api":"alsa","device.bus":"pci","node.nick":"24E3","device.description":"HDA ATI HDMI"},
       "ports":[{"name":"hdmi-output-2","description":"HDMI / DisplayPort 3","type":"HDMI"}],"active_port":"hdmi-output-2"},
      {"name":"alsa_output.analog","description":"Family 17h Analog Stereo","mute":true,
       "volume":{"front-left":{"value":65536},"front-right":{"value":32768}},
       "properties":{"device.api":"alsa","device.bus":"pci","device.description":"Family 17h/19h HD Audio Controller"},
       "ports":[{"name":"analog-output-lineout","description":"Line Out","type":"Line"},
                {"name":"analog-output-headphones","description":"Headphones","type":"Headphones"}],
       "active_port":"analog-output-lineout"}
    ]"#;
    const SOURCES: &str = r#"[
      {"name":"alsa_output.analog.monitor","description":"Monitor of Analog","mute":false,
       "volume":{"front-left":{"value":65536}},"properties":{"device.class":"monitor","device.api":"alsa"}},
      {"name":"alsa_input.usb-mic","description":"Razer Seiren V3 Mini Mono","mute":false,
       "volume":{"mono":{"value":65536}},
       "properties":{"device.api":"alsa","device.bus":"usb","device.product.name":"Razer Seiren V3 Mini"},
       "ports":[{"name":"analog-input-mic","description":"Microphone","type":"Mic"}],"active_port":"analog-input-mic"},
      {"name":"noxsettings_voice_isolation_source","description":"Voice-Isolation","mute":false,
       "volume":{"mono":{"value":65536}},"properties":{}}
    ]"#;
    const INPUTS: &str = r#"[
      {"index":2167,"mute":false,"volume":{"front-left":{"value":65536},"front-right":{"value":65536}},
       "properties":{"application.name":"Firefox","media.name":"Some video - YouTube","media.class":"Stream/Output/Audio"}},
      {"index":12,"mute":true,"volume":{"mono":{"value":0}},"properties":{"application.process.binary":"mpv"}}
    ]"#;
    const CARDS: &str = r#"[
      {"name":"alsa_card.hdmi","properties":{"device.description":"HDA ATI HDMI"},
       "profiles":{"off":{"description":"Off","priority":0,"available":true},
                   "output:hdmi-stereo":{"description":"Digital Stereo (HDMI)","priority":5900,"available":false},
                   "output:hdmi-stereo-extra2":{"description":"Digital Stereo (HDMI 3)","priority":5700,"available":true}},
       "active_profile":"output:hdmi-stereo-extra2"}
    ]"#;
    const MODULES: &str = r#"[
      {"name":"libpipewire-module-rt","argument":"{}"},
      {"name":"module-echo-cancel","argument":"source_name=noxsettings_voice_isolation_source aec_method=webrtc"}
    ]"#;

    fn audio() -> Audio {
        parse(INFO, SINKS, SOURCES, INPUTS, CARDS, MODULES).unwrap()
    }

    #[test]
    fn outputs() {
        let a = audio();
        assert_eq!(a.output.devices.len(), 2);
        let hdmi = &a.output.devices[0];
        assert_eq!(hdmi.kind, DeviceKind::Hdmi);
        assert_eq!(hdmi.title, "HDMI / DisplayPort 3 - 24E3");
        assert!((hdmi.volume.level - 0.4).abs() < 0.001);
        let analog = a.output.default_device().unwrap();
        assert_eq!(analog.title, "Line Out");
        assert_eq!(analog.kind, DeviceKind::Speakers);
        assert_eq!(analog.description, "Family 17h/19h HD Audio Controller");
        assert!(analog.volume.muted);
        assert!((analog.volume.level - 0.75).abs() < 0.001, "channels are averaged");
    }

    #[test]
    fn inputs_skip_monitors() {
        let a = audio();
        let names: Vec<_> = a.input.devices.iter().map(|d| d.title.as_str()).collect();
        assert_eq!(names, ["Razer Seiren V3 Mini", "Voice-Isolation"]);
        assert_eq!(a.input.devices[0].kind, DeviceKind::Microphone);
        assert_eq!(a.input.devices[1].kind, DeviceKind::Virtual);
    }

    #[test]
    fn streams() {
        let a = audio();
        assert_eq!(a.streams.len(), 2);
        assert_eq!(a.streams[0].app, "Firefox");
        assert_eq!(a.streams[0].index, 2167);
        assert_eq!(a.streams[1].app, "mpv", "falls back to the binary name");
        assert!(a.streams[1].volume.muted);
    }

    #[test]
    fn cards_list_available_profiles_by_priority() {
        let a = audio();
        let names: Vec<_> = a.cards[0].profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["output:hdmi-stereo-extra2", "off"]);
        assert_eq!(a.cards[0].active, "output:hdmi-stereo-extra2");
    }

    #[test]
    fn detects_voice_isolation() {
        assert!(audio().voice_isolation);
        let without = parse(INFO, SINKS, SOURCES, INPUTS, CARDS, "[]").unwrap();
        assert!(!without.voice_isolation);
    }

    #[test]
    fn percent_rounds() {
        assert_eq!(percent(0.404), "40%");
        assert_eq!(percent(-1.0), "0%");
    }
}
