//! Network page: airplane mode, Wi-Fi on/off, wired status, the current
//! Wi-Fi connection, saved networks (connect, forget), networks in range
//! (connect, with a password form) and a hidden-network form.
//!
//! Polled every 3 s while the page is shown; a scan is requested on open
//! and with the Scan button.

use std::time::{Duration, Instant};

use data::Network;
use data::network::{self, AccessPoint, Saved, Security, Wifi, Wired};
use iced::widget::{button, column, row, space, text_input};
use iced::{Length, Subscription, Task};

use crate::appearance::theme::container::Notice;
use crate::widget::{self, Element, ROW_PADDING};
use crate::{icon, task, theme};

/// How long "Forget" stays armed for the confirming second click
const FORGET_ARM: Duration = Duration::from_secs(3);
/// Scan results take a few seconds to arrive
const SCAN_WAIT: Duration = Duration::from_secs(4);

#[derive(Debug, Clone)]
pub enum Message {
    Loaded(Network),
    Poll,
    Scan,
    ScanStarted(Result<(), String>),
    ScanFinished,
    Airplane(bool),
    WifiEnabled(bool),
    Disconnect,
    ConnectSaved(u32, String),
    /// Clicked a network in range
    Choose(AccessPoint),
    JoinHidden,
    JoinSsid(String),
    JoinPassword(String),
    JoinTogglePassword,
    JoinSubmit,
    JoinCancel,
    Forget(u32),
    Done(Result<(), String>),
    DismissError,
}

/// The password / hidden-network form
#[derive(Debug, Clone, Default)]
struct Join {
    ssid: String,
    password: String,
    /// Typing the name of a network that doesn't broadcast it
    hidden: bool,
    open: bool,
    show_password: bool,
}

#[derive(Default)]
pub struct NetworkPage {
    net: Option<Network>,
    error: Option<String>,
    /// What's happening, shown under the current connection
    busy: Option<String>,
    scanning: bool,
    join: Option<Join>,
    forget_armed: Option<(u32, Instant)>,
}

impl NetworkPage {
    pub fn new() -> (Self, Task<Message>) {
        (Self::default(), Task::batch([load(), Task::done(Message::Scan)]))
    }

    pub fn subscription(&self) -> Subscription<Message> {
        iced::time::every(Duration::from_secs(3)).map(|_| Message::Poll)
    }

