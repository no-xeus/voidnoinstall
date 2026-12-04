//! Displays page: per-monitor resolution, refresh rate, scale, rotation,
//! position, adaptive sync, on/off, and wallpaper.
//!
//! Display changes are edited as a draft and applied together. After
//! applying, a 15 s countdown asks to keep them and reverts otherwise, so a
//! mode the monitor can't show undoes itself. Kept settings and wallpapers
//! are saved to ~/.config/sway/noxsettings.conf (see data::display).

use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use data::display::{self, Mode, Output, Transform};
use iced::widget::{button, column, container, image, pick_list, row, space, text_input};
use iced::{ContentFit, Length, Subscription, Task};

use crate::appearance::theme::container::Notice;
use crate::widget::{self, Element, ROW_PADDING};
use crate::{icon, task, theme};

const REVERT_AFTER: Duration = Duration::from_secs(15);
const SCALES: [f32; 7] = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0];
const THUMB_W: f32 = 128.0;
const THUMB_H: f32 = 72.0;

#[derive(Debug, Clone)]
pub enum Message {
    Loaded(Result<display::Displays, String>),
    Select(usize),
    Enabled(bool),
    Resolution(Resolution),
    Refresh(Refresh),
    Scale(Scale),
    Rotation(Rotation),
    X(String),
    Y(String),
    AdaptiveSync(bool),
    Reset,
    Apply,
    Applied(Result<(), String>),
    Tick,
    Keep,
    Revert,
    Saved(Result<(), String>),
    Wallpaper(PathBuf),
    Browse,
    Picked(Result<Option<PathBuf>, String>),
    DismissError,
}

/// Dropdown items: thin wrappers so each shows a readable label
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolution(u32, u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refresh(Mode);
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale(f32);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rotation(Transform);

impl fmt::Display for Resolution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} × {}", self.0, self.1)
    }
}
impl fmt::Display for Refresh {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:03} Hz", self.0.refresh / 1000, self.0.refresh % 1000)
    }
}
impl fmt::Display for Scale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}%", (self.0 * 100.0).round() as u32)
    }
}
impl fmt::Display for Rotation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.label())
    }
}

struct Pending {
    previous: Vec<Output>,
    deadline: Instant,
}

#[derive(Default)]
pub struct Displays {
    live: Option<display::Displays>,
    /// Edited copy of live.outputs
    draft: Vec<Output>,
    /// Position fields as typed (parsed on Apply)
    positions: Vec<(String, String)>,
    selected: usize,
    pending: Option<Pending>,
    library: Vec<PathBuf>,
    error: Option<String>,
    busy: bool,
}

impl Displays {
    pub fn new() -> (Self, Task<Message>) {
        (Self::default(), load())
    }

    pub fn subscription(&self) -> Subscription<Message> {
        if self.pending.is_some() {
            iced::time::every(Duration::from_millis(250)).map(|_| Message::Tick)
        } else {
            Subscription::none()
        }
    }

    fn output(&mut self) -> Option<&mut Output> {
        self.draft.get_mut(self.selected)
    }

    fn reset_draft(&mut self) {
        if let Some(live) = &self.live {
            self.draft = live.outputs.clone();
            self.positions = live.outputs.iter().map(|o| (o.x.to_string(), o.y.to_string())).collect();
        }
    }

