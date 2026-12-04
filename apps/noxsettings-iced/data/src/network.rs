//! Wi-Fi through wpa_supplicant (`wpa_cli`), wired status from sysfs, and
//! airplane mode through `rfkill`. Replaces the NetworkManager (nmcli)
//! backend of the Arch settings app: Void runs wpa_supplicant + dhcpcd.
//!
//! wpa_supplicant must allow the user in (`ctrl_interface_group=wheel`) and
//! save changes (`update_config=1`); both are set on this machine.

use std::fs;
use std::path::Path;

use crate::command::{self, Error};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Security {
    Open,
    Wpa,
    /// WPA-Enterprise (802.1X): needs more than a password, not supported here
    Enterprise,
}

/// A network seen in the last scan (one entry per name, strongest signal)
#[derive(Debug, Clone)]
pub struct AccessPoint {
    pub ssid: String,
    /// Signal strength, 0-100
    pub signal: u8,
    pub frequency: u32,
    pub security: Security,
}

/// A network wpa_supplicant remembers
#[derive(Debug, Clone)]
pub struct Saved {
    pub id: u32,
    pub ssid: String,
    pub current: bool,
    pub disabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Wifi {
    pub interface: String,
    /// wpa_supplicant state: COMPLETED, SCANNING, 4WAY_HANDSHAKE, ...
    pub state: String,
    pub ssid: Option<String>,
    pub ip: Option<String>,
    pub frequency: Option<u32>,
    pub saved: Vec<Saved>,
    pub access_points: Vec<AccessPoint>,
}

impl Wifi {
    pub fn connected(&self) -> bool {
        self.state == "COMPLETED"
    }

    /// Human-readable connection state
    pub fn state_label(&self) -> &'static str {
        match self.state.as_str() {
            "COMPLETED" => "Connected",
            "DISCONNECTED" | "INACTIVE" => "Not connected",
            "SCANNING" => "Searching",
            "AUTHENTICATING" | "ASSOCIATING" | "ASSOCIATED" => "Connecting",
            "4WAY_HANDSHAKE" | "GROUP_HANDSHAKE" => "Checking password",
            "INTERFACE_DISABLED" => "Wi-Fi off",
            _ => "Unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Wired {
    pub interface: String,
    pub connected: bool,
    pub ip: Option<String>,
    /// Link speed in Mbit/s
    pub speed: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct Network {
    /// None when there's no wireless interface or wpa_supplicant isn't reachable
    pub wifi: Option<Wifi>,
    /// Why `wifi` is None, if that's unexpected
    pub wifi_error: Option<String>,
    pub wired: Vec<Wired>,
    pub wifi_blocked: bool,
    pub wifi_hard_blocked: bool,
    /// Every radio (Wi-Fi, Bluetooth, ...) soft-blocked
    pub airplane: bool,
}

// ---------------------------------------------------------------- reading

fn interfaces() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir("/sys/class/net")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn is_wireless(iface: &str) -> bool {
    Path::new(&format!("/sys/class/net/{iface}/wireless")).exists()
}

/// Physical wired interface: has a device behind it and isn't wireless
fn is_wired(iface: &str) -> bool {
    iface != "lo" && !is_wireless(iface) && Path::new(&format!("/sys/class/net/{iface}/device")).exists()
}

fn read_trim(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

pub fn ipv4(iface: &str) -> Option<String> {
    let out = command::run("ip", &["-4", "-o", "addr", "show", "dev", iface]).ok()?;
    parse_ipv4(&out)
}

fn parse_ipv4(out: &str) -> Option<String> {
    // "2: eno1    inet 192.168.1.20/24 brd ... scope global eno1"
    let mut words = out.split_whitespace();
    words.find(|w| *w == "inet")?;
    words.next().map(|a| a.split('/').next().unwrap_or(a).to_string())
}

fn wired(iface: &str) -> Wired {
    let connected = read_trim(&format!("/sys/class/net/{iface}/operstate")).as_deref() == Some("up");
    let speed = read_trim(&format!("/sys/class/net/{iface}/speed"))
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|s| *s > 0)
        .map(|s| s as u32);
    Wired {
        interface: iface.to_string(),
        connected,
        ip: if connected { ipv4(iface) } else { None },
        speed: if connected { speed } else { None },
    }
}

fn wpa(iface: &str, args: &[&str]) -> Result<String, Error> {
    let mut all = vec!["-i", iface];
    all.extend_from_slice(args);
    let out = command::run("wpa_cli", &all)?;
    // wpa_cli exits 0 even when the command failed
    if out.trim() == "FAIL" || out.starts_with("Failed to connect") {
        return Err(Error::new(&format!("wpa_cli {}", args.join(" ")), out.trim()));
    }
    Ok(out)
}

pub fn load() -> Network {
    let ifaces = interfaces();
    let wired = ifaces.iter().filter(|i| is_wired(i)).map(|i| wired(i)).collect();
    let (wifi_blocked, wifi_hard_blocked, airplane) = rfkill_state();

    let mut net = Network { wired, wifi_blocked, wifi_hard_blocked, airplane, ..Network::default() };
    let Some(iface) = ifaces.iter().find(|i| is_wireless(i)) else {
        return net;
    };
    match wifi(iface) {
        Ok(w) => net.wifi = Some(w),
        Err(e) => net.wifi_error = Some(e.to_string()),
    }
    net
}

fn wifi(iface: &str) -> Result<Wifi, Error> {
    let status = wpa(iface, &["status"])?;
    let saved = parse_saved(&wpa(iface, &["list_networks"])?);
    let access_points = parse_scan(&wpa(iface, &["scan_results"])?);

    let field = |key: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(str::to_string)
    };
    Ok(Wifi {
        interface: iface.to_string(),
        state: field("wpa_state").unwrap_or_default(),
        ssid: field("ssid").map(|s| unescape(&s)),
        ip: field("ip_address").or_else(|| ipv4(iface)),
        frequency: field("freq").and_then(|f| f.parse().ok()),
        saved,
        access_points,
    })
}

/// `list_networks`: "network id / ssid / bssid / flags" then tab-separated rows
fn parse_saved(out: &str) -> Vec<Saved> {
    out.lines()
        .skip(1)
        .filter_map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            let id = cols.first()?.parse().ok()?;
            let flags = cols.get(3).copied().unwrap_or_default();
            Some(Saved {
                id,
                ssid: unescape(cols.get(1).copied().unwrap_or_default()),
                current: flags.contains("[CURRENT]"),
                disabled: flags.contains("[DISABLED]"),
            })
        })
        .collect()
}

