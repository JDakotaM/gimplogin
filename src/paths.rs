//! Where gimplogin keeps its files.
//!
//! - `~/.config/gimplogin/`         theme.xcf + fonts.toml (what you edit)
//! - `~/.config/gimplogin/build/`   compiled theme (background.png, layout.json, fonts.toml)
//! - `/var/lib/gimplogin/`          compiled theme the real greeter reads at boot
//! - `/var/cache/gimplogin/`        greeter state (last user / session)

use std::path::PathBuf;

pub const SYSTEM_THEME_DIR: &str = "/var/lib/gimplogin";
pub const SYSTEM_STATE_DIR: &str = "/var/cache/gimplogin";

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    match std::env::var_os(var) {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => home().join(fallback),
    }
}

pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("gimplogin")
}

pub fn theme_xcf() -> PathBuf {
    config_dir().join("theme.xcf")
}

pub fn fonts_toml() -> PathBuf {
    config_dir().join("fonts.toml")
}

pub fn build_dir() -> PathBuf {
    config_dir().join("build")
}

pub fn user_state_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("gimplogin")
}