    fn changed(&self) -> bool {
        let Some(live) = &self.live else { return false };
        self.draft != live.outputs
            || self.positions.iter().zip(&live.outputs).any(|((x, y), o)| *x != o.x.to_string() || *y != o.y.to_string())
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(result) => {
                self.busy = false;
                match result {
                    Ok(d) => {
                        self.live = Some(d);
                        if self.pending.is_none() {
                            self.reset_draft();
                        }
                        self.selected = self.selected.min(self.draft.len().saturating_sub(1));
                        self.library = display::wallpaper_library();
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Message::Select(i) => self.selected = i,
            Message::Enabled(on) => {
                let others_on = self.draft.iter().enumerate().any(|(i, o)| i != self.selected && o.enabled);
                if !on && !others_on {
                    self.error = Some("At least one display has to stay on.".into());
                } else if let Some(o) = self.output() {
                    o.enabled = on;
                }
            }
            Message::Resolution(Resolution(w, h)) => {
                if let Some(o) = self.output() {
                    // Keep the refresh rate if this resolution has it, else take the highest
                    let rates = o.refresh_rates(w, h);
                    let keep = rates.iter().find(|m| m.refresh == o.mode.refresh);
                    if let Some(m) = keep.or(rates.first()) {
                        o.mode = *m;
                    }
                }
            }
            Message::Refresh(Refresh(m)) => {
                if let Some(o) = self.output() {
                    o.mode = m;
                }
            }
            Message::Scale(Scale(s)) => {
                if let Some(o) = self.output() {
                    o.scale = s;
                }
            }
            Message::Rotation(Rotation(t)) => {
                if let Some(o) = self.output() {
                    o.transform = t;
                }
            }
            Message::X(s) => {
                if let Some(p) = self.positions.get_mut(self.selected) {
                    p.0 = s;
                }
            }
            Message::Y(s) => {
                if let Some(p) = self.positions.get_mut(self.selected) {
                    p.1 = s;
                }
            }
            Message::AdaptiveSync(on) => {
                if let Some(o) = self.output() {
                    o.adaptive_sync = on;
                }
            }
            Message::Reset => self.reset_draft(),
            Message::Apply => {
                for (o, (x, y)) in self.draft.iter_mut().zip(&self.positions) {
                    match (x.trim().parse(), y.trim().parse()) {
                        (Ok(x), Ok(y)) => (o.x, o.y) = (x, y),
                        _ => {
                            self.error = Some(format!("{}: the position must be two whole numbers.", o.name));
                            return Task::none();
                        }
                    }
                }
                let Some(live) = &self.live else { return Task::none() };
                self.pending = Some(Pending { previous: live.outputs.clone(), deadline: Instant::now() + REVERT_AFTER });
                self.busy = true;
                let outputs = self.draft.clone();
                return task::run(move || display::apply(&outputs), Message::Applied);
            }
            Message::Applied(result) => {
                self.busy = false;
                if let Err(e) = result {
                    self.error = Some(e);
                    return self.update(Message::Revert);
                }
                return load();
            }
            Message::Tick => {
                if self.pending.as_ref().is_some_and(|p| Instant::now() >= p.deadline) {
                    return self.update(Message::Revert);
                }
            }
            Message::Keep => {
                self.pending = None;
                return self.save();
            }
            Message::Revert => {
                let Some(p) = self.pending.take() else { return Task::none() };
                self.busy = true;
                return task::run(move || display::apply(&p.previous), |r| match r {
                    Ok(()) => Message::Saved(Ok(())),
                    Err(e) => Message::Saved(Err(format!("Couldn't revert: {e}"))),
                });
            }
            Message::Saved(result) => {
                self.busy = false;
                if let Err(e) = result {
                    self.error = Some(e);
                }
                self.reset_on_load();
                return load();
            }
            Message::Wallpaper(path) => {
                let Some(id) = self.draft.get(self.selected).map(|o| o.id.clone()) else { return Task::none() };
                if let Some(live) = &mut self.live {
                    live.wallpapers.insert(id.clone(), path.clone());
                }
                let set = task::run(move || display::set_wallpaper(&id, &path), Message::Saved);
                return Task::batch([set, self.save()]);
            }
            Message::Browse => {
                return task::blocking(
                    || {
                        let picked = display::pick_image().map_err(|e| e.to_string())?;
                        picked.map(|p| display::import_wallpaper(&p).map_err(|e| e.to_string())).transpose()
                    },
                    Message::Picked,
                );
            }
            Message::Picked(Ok(Some(path))) => return self.update(Message::Wallpaper(path)),
            Message::Picked(Ok(None)) => {}
            Message::Picked(Err(e)) => self.error = Some(e),
            Message::DismissError => self.error = None,
        }
        Task::none()
    }

    /// The next Loaded replaces the draft with whatever sway reports
    fn reset_on_load(&mut self) {
        if let Some(live) = &mut self.live {
            live.outputs.clear();
        }
    }

    /// Save the live outputs (+ wallpapers) to noxsettings.conf
    fn save(&mut self) -> Task<Message> {
        let Some(live) = &self.live else { return Task::none() };
        let mut snapshot = live.clone();
        // What's on screen now is the draft that was just applied and kept
        if snapshot.outputs.len() == self.draft.len() {
            snapshot.outputs = self.draft.clone();
        }
        task::run(move || display::save(&snapshot), Message::Saved)
    }

    // ------------------------------------------------------------ view

    pub fn view(&self) -> Element<'_, Message> {
        let mut page = column![widget::title("Displays")].spacing(14).width(Length::Fill);

        if let Some(p) = &self.pending {
            let left = p.deadline.saturating_duration_since(Instant::now()).as_secs() + 1;
            page = page.push(widget::notice(
                Notice::Warning,
                format!("Keep these display settings? Reverting in {left} s."),
                row![
                    widget::small_button("Revert", Some(Message::Revert), theme::button::secondary),
                    widget::small_button("Keep", Some(Message::Keep), theme::button::primary),
                ]
                .spacing(6),
            ));
        }
        if let Some(e) = &self.error {
            page = page.push(widget::notice(
                Notice::Error,
                e.as_str(),
                widget::small_button("Dismiss", Some(Message::DismissError), theme::button::secondary),
            ));
        }

        let (Some(live), Some(o)) = (&self.live, self.draft.get(self.selected)) else {
            return page.push(widget::empty(if self.busy { "Applying..." } else { "Loading..." })).into();
        };

        page.push(self.tabs())
            .push(widget::section(format!("{} - {} {}", o.name, o.make, o.model).to_uppercase(), self.settings(o)))
            .push(widget::section_with(
                "WALLPAPER",
                widget::small_button("Browse...", Some(Message::Browse), theme::button::secondary),
                self.wallpapers(live, o),
            ))
            .into()
    }

    /// One button per monitor, in left-to-right order
    fn tabs(&self) -> Element<'_, Message> {
        let mut order: Vec<usize> = (0..self.draft.len()).collect();
        order.sort_by_key(|&i| (self.draft[i].x, self.draft[i].y));
        let mut tabs = row![].spacing(6);
        for (n, i) in order.into_iter().enumerate() {
            let o = &self.draft[i];
            let active = i == self.selected;
            let label = column![
                widget::text(format!("{}  {}", n + 1, o.model)).style(if active { theme::text::accent } else { theme::text::primary }),
                widget::detail(if o.enabled { format!("{}  ·  {}", o.name, o.mode.resolution_label()) } else { format!("{}  ·  off", o.name) }),
            ];
            tabs = tabs.push(
                button(label)
                    .padding([5, 10])
                    .width(Length::Fill)
                    .on_press(Message::Select(i))
                    .style(move |t, s| theme::button::sidebar(t, s, active)),
            );
        }
        container(tabs).style(theme::container::card).into()
    }

