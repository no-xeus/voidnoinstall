//! Everything noxsettings needs that isn't UI: system backends (PipeWire via
//! pactl, Wi-Fi via wpa_cli, displays via swaymsg), theme loading and file
//! locations. Kept free of iced widgets (only `iced_core::Color`).
//!
//! Backends shell out to the standard command-line tools, so every call is
//! blocking: the UI runs them on a background thread.

pub mod audio;
pub mod command;
pub mod display;
pub mod environment;
pub mod network;
pub mod theme;

pub use audio::Audio;
pub use display::Displays;
pub use network::Network;
pub use theme::Theme;
