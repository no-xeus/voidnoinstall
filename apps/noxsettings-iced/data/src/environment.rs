use std::path::PathBuf;

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(fallback))
}

/// `$XDG_CONFIG_HOME/noxsettings`, falling back to `~/.config/noxsettings`
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("noxsettings")
}

/// `$XDG_STATE_HOME/noxsettings`, falling back to `~/.local/state/noxsettings`
pub fn state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("noxsettings")
}

/// Optional user theme; any colour it sets overrides the built-in theme
pub fn theme_path() -> PathBuf {
    config_dir().join("theme.toml")
}

/// sway config
pub fn sway_config() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("sway/config")
}

/// Display and wallpaper settings saved by noxsettings, included from the
/// sway config (after its own output lines, so these win)
pub fn sway_outputs() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("sway/noxsettings.conf")
}

/// Folder wallpapers are offered from (and copied into when browsing)
pub fn wallpaper_dir() -> PathBuf {
    home().join("Pictures/Wallpapers")
}
