//! Fonts are read from the system at startup instead of being bundled.

use iced::{Font, font};

pub const REGULAR: Font = Font::with_name("Noto Sans");
pub const BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..REGULAR
};
pub const ICON_SOLID: Font = Font {
    family: font::Family::Name("Font Awesome 6 Free"),
    weight: font::Weight::Black,
    ..Font::DEFAULT
};
pub const ICON_BRANDS: Font = Font::with_name("Font Awesome 6 Brands");

const FILES: [&str; 4] = [
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Bold.ttf",
    "/usr/share/fonts/OTF/Font Awesome 6 Free-Solid-900.otf",
    "/usr/share/fonts/OTF/Font Awesome 6 Brands-Regular-400.otf",
];

/// Font files to register with iced. Missing ones are reported and skipped
/// (iced then falls back to its default font).
pub fn load() -> Vec<Vec<u8>> {
    FILES
        .iter()
        .filter_map(|path| match std::fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(e) => {
                eprintln!("noxsettings: can't load font {path}: {e}");
                None
            }
        })
        .collect()
}