/// `scan_results`: "bssid / frequency / signal level / flags / ssid"
fn parse_scan(out: &str) -> Vec<AccessPoint> {
    let mut aps: Vec<AccessPoint> = Vec::new();
    for line in out.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 5 {
            continue;
        }
        let ssid = unescape(cols[4]);
        if ssid.is_empty() || ssid.chars().all(|c| c == '\0') {
            continue; // hidden network: no name to show
        }
        let flags = cols[3];
        let security = if flags.contains("EAP") {
            Security::Enterprise
        } else if flags.contains("WPA") || flags.contains("RSN") || flags.contains("SAE") || flags.contains("WEP") {
            Security::Wpa
        } else {
            Security::Open
        };
        let ap = AccessPoint {
            signal: dbm_to_percent(cols[2].parse().unwrap_or(-100)),
            frequency: cols[1].parse().unwrap_or(0),
            security,
            ssid,
        };
        match aps.iter_mut().find(|a| a.ssid == ap.ssid) {
            Some(existing) if existing.signal < ap.signal => *existing = ap,
            Some(_) => {}
            None => aps.push(ap),
        }
    }
    aps.sort_by(|a, b| b.signal.cmp(&a.signal));
    aps
}

/// -90 dBm or worse = 0 %, -30 dBm or better = 100 %
fn dbm_to_percent(dbm: i32) -> u8 {
    (((dbm.clamp(-90, -30) + 90) * 100) / 60) as u8
}

