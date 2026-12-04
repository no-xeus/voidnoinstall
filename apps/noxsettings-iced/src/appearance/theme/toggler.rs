use iced::widget::toggler::{Catalog, Status, Style, StyleFn};
use iced::{Background, Color};

use super::{RADIUS, Theme};

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// Square switch: accent track when on
pub fn default(theme: &Theme, status: Status) -> Style {
    let s = theme.styles();
    let (on, hovered, disabled) = match status {
        Status::Active { is_toggled } => (is_toggled, false, false),
        Status::Hovered { is_toggled } => (is_toggled, true, false),
        Status::Disabled { is_toggled } => (is_toggled, false, true),
    };
    let track = match (on, disabled) {
        (_, true) => s.general.divider,
        (true, false) => s.accent.color,
        (false, false) if hovered => s.text.disabled,
        (false, false) => s.slider.rail,
    };
    let knob = if disabled { s.text.disabled } else if on { s.general.card } else { s.text.primary };
    Style {
        background: Background::Color(track),
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: Background::Color(knob),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(s.text.primary),
        border_radius: Some(RADIUS.into()),
        padding_ratio: 0.15,
    }
}
