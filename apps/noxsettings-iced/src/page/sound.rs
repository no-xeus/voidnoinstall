//! Sound page: output and input devices with their volume, a volume per
//! application, sound card profiles, and the two extras from the Arch
//! settings app (listen to input, voice isolation).
//!
//! Stays in sync with PipeWire through `pactl subscribe`: any change (from
//! here, the keyboard volume keys, pavucontrol, ...) triggers a reload.

use std::fmt;
use std::process::Child;

use data::Audio;
use data::audio::{self, Card, Device, Direction, Endpoint, Stream};
use iced::widget::{button, column, container, pick_list, responsive, row, slider, space};
use iced::{Length, Subscription, Task};

use crate::appearance::theme::container::Notice;
use crate::widget::{self, Element, ROW_PADDING, Text};
use crate::{icon, task, theme};

/// Below this width, Output and Input stack instead of sitting side by side
const TWO_COLUMN_MIN: f32 = 560.0;

#[derive(Debug, Clone)]
pub enum Message {
    Loaded(Result<Audio, String>),
    /// pactl reported a change
    Changed,
    Volume(Direction, String, f32),
    VolumeReleased(Direction),
    ToggleMute(Direction, String),
    Select(Direction, String),
    StreamVolume(u32, f32),
    StreamVolumeReleased(u32),
    StreamMute(u32),
    CardProfile(String, ProfileChoice),
    ListenToInput(bool),
    VoiceIsolation(bool),
    Done(Result<(), String>),
    DismissError,
}

/// A profile as shown in the dropdown
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileChoice {
    name: String,
    description: String,
}

impl fmt::Display for ProfileChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.description)
    }
}

pub struct Sound {
    audio: Option<Audio>,
    error: Option<String>,
    loading: bool,
    /// A change arrived while loading: load again afterwards
    dirty: bool,
    /// pactl calls still running; reloads are held back until they finish
    /// so a slider being dragged doesn't jump back to an older value
    in_flight: usize,
    /// pw-loopback process while "Listen to input" is on, with the
    /// source/sink it was started for
    listen: Option<(Child, String, String)>,
    listen_wanted: bool,
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.stop_listening();
    }
}