    fn settings<'a>(&'a self, o: &'a Output) -> Element<'a, Message> {
        let small = theme::SMALL_TEXT_SIZE + 1.0;

        let resolutions: Vec<Resolution> = o.resolutions().into_iter().map(|(w, h)| Resolution(w, h)).collect();
        let rates: Vec<Refresh> = o.refresh_rates(o.mode.width, o.mode.height).into_iter().map(Refresh).collect();
        let scales: Vec<Scale> = SCALES.into_iter().map(Scale).collect();
        let rotations: Vec<Rotation> = Transform::ALL.into_iter().map(Rotation).collect();

        let (x, y) = self.positions.get(self.selected).cloned().unwrap_or_default();
        let field = |value: String, on: fn(String) -> Message| {
            text_input("0", &value)
                .on_input(on)
                .size(small)
                .padding([3, 8])
                .width(80)
                .style(theme::text_input::default)
        };

        let enabled = o.enabled;
        let mut rows = vec![widget::setting_row(
            icon::desktop(),
            "Use this display",
            None,
            widget::switch(o.enabled, Some(Message::Enabled)),
        )];
        if enabled {
            rows.extend([
                widget::setting_row(icon::desktop(), "Resolution", None, picker(resolutions, Resolution(o.mode.width, o.mode.height), Message::Resolution)),
                widget::setting_row(icon::gauge(), "Refresh rate", None, picker(rates, Refresh(o.mode), Message::Refresh)),
                widget::setting_row(icon::expand(), "Scale", None, picker(scales, Scale(o.scale), Message::Scale)),
                widget::setting_row(icon::rotate(), "Rotation", None, picker(rotations, Rotation(o.transform), Message::Rotation)),
                widget::setting_row(
                    icon::arrows(),
                    "Position",
                    Some("Top-left corner in the desktop layout".into()),
                    row![widget::detail("X"), field(x, Message::X), widget::detail("Y"), field(y, Message::Y)]
                        .spacing(6)
                        .align_y(iced::Center),
                ),
                widget::setting_row(
                    icon::wave(),
                    "Adaptive sync",
                    Some("Variable refresh rate (FreeSync)".into()),
                    widget::switch(o.adaptive_sync, Some(Message::AdaptiveSync)),
                ),
            ]);
        }

        let can_apply = self.changed() && self.pending.is_none() && !self.busy;
        rows.push(
            row![
                widget::detail(if self.changed() { "Not applied yet" } else { "" }),
                space::horizontal(),
                widget::small_button("Reset", (self.changed() && self.pending.is_none()).then_some(Message::Reset), theme::button::secondary),
                widget::small_button("Apply", can_apply.then_some(Message::Apply), theme::button::primary),
            ]
            .spacing(6)
            .padding(ROW_PADDING)
            .align_y(iced::Center)
            .into(),
        );
        widget::rows(rows)
    }

