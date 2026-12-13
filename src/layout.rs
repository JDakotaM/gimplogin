//! `layout.json`: what the theme compiler extracted from the XCF.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    /// Canvas size of the XCF, in pixels.
    pub canvas: [u32; 2],
    /// Module rectangles, bottom-most layer first (so later ones draw on top).
    pub modules: Vec<ModuleRect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleRect {
    /// Full layer name, e.g. `mod1` or `mod1:date`.
    pub name: String,
    /// Module kind: `mod1`..`mod4`.
    pub kind: String,
    /// Optional variant after the colon, e.g. `date`.
    pub variant: Option<String>,
    /// Bounding box of the painted pixels, in canvas pixels.
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// Average colour of the rectangle (RGBA 0-255), including layer opacity.
    pub color: Option<[u8; 4]>,
}

impl Layout {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text)?)
    }
}

/// Splits `mod1:date` into (`mod1`, Some(`date`)). Returns None if the name
/// isn't a module layer (`mod` followed by a digit).
pub fn parse_module_name(name: &str) -> Option<(String, Option<String>)> {
    let mut name = name.trim();
    // GIMP renames duplicate layers to "mod1 #1", "mod1 #2", ...: ignore that suffix.
    if let Some((head, tail)) = name.rsplit_once(" #")
        && !tail.is_empty()
        && tail.chars().all(|c| c.is_ascii_digit())
    {
        name = head.trim_end();
    }
    let (base, variant) = match name.split_once(':') {
        Some((b, v)) => (
            b.trim(),
            Some(v.trim().to_string()).filter(|v| !v.is_empty()),
        ),
        None => (name, None),
    };
    let digits = base.strip_prefix("mod")?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((base.to_string(), variant))
}

#[cfg(test)]
mod tests {
    use super::parse_module_name;

    #[test]
    fn module_names() {
        assert_eq!(parse_module_name("mod1"), Some(("mod1".into(), None)));
        assert_eq!(
            parse_module_name("mod1:date"),
            Some(("mod1".into(), Some("date".into())))
        );
        assert_eq!(parse_module_name("mod2 #1"), Some(("mod2".into(), None)));
        assert_eq!(
            parse_module_name("mod1:date #3"),
            Some(("mod1".into(), Some("date".into())))
        );
        assert_eq!(parse_module_name("model"), None);
        assert_eq!(parse_module_name("mod"), None);
    }
}
