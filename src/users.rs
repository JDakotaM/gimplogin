//! Login users (for the mod2 username dropdown) and their profile pictures
//! (for mod5).

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct User {
    pub name: String,
    pub home: PathBuf,
}

/// UID_MIN / UID_MAX from /etc/login.defs (defaults 1000 / 60000).
fn uid_range() -> (u32, u32) {
    let (mut min, mut max) = (1000, 60000);
    if let Ok(text) = std::fs::read_to_string("/etc/login.defs") {
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            match (parts.next(), parts.next().and_then(|v| v.parse().ok())) {
                (Some("UID_MIN"), Some(v)) => min = v,
                (Some("UID_MAX"), Some(v)) => max = v,
                _ => {}
            }
        }
    }
    (min, max)
}

/// People who can log in: normal UIDs with a real shell, from /etc/passwd.
pub fn list() -> Vec<User> {
    let (min, max) = uid_range();
    let text = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let mut out: Vec<User> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split(':').collect();
        if f.len() < 7 || f[0].is_empty() || f[0].starts_with(['#', '+', '-']) {
            continue;
        }
        let Ok(uid) = f[2].parse::<u32>() else {
            continue;
        };
        let shell = f[6].trim();
        let no_login = ["nologin", "false"]
            .iter()
            .any(|s| shell.rsplit('/').next() == Some(s));
        if uid < min || uid > max || no_login || out.iter().any(|u| u.name == f[0]) {
            continue;
        }
        out.push(User {
            name: f[0].to_string(),
            home: PathBuf::from(f[5]),
        });
    }
    out
}

fn readable(p: &Path) -> bool {
    std::fs::File::open(p)
        .and_then(|f| f.metadata())
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

/// The user's profile picture, as set by GNOME/KDE settings, Mugshot or any
/// other tool that uses AccountsService, or `~/.face`.
pub fn avatar(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('/') {
        return None;
    }
    let mut candidates = Vec::new();
    // AccountsService's record of the picture (usually root-only, but try)
    let record = Path::new("/var/lib/AccountsService/users").join(name);
    if let Ok(text) = std::fs::read_to_string(record)
        && let Some(icon) = text
            .lines()
            .find_map(|l| l.strip_prefix("Icon=").map(str::trim))
            .filter(|i| !i.is_empty())
    {
        candidates.push(PathBuf::from(icon));
    }
    // AccountsService's copy, readable by the greeter
    candidates.push(Path::new("/var/lib/AccountsService/icons").join(name));
    // ~/.face (Mugshot, many DEs) and ~/.face.icon (KDE), if the home is readable
    let home = list()
        .into_iter()
        .find(|u| u.name == name)
        .map(|u| u.home)
        .unwrap_or_else(|| Path::new("/home").join(name));
    candidates.push(home.join(".face"));
    candidates.push(home.join(".face.icon"));
    candidates.into_iter().find(|p| readable(p))
}
