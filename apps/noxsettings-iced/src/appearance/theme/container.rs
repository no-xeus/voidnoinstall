use iced::widget::container::{Catalog, Style, StyleFn, transparent};
use iced::{Background, Border, Color};

use super::{RADIUS, Theme};

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(transparent)
    }

    fn style(&self, class: &Self::Class<'_>) -> Style {
        class(self)
    }
}

fn filled(color: Color) -> Style {
    Style {
        background: Some(Background::Color(color)),
        border: Border { radius: RADIUS.into(), ..Border::default() },
        ..Style::default()
    }
}

pub fn sidebar(theme: &Theme) -> Style {
    filled(theme.styles().general.sidebar)
}

/// Group of rows on a page (Output, Input, ...)
pub fn card(theme: &Theme) -> Style {
    filled(theme.styles().general.card)
}

/// 1 px line between rows
pub fn divider(theme: &Theme) -> Style {
    filled(theme.styles().general.divider)
}

/// Message strip at the top of a page
pub fn notice(theme: &Theme, kind: Notice) -> Style {
    let s = theme.styles();
    let color = match kind {
        Notice::Error => s.status.error,
        Notice::Warning => s.status.warning,
    };
    Style {
        background: Some(Background::Color(Color { a: 0.15, ..color })),
        border: Border { color, width: 1.0, radius: RADIUS.into() },
        text_color: Some(s.text.primary),
        ..Style::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Error,
    Warning,
}

/// Bar on the left edge of the active sidebar entry
pub fn active_marker(theme: &Theme, active: bool) -> Style {
    filled(if active { theme.styles().accent.color } else { Color::TRANSPARENT })
}

/// Square selection mark: outlined when off, filled when on
pub fn selection_mark(theme: &Theme, on: bool) -> Style {
    let s = theme.styles();
    Style {
        background: on.then_some(Background::Color(s.accent.color)),
        border: Border {
            color: if on { s.accent.color } else { s.text.disabled },
            width: 1.5,
            radius: RADIUS.into(),
        },
        ..Style::default()
    }
}

/// Centre dot of a selected mark (card colour punched through the accent)
pub fn selection_mark_dot(theme: &Theme, on: bool) -> Style {
    filled(if on { theme.styles().general.card } else { Color::TRANSPARENT })
}
