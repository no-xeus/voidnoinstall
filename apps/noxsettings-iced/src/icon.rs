//! Font Awesome 6 icons as text (Halloy does the same with its icon font).
//! Each function returns a `Text`, so size and style are set by the caller.

use data::audio::DeviceKind;
use iced::Length;

use crate::font;
use crate::widget::Text;

fn solid<'a>(c: char) -> Text<'a> {
    to_text(c, font::ICON_SOLID)
}

fn brand<'a>(c: char) -> Text<'a> {
    to_text(c, font::ICON_BRANDS)
}

fn to_text<'a>(c: char, font: iced::Font) -> Text<'a> {
    // Fixed width and centred, so labels next to icons line up
    iced::widget::text(c.to_string())
        .font(font)
        .size(14)
        .width(Length::Fixed(20.0))
        .align_x(iced::Center)
}

pub fn gear<'a>() -> Text<'a> { solid('\u{f013}') }
pub fn volume_high<'a>() -> Text<'a> { solid('\u{f028}') }
pub fn volume_low<'a>() -> Text<'a> { solid('\u{f027}') }
pub fn volume_off<'a>() -> Text<'a> { solid('\u{f026}') }
pub fn volume_mute<'a>() -> Text<'a> { solid('\u{f6a9}') }
pub fn microphone<'a>() -> Text<'a> { solid('\u{f130}') }
pub fn microphone_mute<'a>() -> Text<'a> { solid('\u{f131}') }
pub fn headphones<'a>() -> Text<'a> { solid('\u{f025}') }
pub fn tv<'a>() -> Text<'a> { solid('\u{f26c}') }
pub fn music<'a>() -> Text<'a> { solid('\u{f001}') }
pub fn wifi<'a>() -> Text<'a> { solid('\u{f1eb}') }
pub fn desktop<'a>() -> Text<'a> { solid('\u{f390}') }
pub fn ethernet<'a>() -> Text<'a> { solid('\u{f796}') }
pub fn lock<'a>() -> Text<'a> { solid('\u{f023}') }
pub fn plane<'a>() -> Text<'a> { solid('\u{f072}') }
pub fn eye<'a>() -> Text<'a> { solid('\u{f06e}') }
pub fn eye_slash<'a>() -> Text<'a> { solid('\u{f070}') }
pub fn image<'a>() -> Text<'a> { solid('\u{f03e}') }
pub fn plus<'a>() -> Text<'a> { solid('\u{f067}') }
pub fn wave<'a>() -> Text<'a> { solid('\u{f83e}') }
pub fn sliders<'a>() -> Text<'a> { solid('\u{f1de}') }
pub fn warning<'a>() -> Text<'a> { solid('\u{f071}') }
pub fn gauge<'a>() -> Text<'a> { solid('\u{f624}') }
pub fn expand<'a>() -> Text<'a> { solid('\u{f424}') }
pub fn rotate<'a>() -> Text<'a> { solid('\u{f2f9}') }
pub fn arrows<'a>() -> Text<'a> { solid('\u{f047}') }

pub fn device<'a>(kind: DeviceKind) -> Text<'a> {
    match kind {
        DeviceKind::Speakers => volume_high(),
        DeviceKind::Hdmi => tv(),
        DeviceKind::Headphones | DeviceKind::LineIn => headphones(),
        DeviceKind::Microphone => microphone(),
        DeviceKind::Virtual => wave(),
    }
}

/// Brand icon for well-known apps, a note for everything else
pub fn app<'a>(name: &str) -> Text<'a> {
    match name.to_ascii_lowercase().as_str() {
        "discord" => brand('\u{f392}'),
        "firefox" => brand('\u{f269}'),
        "spotify" => brand('\u{f1bc}'),
        "steam" => brand('\u{f1b6}'),
        "chromium" | "google chrome" => brand('\u{f268}'),
        _ => music(),
    }
}