    fn iface(&self) -> Option<String> {
        self.net.as_ref()?.wifi.as_ref().map(|w| w.interface.clone())
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(net) => {
                // Clear "Connecting to X" once wpa_supplicant settles
                if let (Some(busy), Some(w)) = (&self.busy, &net.wifi)
                    && (w.connected() || w.state == "DISCONNECTED" || w.state == "INACTIVE")
                    && !busy.starts_with("Scanning")
                {
                    self.busy = None;
                }
                self.net = Some(net);
            }
            Message::Poll => return load(),
            Message::Scan => {
                let Some(iface) = self.iface() else { return Task::none() };
                self.scanning = true;
                return task::run(move || network::scan(&iface), Message::ScanStarted);
            }
            Message::ScanStarted(result) => {
                if let Err(e) = result {
                    // wpa_supplicant answers FAIL-BUSY while a scan is already running
                    if !e.contains("BUSY") {
                        self.error = Some(e);
                    }
                }
                return Task::perform(tokio::time::sleep(SCAN_WAIT), |_| Message::ScanFinished);
            }
            Message::ScanFinished => {
                self.scanning = false;
                return load();
            }
            Message::Airplane(on) => return self.call(move || network::set_airplane(on)),
            Message::WifiEnabled(on) => return self.call(move || network::set_wifi_enabled(on)),
            Message::Disconnect => {
                let Some(iface) = self.iface() else { return Task::none() };
                return self.call(move || network::disconnect(&iface));
            }
            Message::ConnectSaved(id, ssid) => {
                let Some(iface) = self.iface() else { return Task::none() };
                self.busy = Some(format!("Connecting to {ssid}..."));
                return self.call(move || network::connect_saved(&iface, id));
            }
            Message::Choose(ap) => {
                let saved = self.saved().into_iter().find(|s| s.ssid == ap.ssid);
                if let Some(s) = saved {
                    return self.update(Message::ConnectSaved(s.id, s.ssid));
                }
                match ap.security {
                    Security::Open => {
                        self.join = Some(Join { ssid: ap.ssid, open: true, ..Join::default() });
                        return self.update(Message::JoinSubmit);
                    }
                    Security::Wpa => self.join = Some(Join { ssid: ap.ssid, ..Join::default() }),
                    Security::Enterprise => {
                        self.error = Some(format!("{} uses WPA-Enterprise, which needs more than a password: not supported here.", ap.ssid));
                    }
                }
            }
            Message::JoinHidden => self.join = Some(Join { hidden: true, ..Join::default() }),
            Message::JoinSsid(s) => {
                if let Some(j) = &mut self.join {
                    j.ssid = s;
                }
            }
            Message::JoinPassword(p) => {
                if let Some(j) = &mut self.join {
                    j.password = p;
                }
            }
            Message::JoinTogglePassword => {
                if let Some(j) = &mut self.join {
                    j.show_password = !j.show_password;
                }
            }
            Message::JoinSubmit => {
                let (Some(iface), Some(j)) = (self.iface(), self.join.take()) else { return Task::none() };
                if j.ssid.is_empty() {
                    self.join = Some(j);
                    return Task::none();
                }
                self.busy = Some(format!("Connecting to {}...", j.ssid));
                // Hidden networks may be open: an empty password means none
                let password = (!j.open && !j.password.is_empty()).then_some(j.password);
                return self.call(move || network::connect_new(&iface, &j.ssid, password.as_deref(), j.hidden));
            }
            Message::JoinCancel => self.join = None,
            Message::Forget(id) => {
                let armed = self.forget_armed.is_some_and(|(armed, at)| armed == id && at.elapsed() < FORGET_ARM);
                if !armed {
                    self.forget_armed = Some((id, Instant::now()));
                    return Task::none();
                }
                self.forget_armed = None;
                let Some(iface) = self.iface() else { return Task::none() };
                return self.call(move || network::forget(&iface, id));
            }
            Message::Done(result) => {
                if let Err(e) = result {
                    self.error = Some(e);
                    self.busy = None;
                }
                return load();
            }
            Message::DismissError => self.error = None,
        }
        Task::none()
    }

    fn call(&mut self, f: impl FnOnce() -> Result<(), data::command::Error> + Send + 'static) -> Task<Message> {
        task::run(f, Message::Done)
    }

    fn saved(&self) -> Vec<Saved> {
        self.net.as_ref().and_then(|n| n.wifi.as_ref()).map(|w| w.saved.clone()).unwrap_or_default()
    }

    // ------------------------------------------------------------ view

    pub fn view(&self) -> Element<'_, Message> {
        let mut page = column![widget::title("Network")].spacing(14).width(Length::Fill);

        if let Some(e) = &self.error {
            page = page.push(widget::notice(
                Notice::Error,
                e.as_str(),
                widget::small_button("Dismiss", Some(Message::DismissError), theme::button::secondary),
            ));
        }

        let Some(net) = &self.net else {
            return page.push(widget::empty("Loading...")).into();
        };

        // Radios
        let wifi_desc = if net.wifi_hard_blocked {
            Some("Turned off by a hardware switch".to_string())
        } else {
            net.wifi.as_ref().map(|w| w.interface.clone())
        };
        let radios = widget::rows([
            widget::setting_row(
                icon::plane(),
                "Airplane mode",
                Some("Turns off every radio (Wi-Fi, Bluetooth)".into()),
                widget::switch(net.airplane, Some(Message::Airplane)),
            ),
            widget::setting_row(
                icon::wifi(),
                "Wi-Fi",
                wifi_desc,
                widget::switch(
                    !net.wifi_blocked && !net.wifi_hard_blocked,
                    (!net.wifi_hard_blocked).then_some(Message::WifiEnabled),
                ),
            ),
        ]);
        page = page.push(widget::section("RADIOS", radios));

        if !net.wired.is_empty() {
            page = page.push(widget::section("WIRED", widget::rows(net.wired.iter().map(wired_row))));
        }

        match (&net.wifi, &net.wifi_error) {
            (Some(w), _) if !net.wifi_blocked => page = page.push(self.wifi(w)),
            (Some(_), _) => {}
            (None, Some(e)) => page = page.push(widget::section("WI-FI", widget::empty(format!("Can't reach wpa_supplicant: {e}")))),
            (None, None) => {}
        }
        page.into()
    }

    fn wifi<'a>(&'a self, w: &'a Wifi) -> Element<'a, Message> {
        let mut col = column![].spacing(14);

        // Current connection
        let mut status = vec![];
        let current = match (&w.ssid, w.connected()) {
            (Some(ssid), true) => {
                let mut details = vec!["Connected".to_string()];
                if let Some(f) = w.frequency {
                    details.push(band(f).into());
                }
                if let Some(ip) = &w.ip {
                    details.push(ip.clone());
                }
                widget::setting_row(
                    icon::wifi(),
                    ssid.as_str(),
                    Some(details.join("  ·  ")),
                    widget::small_button("Disconnect", Some(Message::Disconnect), theme::button::secondary),
                )
            }
            _ => widget::setting_row(icon::wifi(), w.state_label(), None, space::horizontal()),
        };
        status.push(current);
        if let Some(busy) = &self.busy {
            status.push(widget::empty(busy.as_str()));
        }
        col = col.push(widget::section("WI-FI", widget::rows(status)));

        // Saved (above the networks in range)
        if !w.saved.is_empty() {
            let rows = w.saved.iter().map(|s| self.saved_row(s));
            col = col.push(widget::section("SAVED NETWORKS", widget::rows(rows)));
        }

        // Password / hidden network form
        if let Some(j) = &self.join {
            col = col.push(join_form(j));
        }

        // In range
        let saved: Vec<&str> = w.saved.iter().map(|s| s.ssid.as_str()).collect();
        let current = w.ssid.as_deref().filter(|_| w.connected());
        let in_range: Vec<Element<Message>> = w
            .access_points
            .iter()
            .filter(|ap| Some(ap.ssid.as_str()) != current)
            .map(|ap| ap_row(ap, saved.contains(&ap.ssid.as_str())))
            .collect();
        let scan = widget::small_button(
            if self.scanning { "Scanning..." } else { "Scan" },
            (!self.scanning).then_some(Message::Scan),
            theme::button::secondary,
        );
        let mut list = if in_range.is_empty() {
            vec![widget::empty(if self.scanning { "Looking for networks..." } else { "No other networks found." })]
        } else {
            in_range
        };
        list.push(
            button(row![icon::plus().size(12).style(theme::text::secondary), widget::text("Join a hidden network...")].spacing(8).align_y(iced::Center))
                .width(Length::Fill)
                .padding(ROW_PADDING)
                .on_press(Message::JoinHidden)
                .style(theme::button::flat)
                .into(),
        );
        col = col.push(widget::section_with("NETWORKS IN RANGE", scan, widget::rows(list)));
        col.into()
    }

    fn saved_row<'a>(&self, s: &'a Saved) -> Element<'a, Message> {
        let armed = self.forget_armed.is_some_and(|(id, at)| id == s.id && at.elapsed() < FORGET_ARM);
        let forget = if armed {
            widget::small_button("Click to confirm", Some(Message::Forget(s.id)), theme::button::danger)
        } else {
            widget::small_button("Forget", Some(Message::Forget(s.id)), theme::button::secondary)
        };
        let connect: Element<Message> = if s.current {
            widget::detail("Current").into()
        } else {
            widget::small_button("Connect", Some(Message::ConnectSaved(s.id, s.ssid.clone())), theme::button::secondary)
        };
        let desc = s.disabled.then(|| "Won't connect automatically".to_string());
        widget::setting_row(icon::wifi(), s.ssid.as_str(), desc, row![connect, forget].spacing(6).align_y(iced::Center))
    }
}

