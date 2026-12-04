//! Theme colours, loaded from TOML (same idea as Halloy's themes).
//!
//! The built-in theme (`assets/themes/nox.toml`) defines every colour. A user
//! theme at `~/.config/noxsettings/theme.toml` only needs the keys it changes:
//! it is merged over the built-in one before parsing.

use std::fmt;

use iced_core::Color;
use serde::{Deserialize, Deserializer};

use crate::environment;

const DEFAULT_NAME: &str = "nox";
const DEFAULT_CONTENT: &str = include_str!("../../assets/themes/nox.toml");

#[derive(Debug, Clone)]
pub struct Theme {
    pub name: String,
    pub styles: Styles,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Styles {
    pub general: General,
    pub text: Text,
    pub accent: Accent,
    pub slider: Slider,
    pub status: Status,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct General {
    #[serde(deserialize_with = "hex")]
    pub background: Color,
    #[serde(deserialize_with = "hex")]
    pub sidebar: Color,
    #[serde(deserialize_with = "hex")]
    pub card: Color,
    #[serde(deserialize_with = "hex")]
    pub hover: Color,
    #[serde(deserialize_with = "hex")]
    pub divider: Color,
    #[serde(deserialize_with = "hex")]
    pub scrollbar: Color,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Text {
    #[serde(deserialize_with = "hex")]
    pub primary: Color,
    #[serde(deserialize_with = "hex")]
    pub secondary: Color,
    #[serde(deserialize_with = "hex")]
    pub disabled: Color,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Accent {
    #[serde(deserialize_with = "hex")]
    pub color: Color,
    #[serde(deserialize_with = "hex")]
    pub background: Color,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Slider {
    #[serde(deserialize_with = "hex")]
    pub rail: Color,
    #[serde(deserialize_with = "hex")]
    pub handle: Color,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Status {
    #[serde(deserialize_with = "hex")]
    pub error: Color,
    #[serde(deserialize_with = "hex")]
    pub warning: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            name: DEFAULT_NAME.to_string(),
            styles: toml::from_str(DEFAULT_CONTENT).expect("built-in theme is valid"),
        }
    }
}

#[derive(Debug)]
pub enum Error {
    Read(std::io::Error),
    Parse(toml::de::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Read(e) => write!(f, "can't read {}: {e}", environment::theme_path().display()),
            Error::Parse(e) => write!(f, "invalid {}: {e}", environment::theme_path().display()),
        }
    }
}

impl std::error::Error for Error {}

impl Theme {
    /// Built-in theme with the user's overrides applied, if they have any.
    /// On error the caller gets the reason and can fall back to `default()`.
    pub fn load() -> Result<Self, Error> {
        let path = environment::theme_path();
        let user = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(Error::Read(e)),
        };
        Self::from_overrides(&user).map_err(Error::Parse)
    }

    fn from_overrides(user: &str) -> Result<Self, toml::de::Error> {
        let mut merged: toml::Table = toml::from_str(DEFAULT_CONTENT).expect("built-in theme is valid");
        merge(&mut merged, toml::from_str(user)?);
        Ok(Theme {
            name: "custom".to_string(),
            styles: Styles::deserialize(merged)?,
        })
    }
}

/// Recursively copy `over` onto `base` (tables merge, other values replace)
fn merge(base: &mut toml::Table, over: toml::Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => merge(b, o),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

/// "#rrggbb" or "#rrggbbaa"
pub fn hex_to_color(s: &str) -> Option<Color> {
    let h = s.strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    let a = if h.len() == 8 { byte(6)? } else { 255 };
    Some(Color::from_rgba8(byte(0)?, byte(2)?, byte(4)?, f32::from(a) / 255.0))
}

fn hex<'de, D: Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
    let s = String::deserialize(d)?;
    hex_to_color(&s).ok_or_else(|| serde::de::Error::custom(format!("\"{s}\" is not a #rrggbb or #rrggbbaa colour")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_theme_parses() {
        let t = Theme::default();
        assert_eq!(t.styles.general.background, hex_to_color("#1e1e1e").unwrap());
    }

    #[test]
    fn override_changes_only_given_keys() {
        let t = Theme::from_overrides("[accent]\ncolor = \"#ff0000\"").unwrap();
        let d = Theme::default();
        assert_eq!(t.styles.accent.color, Color::from_rgb8(255, 0, 0));
        assert_eq!(t.styles.accent.background, d.styles.accent.background);
        assert_eq!(t.styles.text.primary, d.styles.text.primary);
    }

    #[test]
    fn bad_colour_is_an_error() {
        assert!(Theme::from_overrides("[text]\nprimary = \"red\"").is_err());
    }

    #[test]
    fn hex_parsing() {
        assert_eq!(hex_to_color("#000000"), Some(Color::BLACK));
        assert_eq!(hex_to_color("#ffffff00").map(|c| c.a), Some(0.0));
        assert_eq!(hex_to_color("ffffff"), None);
        assert_eq!(hex_to_color("#fff"), None);
    }
}
