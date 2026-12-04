use iced::widget::container;
use iced::widget::scrollable::{AutoScroll, Catalog, Rail, Scroller, Status, Style, StyleFn};
use iced::{Background, Border, Shadow};

use super::{RADIUS, Theme};

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(square)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// Square scroller, no rail background; accent while hovered or dragged
pub fn square(theme: &Theme, status: Status) -> Style {
    let s = theme.styles();
    let active = |v_hovered: bool| if v_hovered { s.accent.color } else { s.general.scrollbar };
    let scroller_color = match status {
        Status::Active { .. } => s.general.scrollbar,
        Status::Hovered { is_vertical_scrollbar_hovered, .. } => active(is_vertical_scrollbar_hovered),
        Status::Dragged { is_vertical_scrollbar_dragged, .. } => active(is_vertical_scrollbar_dragged),
    };
    let square = Border { radius: RADIUS.into(), ..Border::default() };
    let rail = Rail {
        background: None,
        border: square,
        scroller: Scroller { background: Background::Color(scroller_color), border: square },
    };
    Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: AutoScroll {
            background: Background::Color(s.general.card),
            border: square,
            shadow: Shadow::default(),
            icon: s.text.primary,
        },
    }
}