impl Sound {
    pub fn new() -> (Self, Task<Message>) {
        let sound = Sound {
            audio: None,
            error: None,
            loading: true,
            dirty: false,
            in_flight: 0,
            listen: None,
            listen_wanted: false,
        };
        (sound, load())
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::run(pactl_events)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(result) => {
                self.loading = false;
                match result {
                    Ok(audio) if self.in_flight == 0 => {
                        self.audio = Some(audio);
                        self.error = None;
                        self.sync_listening();
                    }
                    Ok(_) => self.dirty = true, // a newer value is on its way
                    Err(e) => self.error = Some(e),
                }
                if self.dirty && self.in_flight == 0 {
                    return self.reload();
                }
            }
            Message::Changed => return self.reload(),
            Message::Volume(dir, name, level) => {
                if let Some(d) = self.device_mut(dir, &name) {
                    d.volume.level = level;
                }
                return self.call(move || audio::set_volume(dir, &name, level));
            }
            Message::VolumeReleased(dir) => {
                // Send the final value once more, in case calls finished out of order
                if let Some(d) = self.audio.as_ref().and_then(|a| a.endpoint(dir).default_device()) {
                    let (name, level) = (d.name.clone(), d.volume.level);
                    return self.call(move || audio::set_volume(dir, &name, level));
                }
            }
            Message::ToggleMute(dir, name) => {
                if let Some(d) = self.device_mut(dir, &name) {
                    d.volume.muted = !d.volume.muted;
                    let muted = d.volume.muted;
                    return self.call(move || audio::set_mute(dir, &name, muted));
                }
            }
            Message::Select(dir, name) => {
                if let Some(a) = &mut self.audio {
                    a.endpoint_mut(dir).default = Some(name.clone());
                }
                return self.call(move || audio::set_default(dir, &name));
            }
            Message::StreamVolume(index, level) => {
                if let Some(s) = self.stream_mut(index) {
                    s.volume.level = level;
                }
                return self.call(move || audio::set_stream_volume(index, level));
            }
            Message::StreamVolumeReleased(index) => {
                if let Some(level) = self.stream_mut(index).map(|s| s.volume.level) {
                    return self.call(move || audio::set_stream_volume(index, level));
                }
            }
            Message::StreamMute(index) => {
                if let Some(s) = self.stream_mut(index) {
                    s.volume.muted = !s.volume.muted;
                    let muted = s.volume.muted;
                    return self.call(move || audio::set_stream_mute(index, muted));
                }
            }
            Message::CardProfile(card, profile) => {
                if let Some(c) = self.audio.as_mut().and_then(|a| a.cards.iter_mut().find(|c| c.name == card)) {
                    c.active = profile.name.clone();
                }
                return self.call(move || audio::set_card_profile(&card, &profile.name));
            }
            Message::ListenToInput(on) => {
                self.listen_wanted = on;
                self.sync_listening();
            }
            Message::VoiceIsolation(on) => {
                if let Some(a) = &mut self.audio {
                    a.voice_isolation = on;
                }
                return self.call(move || audio::set_voice_isolation(on));
            }
            Message::Done(result) => {
                self.in_flight = self.in_flight.saturating_sub(1);
                if let Err(e) = result {
                    self.error = Some(e);
                    self.dirty = true;
                }
                if self.dirty && self.in_flight == 0 {
                    return self.reload();
                }
            }
            Message::DismissError => self.error = None,
        }
        Task::none()
    }

    fn reload(&mut self) -> Task<Message> {
        if self.loading || self.in_flight > 0 {
            self.dirty = true;
            return Task::none();
        }
        self.loading = true;
        self.dirty = false;
        load()
    }

    fn call(&mut self, f: impl FnOnce() -> Result<(), data::command::Error> + Send + 'static) -> Task<Message> {
        self.in_flight += 1;
        task::run(f, Message::Done)
    }

    fn device_mut(&mut self, dir: Direction, name: &str) -> Option<&mut Device> {
        self.audio.as_mut()?.endpoint_mut(dir).devices.iter_mut().find(|d| d.name == name)
    }

    fn stream_mut(&mut self, index: u32) -> Option<&mut Stream> {
        self.audio.as_mut()?.streams.iter_mut().find(|s| s.index == index)
    }

    /// Start, stop or restart pw-loopback to match the toggle and the
    /// current default devices
    fn sync_listening(&mut self) {
        let wanted = self.audio.as_ref().filter(|_| self.listen_wanted).and_then(|a| {
            Some((a.input.default.clone()?, a.output.default.clone()?))
        });
        let current = self.listen.as_ref().map(|(_, src, sink)| (src.clone(), sink.clone()));
        if wanted == current {
            return;
        }
        self.stop_listening();
        if let Some((src, sink)) = wanted {
            match audio::listen_to_input(&src, &sink) {
                Ok(child) => self.listen = Some((child, src, sink)),
                Err(e) => {
                    self.error = Some(e.to_string());
                    self.listen_wanted = false;
                }
            }
        }
    }

    fn stop_listening(&mut self) {
        if let Some((mut child, ..)) = self.listen.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    // ------------------------------------------------------------ view

    pub fn view(&self) -> Element<'_, Message> {
        let mut page = column![widget::title("Sound")].spacing(14).width(Length::Fill);

        if let Some(e) = &self.error {
            page = page.push(widget::notice(
                Notice::Error,
                e.as_str(),
                widget::small_button("Dismiss", Some(Message::DismissError), theme::button::secondary),
            ));
        }

        let Some(audio) = &self.audio else {
            let msg = if self.loading { "Loading..." } else { "Can't reach PipeWire." };
            return page.push(widget::empty(msg)).into();
        };

        // Output | Input side by side when there's room, stacked otherwise
        let devices = responsive(move |size| {
            let output = widget::section("OUTPUT", endpoint(&audio.output, Direction::Output));
            let input = widget::section("INPUT", endpoint(&audio.input, Direction::Input));
            if size.width >= TWO_COLUMN_MIN {
                row![output, input].spacing(12).into()
            } else {
                column![output, input].spacing(14).into()
            }
        })
        .height(Length::Shrink);

        let streams: Element<Message> = if audio.streams.is_empty() {
            widget::empty("No apps are playing sound.")
        } else {
            widget::rows(audio.streams.iter().map(stream_row))
        };

        page.push(devices)
            .push(widget::section("APPLICATIONS", streams))
            .push(widget::section("SOUND CARDS", widget::rows(audio.cards.iter().map(card_row))))
            .push(widget::section("EXTRAS", self.extras(audio)))
            .into()
    }

    fn extras(&self, audio: &Audio) -> Element<'_, Message> {
        let listen = widget::setting_row(
            icon::headphones(),
            "Listen to input",
            Some("Hear the microphone through the current output".into()),
            widget::switch(self.listen.is_some(), Some(Message::ListenToInput)),
        );
        let isolation = widget::setting_row(
            icon::wave(),
            "Voice isolation",
            Some("Adds a \"Voice-Isolation\" input with noise suppression and echo cancelling; pick it under Input".into()),
            widget::switch(audio.voice_isolation, Some(Message::VoiceIsolation)),
        );
        widget::rows([listen, isolation])
    }
}