fn load() -> Task<Message> {
    task::blocking(network::load, Message::Loaded)
}

fn band(freq: u32) -> &'static str {
    if freq >= 5900 {
        "6 GHz"
    } else if freq >= 4900 {
        "5 GHz"
    } else {
        "2.4 GHz"
    }
}

fn wired_row(w: &Wired) -> Element<'_, Message> {
    let desc = if w.connected {
        let mut parts = vec!["Connected".to_string()];
        if let Some(s) = w.speed {
            parts.push(if s >= 1000 { format!("{} Gbit/s", s / 1000) } else { format!("{s} Mbit/s") });
        }
        if let Some(ip) = &w.ip {
            parts.push(ip.clone());
        }
        parts.join("  ·  ")
    } else {
        "Cable unplugged".to_string()
    };
    widget::setting_row(icon::ethernet(), w.interface.as_str(), Some(desc), space::horizontal())
}

fn ap_row(ap: &AccessPoint, saved: bool) -> Element<'_, Message> {
    let mut desc = vec![format!("{}%", ap.signal), band(ap.frequency).to_string()];
    match ap.security {
        Security::Open => desc.push("Open".into()),
        Security::Enterprise => desc.push("Enterprise".into()),
        Security::Wpa => {}
    }
    if saved {
        desc.push("Saved".into());
    }
    let lock: Element<Message> = match ap.security {
        Security::Open => space::horizontal().width(20).into(),
        _ => icon::lock().size(12).style(theme::text::secondary).into(),
    };
    let content = row![
        icon::wifi().style(if ap.signal >= 40 { theme::text::primary } else { theme::text::secondary }),
        widget::two_lines(ap.ssid.as_str(), desc.join("  ·  ")),
        space::horizontal(),
        lock,
    ]
    .spacing(8)
    .align_y(iced::Center);
    button(content)
        .width(Length::Fill)
        .padding(ROW_PADDING)
        .on_press(Message::Choose(ap.clone()))
        .style(theme::button::flat)
        .into()
}