/// wpa_cli prints non-printable/non-ASCII SSID bytes as \xNN (and \\, \")
fn unescape(s: &str) -> String {
    let mut bytes = Vec::with_capacity(s.len());
    let mut it = s.bytes().peekable();
    while let Some(b) = it.next() {
        if b != b'\\' {
            bytes.push(b);
            continue;
        }
        match it.next() {
            Some(b'x') => {
                let hex: Vec<u8> = it.by_ref().take(2).collect();
                match std::str::from_utf8(&hex).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(v) => bytes.push(v),
                    None => bytes.extend_from_slice(b"\\x"),
                }
            }
            Some(other) => bytes.push(other),
            None => bytes.push(b'\\'),
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

/// (Wi-Fi soft-blocked, Wi-Fi hard-blocked, every radio soft-blocked)
fn rfkill_state() -> (bool, bool, bool) {
    let Ok(out) = command::run("rfkill", &["-n", "-r", "-o", "TYPE,SOFT,HARD"]) else {
        return (false, false, false);
    };
    parse_rfkill(&out)
}

fn parse_rfkill(out: &str) -> (bool, bool, bool) {
    let rows: Vec<Vec<&str>> = out.lines().map(|l| l.split_whitespace().collect()).filter(|c: &Vec<&str>| c.len() == 3).collect();
    let wlan = |col: usize| rows.iter().any(|r| r[0] == "wlan" && r[col] == "blocked");
    let all_soft = !rows.is_empty() && rows.iter().all(|r| r[1] == "blocked");
    (wlan(1), wlan(2), all_soft)
}

// ---------------------------------------------------------------- changing

/// Ask wpa_supplicant for a fresh scan; results arrive a few seconds later
pub fn scan(iface: &str) -> Result<(), Error> {
    wpa(iface, &["scan"]).map(drop)
}

/// Switch to a saved network
pub fn connect_saved(iface: &str, id: u32) -> Result<(), Error> {
    let id = id.to_string();
    // select_network disables every other network; enable them again so
    // they still auto-connect later, without leaving the chosen one
    wpa(iface, &["select_network", &id])?;
    wpa(iface, &["enable_network", "all"])?;
    wpa(iface, &["save_config"]).map(drop)
}

/// Save a new network and connect to it. `password` None = open network.
pub fn connect_new(iface: &str, ssid: &str, password: Option<&str>, hidden: bool) -> Result<(), Error> {
    if let Some(p) = password
        && !(8..=63).contains(&p.len())
    {
        return Err(Error::new("Wi-Fi", "the password must be 8 to 63 characters"));
    }
    let id = wpa(iface, &["add_network"])?.trim().to_string();
    let setup = || -> Result<(), Error> {
        // SSID as hex: no quoting or escaping problems with any name
        wpa(iface, &["set_network", &id, "ssid", &hex(ssid)])?;
        match password {
            Some(p) => wpa(iface, &["set_network", &id, "psk", &format!("\"{p}\"")])?,
            None => wpa(iface, &["set_network", &id, "key_mgmt", "NONE"])?,
        };
        if hidden {
            wpa(iface, &["set_network", &id, "scan_ssid", "1"])?;
        }
        Ok(())
    };
    if let Err(e) = setup() {
        let _ = wpa(iface, &["remove_network", &id]);
        return Err(e);
    }
    connect_saved(iface, id.parse().unwrap_or_default())
}

pub fn forget(iface: &str, id: u32) -> Result<(), Error> {
    wpa(iface, &["remove_network", &id.to_string()])?;
    wpa(iface, &["save_config"]).map(drop)
}

pub fn disconnect(iface: &str) -> Result<(), Error> {
    wpa(iface, &["disconnect"]).map(drop)
}

pub fn reconnect(iface: &str) -> Result<(), Error> {
    wpa(iface, &["reconnect"]).map(drop)
}

pub fn set_wifi_enabled(enabled: bool) -> Result<(), Error> {
    command::run("rfkill", &[if enabled { "unblock" } else { "block" }, "wlan"]).map(drop)
}

/// Airplane mode: block every radio (Wi-Fi, Bluetooth, ...), or unblock them
pub fn set_airplane(enabled: bool) -> Result<(), Error> {
    command::run("rfkill", &[if enabled { "block" } else { "unblock" }, "all"]).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_networks() {
        let out = "network id / ssid / bssid / flags\n9\t5coda\tany\t[CURRENT]\n3\tCaf\\xc3\\xa9\tany\t[DISABLED]\n";
        let s = parse_saved(out);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].id, s[0].ssid.as_str(), s[0].current), (9, "5coda", true));
        assert_eq!(s[1].ssid, "Café");
        assert!(s[1].disabled);
    }

    #[test]
    fn scan_dedupes_and_sorts() {
        let out = "bssid / frequency / signal level / flags / ssid\n\
            aa\t2412\t-80\t[WPA2-PSK-CCMP][ESS]\thome\n\
            bb\t5500\t-40\t[WPA2-PSK-CCMP][ESS]\thome\n\
            cc\t2437\t-60\t[ESS]\tcafe\n\
            dd\t2462\t-50\t[WPA2-EAP-CCMP][ESS]\twork\n\
            ee\t2462\t-50\t[WPA2-PSK-CCMP][ESS]\t\n";
        let aps = parse_scan(out);
        let names: Vec<_> = aps.iter().map(|a| a.ssid.as_str()).collect();
        assert_eq!(names, ["home", "work", "cafe"]);
        assert_eq!(aps[0].frequency, 5500, "keeps the strongest entry");
        assert_eq!(aps[0].security, Security::Wpa);
        assert_eq!(aps[1].security, Security::Enterprise);
        assert_eq!(aps[2].security, Security::Open);
    }

    #[test]
    fn signal_percent() {
        assert_eq!(dbm_to_percent(-26), 100);
        assert_eq!(dbm_to_percent(-60), 50);
        assert_eq!(dbm_to_percent(-95), 0);
    }

    #[test]
    fn unescapes_ssids() {
        assert_eq!(unescape("plain"), "plain");
        assert_eq!(unescape("a\\\\b\\\"c"), "a\\b\"c");
        assert_eq!(unescape("\\xe2\\x98\\x95 coffee"), "☕ coffee");
    }

    #[test]
    fn hex_ssid() {
        assert_eq!(hex("Ab"), "4162");
    }

    #[test]
    fn ipv4_parsing() {
        let out = "2: eno1    inet 192.168.1.20/24 brd 192.168.1.255 scope global eno1\\       valid_lft forever";
        assert_eq!(parse_ipv4(out).as_deref(), Some("192.168.1.20"));
        assert_eq!(parse_ipv4(""), None);
    }

    #[test]
    fn rfkill_parsing() {
        assert_eq!(parse_rfkill("bluetooth unblocked unblocked\nwlan unblocked unblocked\n"), (false, false, false));
        assert_eq!(parse_rfkill("bluetooth blocked unblocked\nwlan blocked blocked\n"), (true, true, true));
        assert_eq!(parse_rfkill("bluetooth blocked unblocked\nwlan unblocked unblocked\n"), (false, false, false));
    }
}