fn load() -> Task<Message> {
    task::blocking(|| audio::load().map_err(|e| e.to_string()), Message::Loaded)
}

/// `pactl subscribe` as a stream of `Changed` messages. Restarts if pactl
/// exits (e.g. PipeWire restarted).
fn pactl_events() -> impl iced::futures::Stream<Item = Message> {
    use iced::futures::SinkExt;
    use tokio::io::{AsyncBufReadExt, BufReader};

    iced::stream::channel(16, async |mut output| {
        loop {
            let child = tokio::process::Command::new("pactl")
                .arg("subscribe")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .kill_on_drop(true)
                .spawn();
            if let Ok(mut child) = child
                && let Some(stdout) = child.stdout.take()
            {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    // Every pactl call (ours included) adds and removes a client:
                    // only device/stream/card/server changes matter
                    if line.contains(" client ") || line.contains(" sample-cache ") {
                        continue;
                    }
                    let _ = output.send(Message::Changed).await;
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    })
}

/// Volume row of the default device, then one selectable row per device
fn endpoint(ep: &Endpoint, dir: Direction) -> Element<'_, Message> {
    let mut col = column![];
    match ep.default_device() {
        Some(d) => {
            let v = d.volume;
            let vol_icon = match (dir, v.muted) {
                (Direction::Input, true) => icon::microphone_mute(),
                (Direction::Input, false) => icon::microphone(),
                (Direction::Output, true) => icon::volume_mute(),
                _ if v.level <= 0.0 => icon::volume_off(),
                _ if v.level < 0.5 => icon::volume_low(),
                _ => icon::volume_high(),
            };
            let label = if v.muted { "Muted".to_string() } else { percent(v.level) };
            let name = d.name.clone();
            col = col.push(
                row![
                    icon_button(vol_icon, v.muted, Message::ToggleMute(dir, d.name.clone())),
                    volume_slider(
                        v.level,
                        v.muted,
                        move |l| Message::Volume(dir, name.clone(), l),
                        Message::VolumeReleased(dir)
                    ),
                    widget::text(label)
                        .width(44)
                        .align_x(iced::Right)
                        .style(if v.muted { theme::text::secondary } else { theme::text::primary }),
                ]
                .spacing(8)
                .padding(ROW_PADDING)
                .align_y(iced::Center),
            );
        }
        None => col = col.push(widget::empty("No default device")),
    }
    for d in &ep.devices {
        col = col.push(widget::divider());
        let selected = ep.default.as_deref() == Some(d.name.as_str());
        col = col.push(device_row(d, selected, Message::Select(dir, d.name.clone())));
    }
    col.into()
}

fn device_row(d: &Device, selected: bool, on_press: Message) -> Element<'_, Message> {
    let content = row![
        icon::device(d.kind)
            .size(15)
            .style(if selected { theme::text::accent } else { theme::text::secondary }),
        widget::two_lines(&d.title, &d.description),
        space::horizontal(),
        selection_mark(selected),
    ]
    .spacing(8)
    .align_y(iced::Center);

    button(content)
        .width(Length::Fill)
        .padding(ROW_PADDING)
        .on_press(on_press)
        .style(theme::button::flat)
        .into()
}

