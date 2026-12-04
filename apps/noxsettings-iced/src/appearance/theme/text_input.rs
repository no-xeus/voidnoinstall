use iced::Background;
use iced::Border;
use iced::widget::text_input::{Catalog, Status, Style, StyleFn};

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

/// Dark field with a 1 px border that turns accent when focused
pub fn default(theme: &Theme, status: Status) -> Style {
    let s = theme.styles();
    let border_color = match status {
        Status::Focused { .. } => s.accent.color,
        Status::Hovered => s.text.secondary,
        Status::Active | Status::Disabled => s.general.divider,
    };
    Style {
        background: Background::Color(s.general.background),
        border: Border { color: border_color, width: 1.0, radius: RADIUS.into() },
        icon: s.text.secondary,
        placeholder: s.text.disabled,
        value: s.text.primary,
        selection: s.accent.background,
    }
}
