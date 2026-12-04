use iced::widget::button::{Catalog, Status, Style, StyleFn};
use iced::{Background, Border, Color};

use super::{RADIUS, Theme};

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(flat)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

fn button(theme: &Theme, background: Option<Color>) -> Style {
    Style {
        background: background.map(Background::Color),
        text_color: theme.styles().text.primary,
        border: Border { radius: RADIUS.into(), ..Border::default() },
        ..Style::default()
    }
}

fn hovered(status: Status) -> bool {
    matches!(status, Status::Hovered | Status::Pressed)
}

/// No background until hovered: rows and icon buttons
pub fn flat(theme: &Theme, status: Status) -> Style {
    button(theme, hovered(status).then_some(theme.styles().general.hover))
}

/// Accent-filled action: Connect, Apply, Keep
pub fn primary(theme: &Theme, status: Status) -> Style {
    let s = theme.styles();
    let mut bg = s.accent.color;
    if hovered(status) {
        bg = Color { a: 0.85, ..bg };
    }
    if status == Status::Disabled {
        bg = s.general.divider;
    }
    Style { text_color: s.general.background, ..button(theme, Some(bg)) }
}

/// Plain action on a card: Scan, Browse, Revert
pub fn secondary(theme: &Theme, status: Status) -> Style {
    let s = theme.styles();
    let bg = if hovered(status) { s.general.hover } else { s.general.divider };
    let mut style = button(theme, Some(bg));
    if status == Status::Disabled {
        style.text_color = s.text.disabled;
    }
    style
}

/// Destructive action once armed (second click of "Forget")
pub fn danger(theme: &Theme, status: Status) -> Style {
    let s = theme.styles();
    let bg = if hovered(status) { Color { a: 0.85, ..s.status.error } } else { s.status.error };
    Style { text_color: s.general.background, ..button(theme, Some(bg)) }
}

/// Wallpaper thumbnail: accent frame when it's the current one
pub fn tile(theme: &Theme, status: Status, selected: bool) -> Style {
    let s = theme.styles();
    let color = if selected {
        s.accent.color
    } else if hovered(status) {
        s.text.secondary
    } else {
        Color::TRANSPARENT
    };
    Style {
        border: Border { color, width: 2.0, radius: RADIUS.into() },
        ..button(theme, None)
    }
}

/// Sidebar entry; the active page keeps a tinted background
pub fn sidebar(theme: &Theme, status: Status, active: bool) -> Style {
    let s = theme.styles();
    let background = if active {
        Some(s.accent.background)
    } else {
        hovered(status).then_some(s.general.hover)
    };
    button(theme, background)
}
