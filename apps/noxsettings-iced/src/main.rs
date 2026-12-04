//! noxsettings: settings panel for the sway desktop.
//!
//!   noxsettings [sound|network|displays]   open (on that page)
//!   noxsettings --restore                  re-apply settings that don't
//!                                          survive a logout (run at login)
//!
//! Structure follows Halloy (github.com/squidowl/halloy):
//!   data/                  system backends, models, theme loading (no UI)
//!   src/appearance/theme   our iced Theme, one style module per widget
//!   src/widget.rs          Element/Text aliases and shared layout helpers
//!   src/page/*             one module per page, each owning its state
//!   src/sidebar.rs         page list
//!   assets/themes/nox.toml built-in colours (override in ~/.config/noxsettings/theme.toml)

mod appearance;
mod font;
mod icon;
mod page;
mod sidebar;
mod task;
mod widget;

use iced::widget::{container, row, scrollable};
use iced::{Length, Subscription, Task, window};

pub use appearance::{Theme, theme};
use page::Page;
use widget::Element;

pub fn main() -> iced::Result {
    let mut page = Page::Sound;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--restore" => {
                if let Err(e) = data::audio::restore() {
                    eprintln!("noxsettings: restoring voice isolation: {e}");
                    std::process::exit(1);
                }
                return Ok(());
            }
            "-h" | "--help" => {
                println!("usage: noxsettings [sound|network|displays] | --restore");
                return Ok(());
            }
            name => match Page::from_name(name) {
                Some(p) => page = p,
                None => {
                    eprintln!("noxsettings: unknown page \"{name}\" (sound, network, displays)");
                    std::process::exit(2);
                }
            },
        }
    }
    // Debug: NOX_PAGE=<page> works too (used for screenshots)
    if let Some(p) = std::env::var("NOX_PAGE").ok().and_then(|n| Page::from_name(&n)) {
        page = p;
    }

    let mut app = iced::application(move || App::new(page), App::update, App::view)
        .title("Settings")
        .theme(|app: &App| app.theme.clone())
        .subscription(App::subscription)
        .default_font(font::REGULAR)
        .window(window::Settings {
            size: (820.0, 560.0).into(),
            min_size: Some((480.0, 300.0).into()),
            // Wayland app_id, used by the floating rule in the sway config
            platform_specific: window::settings::PlatformSpecific {
                application_id: "noxsettings".into(),
                ..Default::default()
            },
            ..Default::default()
        });
    for bytes in font::load() {
        app = app.font(bytes);
    }
    app.run()
}

struct App {
    theme: Theme,
    page: Page,
    sound: page::sound::Sound,
    /// Network and Displays load the first time they're opened
    network: Option<page::network::NetworkPage>,
    displays: Option<page::displays::Displays>,
}

#[derive(Debug, Clone)]
enum Message {
    Sidebar(sidebar::Message),
    Sound(page::sound::Message),
    Network(page::network::Message),
    Displays(page::displays::Message),
    /// Debug screenshot captured (see NOX_SCREENSHOT)
    Screenshot(window::Screenshot),
}

impl App {
    fn new(page: Page) -> (Self, Task<Message>) {
        let theme = data::Theme::load().unwrap_or_else(|e| {
            eprintln!("noxsettings: {e}; using the built-in theme");
            data::Theme::default()
        });
        let (sound, sound_task) = page::sound::Sound::new();
        let mut app = App { theme: theme.into(), page: Page::Sound, sound, network: None, displays: None };

        let mut tasks = vec![sound_task.map(Message::Sound), app.open(page)];

        // Debug: NOX_SCREENSHOT=file.png saves a screenshot there and exits
        // (after a moment, so the pages have loaded their data)
        if std::env::var_os("NOX_SCREENSHOT").is_some() {
            tasks.push(
                Task::perform(tokio::time::sleep(std::time::Duration::from_millis(1500)), |_| ())
                    .then(|_| window::oldest())
                    .and_then(window::screenshot)
                    .map(Message::Screenshot),
            );
        }
        (app, Task::batch(tasks))
    }

    /// Switch page, creating it (and loading its data) on first visit
    fn open(&mut self, page: Page) -> Task<Message> {
        self.page = page;
        match page {
            Page::Sound => Task::none(),
            Page::Network if self.network.is_none() => {
                let (p, t) = page::network::NetworkPage::new();
                self.network = Some(p);
                t.map(Message::Network)
            }
            Page::Network => Task::done(Message::Network(page::network::Message::Scan)),
            Page::Displays if self.displays.is_none() => {
                let (p, t) = page::displays::Displays::new();
                self.displays = Some(p);
                t.map(Message::Displays)
            }
            Page::Displays => Task::none(),
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Sidebar(msg) => match sidebar::update(msg) {
                sidebar::Event::PageSelected(page) => return self.open(page),
            },
            Message::Sound(msg) => return self.sound.update(msg).map(Message::Sound),
            Message::Network(msg) => {
                if let Some(p) = &mut self.network {
                    return p.update(msg).map(Message::Network);
                }
            }
            Message::Displays(msg) => {
                if let Some(p) = &mut self.displays {
                    return p.update(msg).map(Message::Displays);
                }
            }
            Message::Screenshot(shot) => {
                if let Some(path) = std::env::var_os("NOX_SCREENSHOT")
                    && let Err(e) = save_png(&path, &shot)
                {
                    eprintln!("noxsettings: screenshot failed: {e}");
                }
                return iced::exit();
            }
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![self.sound.subscription().map(Message::Sound)];
        // Network polling only while it's on screen
        if let (Page::Network, Some(p)) = (self.page, &self.network) {
            subs.push(p.subscription().map(Message::Network));
        }
        // The keep/revert countdown must run even on another page
        if let Some(p) = &self.displays {
            subs.push(p.subscription().map(Message::Displays));
        }
        Subscription::batch(subs)
    }

    fn view(&self) -> Element<'_, Message> {
        let page = match (self.page, &self.network, &self.displays) {
            (Page::Network, Some(p), _) => p.view().map(Message::Network),
            (Page::Displays, _, Some(p)) => p.view().map(Message::Displays),
            _ => self.sound.view().map(Message::Sound),
        };
        let content = scrollable(container(page).padding([14, 18]).width(Length::Fill)).height(Length::Fill);

        row![sidebar::view(self.page).map(Message::Sidebar), content]
            .height(Length::Fill)
            .into()
    }
}

fn save_png(path: &std::ffi::OsStr, shot: &window::Screenshot) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, shot.size.width, shot.size.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&shot.rgba)?;
    Ok(())
}
