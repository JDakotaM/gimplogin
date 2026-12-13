//! Finds installed desktop sessions from their .desktop files.

use std::path::Path;

#[derive(Debug, Clone)]
pub struct Session {
    pub name: String,
    /// .desktop file name without extension, e.g. `niri`.
    pub id: String,
    pub exec: Vec<String>,
    pub wayland: bool,
    pub desktop_names: Option<String>,
}

impl Session {
    /// The argv greetd should run, plus environment variables.
    pub fn command(&self, xsession_wrapper: &str) -> (Vec<String>, Vec<String>) {
        let mut cmd = Vec::new();
        if !self.wayland {
            cmd.extend(shlex::split(xsession_wrapper).unwrap_or_default());
        }
        cmd.extend(self.exec.iter().cloned());
        let desktop = self
            .desktop_names
            .clone()
            .unwrap_or_else(|| self.id.clone());
        let env = vec![
            format!(
                "XDG_SESSION_TYPE={}",
                if self.wayland { "wayland" } else { "x11" }
            ),
            format!("XDG_SESSION_DESKTOP={}", self.id),
            format!(
                "XDG_CURRENT_DESKTOP={}",
                desktop.replace(';', ":").trim_end_matches(':')
            ),
        ];
        (cmd, env)
    }

    pub fn matches(&self, key: &str) -> bool {
        self.id.eq_ignore_ascii_case(key) || self.name.eq_ignore_ascii_case(key)
    }
}

fn parse_desktop(path: &Path, wayland: bool) -> Option<Session> {
    let text = std::fs::read_to_string(path).ok()?;
    let (mut name, mut exec, mut names) = (None, None, None);
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "Name" => name = Some(v.trim().to_string()),
            "Exec" => exec = Some(v.trim().to_string()),
            "DesktopNames" => names = Some(v.trim().to_string()),
            "Hidden" | "NoDisplay" if v.trim() == "true" => return None,
            _ => {}
        }
    }
    let exec: Vec<String> = shlex::split(&exec?)?
        .into_iter()
        .filter(|a| !(a.len() == 2 && a.starts_with('%'))) // field codes like %f
        .collect();
    if exec.is_empty() {
        return None;
    }
    let id = path.file_stem()?.to_string_lossy().into_owned();
    Some(Session {
        name: name.unwrap_or_else(|| id.clone()),
        id,
        exec,
        wayland,
        desktop_names: names,
    })
}

pub fn discover() -> Vec<Session> {
    let mut out: Vec<Session> = Vec::new();
    let dirs = [
        ("/usr/share/wayland-sessions", true),
        ("/usr/local/share/wayland-sessions", true),
        ("/usr/share/xsessions", false),
        ("/usr/local/share/xsessions", false),
    ];
    for (dir, wayland) in dirs {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for f in files {
            if f.extension().is_some_and(|e| e == "desktop")
                && let Some(s) = parse_desktop(&f, wayland)
            {
                // a Wayland and X11 session with the same id: keep both, label X11
                let mut s = s;
                if out.iter().any(|o| o.name == s.name) {
                    s.name = format!("{} ({})", s.name, if wayland { "Wayland" } else { "X11" });
                }
                out.push(s);
            }
        }
    }
    out
}