    fn wallpapers<'a>(&'a self, live: &'a display::Displays, o: &'a Output) -> Element<'a, Message> {
        let current = live.wallpaper(&o.id);
        let mut paths: Vec<&PathBuf> = self.library.iter().collect();
        if let Some(c) = live.wallpapers.get(&o.id).or(live.default_wallpaper.as_ref())
            && !paths.contains(&c)
        {
            paths.insert(0, c);
        }

        let mut tiles = row![].spacing(6);
        for p in paths {
            let selected = current == Some(p.as_path());
            let thumb = image(image::Handle::from_path(p))
                .width(THUMB_W)
                .height(THUMB_H)
                .content_fit(ContentFit::Cover);
            tiles = tiles.push(
                button(thumb)
                    .padding(2)
                    .on_press(Message::Wallpaper(p.clone()))
                    .style(move |t, s| theme::button::tile(t, s, selected)),
            );
        }
        let add = button(
            container(column![icon::image().size(18).style(theme::text::secondary), widget::detail("Add image...")].spacing(4).align_x(iced::Center))
                .center_x(THUMB_W)
                .center_y(THUMB_H),
        )
        .padding(2)
        .on_press(Message::Browse)
        .style(|t, s| theme::button::tile(t, s, false));
        tiles = tiles.push(add);

        container(tiles.wrap().vertical_spacing(6)).padding(8).width(Length::Fill).into()
    }
}

/// Dropdown in the shared size and style
fn picker<'a, T>(options: Vec<T>, selected: T, on_select: fn(T) -> Message) -> Element<'a, Message>
where
    T: fmt::Display + PartialEq + Clone + 'a,
{
    pick_list(options, Some(selected), on_select)
        .text_size(theme::SMALL_TEXT_SIZE + 1.0)
        .padding([3, 8])
        .width(170)
        .style(theme::pick_list::default)
        .into()
}

fn load() -> Task<Message> {
    task::blocking(|| display::load().map_err(|e| e.to_string()), Message::Loaded)
}
