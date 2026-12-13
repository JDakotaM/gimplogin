//! Where gimplogin keeps its files.
//!
//! - `~/.config/gimplogin/`         theme.xcf + config.toml (what you edit)
//! - `~/.config/gimplogin/build/`   compiled theme (background.png, layout.json, config.toml)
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

pub fn config_toml() -> PathBuf {
    config_dir().join("config.toml")
}

/// What config.toml used to be called. Read if config.toml doesn't exist yet,
/// and renamed to config.toml by `-rc` / `--init`.
pub fn legacy_fonts_toml() -> PathBuf {
    config_dir().join("fonts.toml")
}

/// The config file to read: config.toml, or an old fonts.toml if that's all there is.
pub fn config_in(dir: &std::path::Path) -> PathBuf {
    let new = dir.join("config.toml");
    let old = dir.join("fonts.toml");
    if !new.exists() && old.exists() {
        old
    } else {
        new
    }
}

pub fn build_dir() -> PathBuf {
    config_dir().join("build")
}

pub fn user_state_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("gimplogin")
}
