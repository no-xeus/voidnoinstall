//! The iced side of the theme (as in Halloy): wraps `data::Theme` and
//! implements each widget's `Catalog`, one module per widget. Widgets pick a
//! named style, e.g. `.style(theme::container::card)`.

use data::theme::Styles;

pub mod button;
pub mod container;
pub mod pick_list;
pub mod scrollable;
pub mod slider;
pub mod text;
pub mod text_input;
pub mod toggler;

/// Corner radius used everywhere. Square by design: change it here only.
pub const RADIUS: f32 = 0.0;

pub const TEXT_SIZE: f32 = 13.0;
pub const SMALL_TEXT_SIZE: f32 = 11.0;
pub const TITLE_SIZE: f32 = 20.0;

#[derive(Debug, Clone)]
pub struct Theme(data::Theme);

impl Theme {
    pub fn styles(&self) -> &Styles {
        &self.0.styles
    }
}

impl From<data::Theme> for Theme {
    fn from(theme: data::Theme) -> Self {
        Theme(theme)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::from(data::Theme::default())
    }
}

impl iced::theme::Base for Theme {
    fn default(_preference: iced::theme::Mode) -> Self {
        <Self as Default>::default()
    }

    fn mode(&self) -> iced::theme::Mode {
        iced::theme::Mode::Dark
    }

    fn base(&self) -> iced::theme::Style {
        iced::theme::Style {
            background_color: self.styles().general.background,
            text_color: self.styles().text.primary,
        }
    }

    fn palette(&self) -> Option<iced::theme::Palette> {
        None
    }

    fn name(&self) -> &str {
        &self.0.name
    }
}
