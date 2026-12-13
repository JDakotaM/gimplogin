//! `config.toml`: fonts, styling and options per module.
//!
//! Sections cascade: built-in defaults → `[default]` → `[modN]` → `["modN:variant"]`.

use crate::paths;
use anyhow::Result;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

pub const DEFAULT_CONFIG_TOML: &str = include_str!("../extra/config.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum FontSize {
    Px(f64),
    /// "fit": scale to the module rectangle.
    Word(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Weight {
    Num(u32),
    Name(String),
}

/// `padding = 28` (canvas pixels), or `padding = yes` / `padding = no`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Padding {
    Px(f64),
    /// yes: the module's usual padding. no: none, and the module fills (wraps
    /// to) its layer edge to edge.
    Toggle(bool),
}

impl<'de> Deserialize<'de> for Padding {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum V {
            N(f64),
            B(bool),
            S(String),
        }
        match V::deserialize(d)? {
            V::N(n) => Ok(Padding::Px(n)),
            V::B(b) => Ok(Padding::Toggle(b)),
            V::S(s) => parse_yes_no(&s).map(Padding::Toggle).ok_or_else(|| {
                serde::de::Error::custom(format!(
                    "padding: expected a number, yes or no, got \"{s}\""
                ))
            }),
        }
    }
}

/// The padding a module gets with `padding = yes`.
pub fn default_padding(kind: &str) -> f64 {
    match kind {
        "mod2" => 28.0,
        "mod3" => 8.0,
        "mod4" => 6.0,
        _ => 0.0,
    }
}

impl Weight {
    pub fn css(&self) -> String {
        match self {
            Weight::Num(n) => n.to_string(),
            Weight::Name(s) => s.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    // text
    pub family: Option<String>,
    pub size: Option<FontSize>,
    pub weight: Option<Weight>,
    pub italic: Option<bool>,
    pub color: Option<String>,
    pub align: Option<String>,
    // box
    /// "none", "layer" (the rectangle's colour from GIMP) or a CSS colour.
    pub background: Option<String>,
    pub radius: Option<f64>,
    pub padding: Option<Padding>,
    pub spacing: Option<f64>,
    // controls
    pub field_background: Option<String>,
    pub accent: Option<String>,
    // mod1 (clock)
    pub format: Option<String>,
    // mod2 (login)
    pub username_placeholder: Option<String>,
    pub password_placeholder: Option<String>,
    pub button_label: Option<String>,
    // mod5 (profile picture)
    /// "circle" or "square".
    pub frame: Option<String>,
    // mod3 (power)
    pub buttons: Option<Vec<String>>,
    pub labels: Option<HashMap<String, String>>,
    pub orientation: Option<String>,
    /// mod2: `dropdown = yes` picks the username from a list instead of typing it.
    /// mod3: `dropdown = yes` is a single power icon that slides the menu open.
    #[serde(default, deserialize_with = "yes_no")]
    pub dropdown: Option<bool>,
}

fn parse_yes_no(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "yes" | "on" | "true" => Some(true),
        "no" | "off" | "false" => Some(false),
        _ => None,
    }
}

/// Accepts `true`/`false` and the strings "yes"/"no"/"on"/"off".
fn yes_no<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum V {
        B(bool),
        S(String),
    }
    match V::deserialize(d)? {
        V::B(b) => Ok(Some(b)),
        V::S(s) => parse_yes_no(&s)
            .map(Some)
            .ok_or_else(|| serde::de::Error::custom(format!("expected yes or no, got \"{s}\""))),
    }
}

/// TOML needs strings in quotes, so bare words like `key = yes` or
/// `frame = circle` become `key = "yes"` before parsing.
fn quote_bare_words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let fixed = line.split_once('=').and_then(|(key, value)| {
            let k = key.trim();
            if k.is_empty()
                || !k
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return None;
            }
            let v = value.trim_start();
            let word: String = v.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
            let rest = v[word.len()..].trim_start();
            // true/false are TOML booleans; inf/nan are TOML numbers
            let is_word =
                !word.is_empty() && !matches!(word.as_str(), "true" | "false" | "inf" | "nan");
            (is_word && (rest.is_empty() || rest.starts_with('#')))
                .then(|| format!("{key}= \"{word}\" {rest}"))
        });
        out.push_str(fixed.as_deref().unwrap_or(line));
        out.push('\n');
    }
    out
}

macro_rules! merge_fields {
    ($base:expr, $over:expr, $($f:ident),*) => {
        Style { $($f: $over.$f.clone().or_else(|| $base.$f.clone()),)* }
    };
}

impl Style {
    /// Padding in canvas pixels.
    pub fn padding_px(&self, kind: &str) -> f64 {
        match self.padding {
            Some(Padding::Px(n)) => n.max(0.0),
            Some(Padding::Toggle(true)) | None => default_padding(kind),
            Some(Padding::Toggle(false)) => 0.0,
        }
    }

    /// `padding = no`: the module fills its layer edge to edge.
    pub fn wraps_layer(&self) -> bool {
        self.padding == Some(Padding::Toggle(false))
    }

