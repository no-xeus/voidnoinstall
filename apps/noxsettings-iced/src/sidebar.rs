//! Left column: app title and one entry per page.

use iced::Length;
use iced::widget::{button, column, container, row, space};

use crate::page::Page;
use crate::widget::{self, Element};
use crate::{font, icon, theme};

pub const WIDTH: f32 = 170.0;
const ENTRY_HEIGHT: f32 = 32.0;

#[derive(Debug, Clone)]
pub enum Message {
    Select(Page),
}

#[derive(Debug, Clone)]
pub enum Event {
    PageSelected(Page),
}

pub fn update(message: Message) -> Event {
    match message {
        Message::Select(page) => Event::PageSelected(page),
    }
}

pub fn view<'a>(current: Page) -> Element<'a, Message> {
    let header = row![icon::gear().size(15), widget::text("Settings").size(15).font(font::BOLD)]
        .spacing(6)
        .align_y(iced::Center);

    let mut entries = column![container(header).padding([14, 9])];
    for page in Page::ALL {
        entries = entries.push(entry(page, page == current));
    }

    container(entries.height(Length::Fill))
        .width(WIDTH)
        .height(Length::Fill)
        .style(theme::container::sidebar)
        .into()
}

fn entry<'a>(page: Page, active: bool) -> Element<'a, Message> {
    let style = if active { theme::text::accent } else { theme::text::primary };
    let label = row![page.icon().style(style), widget::text(page.name()).style(style)]
        .spacing(6)
        .align_y(iced::Center);

    // 3 px accent bar on the left edge of the active page
    let marker = container(space::horizontal())
        .width(3)
        .height(ENTRY_HEIGHT)
        .style(move |theme| theme::container::active_marker(theme, active));
    let button = button(container(label).center_y(ENTRY_HEIGHT))
        .width(Length::Fill)
        .padding([0, 9])
        .on_press(Message::Select(page))
        .style(move |theme, status| theme::button::sidebar(theme, status, active));

    row![marker, button].into()
}
