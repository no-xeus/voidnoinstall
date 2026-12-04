use iced::widget::text::{Catalog, Style, StyleFn};

use super::Theme;

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(|_| Style::default()) // inherit (primary text colour)
    }

    fn style(&self, class: &Self::Class<'_>) -> Style {
        class(self)
    }
}

pub fn primary(theme: &Theme) -> Style {
    Style { color: Some(theme.styles().text.primary) }
}

pub fn secondary(theme: &Theme) -> Style {
    Style { color: Some(theme.styles().text.secondary) }
}

pub fn disabled(theme: &Theme) -> Style {
    Style { color: Some(theme.styles().text.disabled) }
}

pub fn accent(theme: &Theme) -> Style {
    Style { color: Some(theme.styles().accent.color) }
}
