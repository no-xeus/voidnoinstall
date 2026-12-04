//! Widget type aliases bound to our `Theme` (as in Halloy), plus small
//! layout helpers shared by the pages.

use iced::Length;
use iced::widget::{column, container as container_widget, row, space};

use crate::appearance::theme::{self, SMALL_TEXT_SIZE, TEXT_SIZE};
use crate::{Theme, font};

pub type Renderer = iced::Renderer;
pub type Element<'a, Message> = iced::Element<'a, Message, Theme, Renderer>;
pub type Text<'a> = iced::widget::Text<'a, Theme, Renderer>;

/// Text in the default size
pub fn text<'a>(content: impl iced::widget::text::IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(content).size(TEXT_SIZE)
}

/// Small grey text (details under a name, hints)
pub fn detail<'a>(content: impl iced::widget::text::IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(content)
        .size(SMALL_TEXT_SIZE)
        .style(theme::text::secondary)
}

pub fn title<'a>(content: impl iced::widget::text::IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(content).size(theme::TITLE_SIZE).font(font::BOLD)
}

/// Name with a smaller description underneath
pub fn two_lines<'a, Message: 'a>(
    name: impl iced::widget::text::IntoFragment<'a>,
    description: impl iced::widget::text::IntoFragment<'a>,
) -> Element<'a, Message> {
    column![text(name), detail(description)].into()
}

/// Card with a small bold heading above it
pub fn section<'a, Message: 'a>(
    heading: impl iced::widget::text::IntoFragment<'a>,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let heading = iced::widget::text(heading)
        .size(SMALL_TEXT_SIZE)
        .font(font::BOLD)
        .style(theme::text::secondary);
    let card = container_widget(body).width(Length::Fill).style(theme::container::card);
    column![heading, card].spacing(5).width(Length::Fill).into()
}

/// Card with a heading and something (e.g. a button) at the right of it
pub fn section_with<'a, Message: 'a>(
    heading: impl iced::widget::text::IntoFragment<'a>,
    trailing: impl Into<Element<'a, Message>>,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let heading = iced::widget::text(heading)
        .size(SMALL_TEXT_SIZE)
        .font(font::BOLD)
        .style(theme::text::secondary);
    let header = row![heading, space::horizontal(), trailing.into()].align_y(iced::Center);
    let card = container_widget(body).width(Length::Fill).style(theme::container::card);
    column![header, card].spacing(5).width(Length::Fill).into()
}

/// Card rows joined by dividers
pub fn rows<'a, Message: 'a>(items: impl IntoIterator<Item = Element<'a, Message>>) -> Element<'a, Message> {
    let mut col = column![];
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            col = col.push(divider());
        }
        col = col.push(item);
    }
    col.into()
}

/// Standard padding of a row inside a card
pub const ROW_PADDING: iced::Padding = iced::Padding { top: 5.0, right: 10.0, bottom: 5.0, left: 10.0 };

/// Icon, name + description, then whatever goes on the right
pub fn setting_row<'a, Message: 'a>(
    icon: Text<'a>,
    name: impl iced::widget::text::IntoFragment<'a>,
    description: Option<String>,
    trailing: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut label = column![text(name)];
    if let Some(d) = description {
        label = label.push(detail(d));
    }
    row![icon.style(theme::text::secondary), label.width(Length::Fill), trailing.into()]
        .spacing(8)
        .padding(ROW_PADDING)
        .align_y(iced::Center)
        .into()
}

/// Square on/off switch
pub fn switch<'a, Message: Clone + 'a>(on: bool, on_toggle: Option<impl Fn(bool) -> Message + 'a>) -> Element<'a, Message> {
    let t = iced::widget::toggler(on).size(18).style(theme::toggler::default);
    match on_toggle {
        Some(f) => t.on_toggle(f).into(),
        None => t.into(),
    }
}

/// Small text button; `None` = disabled
pub fn small_button<'a, Message: Clone + 'a>(
    label: impl iced::widget::text::IntoFragment<'a>,
    on_press: Option<Message>,
    style: fn(&Theme, iced::widget::button::Status) -> iced::widget::button::Style,
) -> Element<'a, Message> {
    iced::widget::button(text(label).size(SMALL_TEXT_SIZE + 1.0))
        .padding([3, 10])
        .on_press_maybe(on_press)
        .style(style)
        .into()
}

/// Error or warning strip with an optional action on the right
pub fn notice<'a, Message: 'a>(
    kind: theme::container::Notice,
    message: impl iced::widget::text::IntoFragment<'a>,
    actions: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let icon = crate::icon::warning().size(13);
    container_widget(
        row![icon, text(message).width(Length::Fill), actions.into()]
            .spacing(8)
            .align_y(iced::Center),
    )
    .padding([6, 10])
    .width(Length::Fill)
    .style(move |t| theme::container::notice(t, kind))
    .into()
}

/// Centered grey message inside a card ("No apps are playing sound")
pub fn empty<'a, Message: 'a>(message: impl iced::widget::text::IntoFragment<'a>) -> Element<'a, Message> {
    container_widget(detail(message))
        .padding(12)
        .center_x(Length::Fill)
        .into()
}

/// 1 px horizontal line between rows of a card
pub fn divider<'a, Message: 'a>() -> Element<'a, Message> {
    container_widget(space::horizontal())
        .width(Length::Fill)
        .height(1)
        .style(theme::container::divider)
        .into()
}