    /// Fields set in `over` win.
    fn merged(&self, over: &Style) -> Style {
        merge_fields!(
            self,
            over,
            family,
            size,
            weight,
            italic,
            color,
            align,
            background,
            radius,
            padding,
            spacing,
            field_background,
            accent,
            format,
            username_placeholder,
            password_placeholder,
            button_label,
            frame,
            buttons,
            labels,
            orientation,
            dropdown
        )
    }

    fn builtin(kind: &str) -> Style {
        let mut s = Style {
            family: Some("Sans".into()),
            size: Some(FontSize::Px(18.0)),
            weight: Some(Weight::Num(400)),
            italic: Some(false),
            color: Some("#ffffff".into()),
            align: Some("center".into()),
            background: Some("none".into()),
            radius: Some(0.0),
            padding: Some(Padding::Px(default_padding(kind))),
            spacing: Some(10.0),
            field_background: Some("rgba(255,255,255,0.10)".into()),
            accent: Some("rgba(255,255,255,0.20)".into()),
            format: Some("%H:%M".into()),
            username_placeholder: Some("Username".into()),
            password_placeholder: Some("Password".into()),
            button_label: Some("Log in".into()),
            frame: Some("circle".into()),
            buttons: Some(vec!["suspend".into(), "reboot".into(), "poweroff".into()]),
            labels: Some(HashMap::new()),
            orientation: Some("horizontal".into()),
            dropdown: Some(false),
        };
        match kind {
            "mod1" => s.size = Some(FontSize::Word("fit".into())),
            "mod3" | "mod4" => s.size = Some(FontSize::Px(16.0)),
            _ => {}
        }
        s
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    /// Prefilled username (otherwise the last one used).
    pub default_user: Option<String>,
    /// Session name or .desktop file name to preselect (otherwise the last one used).
    pub default_session: Option<String>,
    /// Command prefix used to start X11 sessions.
    pub xsession_wrapper: String,
    /// How the background maps to screens of a different aspect ratio:
    /// "stretch", "cover" or "contain".
    pub fit: String,
    /// Colour behind the background (visible with fit = "contain").
    pub background_color: String,
}

impl Default for General {
    fn default() -> Self {
        General {
            default_user: None,
            default_session: None,
            xsession_wrapper: "startx /usr/bin/env".into(),
            fit: "stretch".into(),
            background_color: "#000000".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub general: General,
    #[serde(flatten)]
    pub sections: HashMap<String, Style>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Config> {
        let text = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&quote_bare_words(&text))?)
    }

    /// Loads the config, falling back to defaults (with a message) so the
    /// login screen never fails to appear because of a typo.
    pub fn load_or_default(path: &Path) -> Config {
        match Config::load(path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!(
                    "gimplogin: {}: {e:#}\n  using the default settings",
                    path.display()
                );
                Config::default()
            }
        }
    }

    pub fn style(&self, kind: &str, variant: Option<&str>) -> Style {
        let mut s = Style::builtin(kind);
        if let Some(d) = self.sections.get("default") {
            s = s.merged(d);
        }
        if let Some(k) = self.sections.get(kind) {
            s = s.merged(k);
        }
        if let Some(v) = variant.and_then(|v| self.sections.get(&format!("{kind}:{v}"))) {
            s = s.merged(v);
        }
        s
    }
}

/// Makes sure config.toml exists: renames an old fonts.toml to it, or writes
/// the default one. Returns true if it wrote the default.
pub fn ensure_config_toml() -> Result<bool> {
    let path = paths::config_toml();
    if path.exists() {
        return Ok(false);
    }
    std::fs::create_dir_all(paths::config_dir())?;
    let old = paths::legacy_fonts_toml();
    if old.exists() {
        std::fs::rename(&old, &path)?;
        println!("renamed {} -> {}", old.display(), path.display());
        return Ok(false);
    }
    std::fs::write(&path, DEFAULT_CONFIG_TOML)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_parses() {
        let c: Config = toml::from_str(&quote_bare_words(DEFAULT_CONFIG_TOML)).unwrap();
        let login = c.style("mod2", None);
        assert_eq!(login.padding, Some(Padding::Toggle(true)));
        assert_eq!(login.padding_px("mod2"), 28.0);
        assert_eq!(c.style("mod5", None).frame.as_deref(), Some("circle"));
    }

    #[test]
    fn padding_values() {
        let c: Config = toml::from_str(&quote_bare_words(
            "[mod2]\npadding = no\ndropdown = yes\n[mod3]\npadding = 4\n",
        ))
        .unwrap();
        let login = c.style("mod2", None);
        assert!(login.wraps_layer());
        assert_eq!(login.padding_px("mod2"), 0.0);
        assert_eq!(login.dropdown, Some(true));
        assert_eq!(c.style("mod3", None).padding_px("mod3"), 4.0);
        assert_eq!(c.style("mod4", None).padding_px("mod4"), 6.0);
    }
}