fn join_form(j: &Join) -> Element<'_, Message> {
    let heading = if j.hidden { "JOIN A HIDDEN NETWORK".to_string() } else { format!("JOIN {}", j.ssid.to_uppercase()) };
    let mut col = column![].spacing(8).padding(10);

    if j.hidden {
        col = col.push(
            text_input("Network name", &j.ssid)
                .on_input(Message::JoinSsid)
                .padding([5, 8])
                .size(theme::TEXT_SIZE)
                .style(theme::text_input::default),
        );
    }
    let can_submit = !j.ssid.is_empty() && (j.hidden || j.password.len() >= 8);
    let password = text_input(if j.hidden { "Password (empty for an open network)" } else { "Password" }, &j.password)
        .on_input(Message::JoinPassword)
        .on_submit_maybe(can_submit.then_some(Message::JoinSubmit))
        .secure(!j.show_password)
        .padding([5, 8])
        .size(theme::TEXT_SIZE)
        .style(theme::text_input::default);
    let eye = button(if j.show_password { icon::eye_slash() } else { icon::eye() }.style(theme::text::secondary))
        .padding([5, 4])
        .on_press(Message::JoinTogglePassword)
        .style(theme::button::flat);
    col = col.push(row![password, eye].spacing(4).align_y(iced::Center));

    let hint = if !j.hidden && !j.password.is_empty() && j.password.len() < 8 {
        "At least 8 characters"
    } else {
        ""
    };
    col = col.push(
        row![
            widget::detail(hint),
            space::horizontal(),
            widget::small_button("Cancel", Some(Message::JoinCancel), theme::button::secondary),
            widget::small_button("Connect", can_submit.then_some(Message::JoinSubmit), theme::button::primary),
        ]
        .spacing(6)
        .align_y(iced::Center),
    );
    widget::section(heading, col)
}
