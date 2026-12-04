use iced::widget::overlay::menu;
use iced::widget::pick_list::{Catalog, Status, Style, StyleFn};
use iced::{Background, Border, Shadow};

use super::{RADIUS, Theme};

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> <Self as Catalog>::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &<Self as Catalog>::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// Dropdown button: same look as a text field
pub fn default(theme: &Theme, status: Status) -> Style {
    let s = theme.styles();
    let border_color = match status {
        Status::Opened { .. } => s.accent.color,
        Status::Hovered => s.text.secondary,
        Status::Active => s.general.divider,
    };
    Style {
        text_color: s.text.primary,
        placeholder_color: s.text.disabled,
        handle_color: s.text.secondary,
        background: Background::Color(s.general.background),
        border: Border { color: border_color, width: 1.0, radius: RADIUS.into() },
    }
}

impl menu::Catalog for Theme {
    type Class<'a> = menu::StyleFn<'a, Self>;

    fn default<'a>() -> <Self as menu::Catalog>::Class<'a> {
        Box::new(menu_style)
    }

    fn style(&self, class: &<Self as menu::Catalog>::Class<'_>) -> menu::Style {
        class(self)
    }
}

/// The list that drops down
pub fn menu_style(theme: &Theme) -> menu::Style {
    let s = theme.styles();
    menu::Style {
        background: Background::Color(s.general.card),
        border: Border { color: s.general.divider, width: 1.0, radius: RADIUS.into() },
        text_color: s.text.primary,
        selected_text_color: s.text.primary,
        selected_background: Background::Color(s.accent.background),
        shadow: Shadow::default(),
    }
}