fn stream_row(s: &Stream) -> Element<'_, Message> {
    let v = s.volume;
    let index = s.index;
    let style = if v.muted { theme::text::disabled } else { theme::text::primary };
    row![
        icon::app(&s.app).size(16).style(style),
        // Name and slider share the width 1:2, so the row fills any size
        container(widget::two_lines(&s.app, &s.media)).width(Length::FillPortion(1)),
        container(volume_slider(
            v.level,
            v.muted,
            move |l| Message::StreamVolume(index, l),
            Message::StreamVolumeReleased(index)
        ))
        .width(Length::FillPortion(2)),
        widget::text(percent(v.level)).width(40).align_x(iced::Right).style(style),
        icon_button(if v.muted { icon::volume_mute() } else { icon::volume_high() }, v.muted, Message::StreamMute(index)),
    ]
    .spacing(8)
    .padding(ROW_PADDING)
    .align_y(iced::Center)
    .into()
}

fn card_row(c: &Card) -> Element<'_, Message> {
    let choices: Vec<ProfileChoice> = c
        .profiles
        .iter()
        .map(|p| ProfileChoice { name: p.name.clone(), description: p.description.clone() })
        .collect();
    let selected = choices.iter().find(|p| p.name == c.active).cloned();
    let card = c.name.clone();
    let picker = pick_list(choices, selected, move |p| Message::CardProfile(card.clone(), p))
        .text_size(theme::SMALL_TEXT_SIZE + 1.0)
        .padding([3, 8])
        .width(Length::FillPortion(1))
        .style(theme::pick_list::default);
    row![
        icon::sliders().style(theme::text::secondary),
        widget::text(c.description.as_str()).width(Length::FillPortion(1)),
        picker,
    ]
    .spacing(8)
    .padding(ROW_PADDING)
    .align_y(iced::Center)
    .into()
}

fn percent(level: f32) -> String {
    format!("{}%", (level * 100.0).round() as i32)
}

fn icon_button<'a>(icon: Text<'a>, muted: bool, on_press: Message) -> Element<'a, Message> {
    let icon = icon.style(if muted { theme::text::disabled } else { theme::text::primary });
    button(container(icon).center(28))
        .padding(0)
        .on_press(on_press)
        .style(theme::button::flat)
        .into()
}

fn volume_slider<'a>(
    level: f32,
    muted: bool,
    on_change: impl Fn(f32) -> Message + 'a,
    on_release: Message,
) -> Element<'a, Message> {
    slider(0.0..=1.0, level.min(1.0), on_change)
        .on_release(on_release)
        .step(0.01_f32)
        .width(Length::Fill)
        .height(16)
        .style(move |theme, status| theme::slider::volume(theme, status, muted))
        .into()
}

/// Square stand-in for a radio button
fn selection_mark<'a>(on: bool) -> Element<'a, Message> {
    let dot = container(space::horizontal())
        .width(4)
        .height(4)
        .style(move |theme| theme::container::selection_mark_dot(theme, on));
    container(dot)
        .center(14)
        .style(move |theme| theme::container::selection_mark(theme, on))
        .into()
}
