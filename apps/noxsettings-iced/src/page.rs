//! One module per settings page. Each page owns its state and has its own
//! `Message`, `update`, `view` and `subscription`; the app maps their
//! messages (as Halloy does with screens).

use crate::icon;
use crate::widget::Text;

pub mod displays;
pub mod network;
pub mod sound;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Sound,
    Network,
    Displays,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Sound, Page::Network, Page::Displays];

    pub fn name(self) -> &'static str {
        match self {
            Page::Sound => "Sound",
            Page::Network => "Network",
            Page::Displays => "Displays",
        }
    }

    pub fn icon<'a>(self) -> Text<'a> {
        match self {
            Page::Sound => icon::volume_high(),
            Page::Network => icon::wifi(),
            Page::Displays => icon::desktop(),
        }
    }

    /// `noxsettings network` opens the Network page, etc.
    pub fn from_name(name: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(name))
    }
}
