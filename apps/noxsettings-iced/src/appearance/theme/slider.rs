use iced::widget::slider::{Catalog, Handle, HandleShape, Rail, Status, Style, StyleFn};
use iced::{Background, Border, Color};

use super::{RADIUS, Theme};

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(|theme, status| volume(theme, status, false))
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// Thin rail with a square handle. `muted` greys it out.
pub fn volume(theme: &Theme, status: Status, muted: bool) -> Style {
    let s = theme.styles();
    let fill = if muted { s.text.disabled } else { s.accent.color };
    let handle = match (muted, status) {
        (true, _) => s.text.secondary,
        (false, Status::Active) => s.slider.handle,
        (false, Status::Hovered | Status::Dragged) => s.accent.color,
    };
    Style {
        rail: Rail {
            backgrounds: (Background::Color(fill), Background::Color(s.slider.rail)),
            width: 3.0,
            border: Border { radius: RADIUS.into(), ..Border::default() },
        },
        handle: Handle {
            shape: HandleShape::Rectangle { width: 8, border_radius: RADIUS.into() },
            background: Background::Color(handle),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}
