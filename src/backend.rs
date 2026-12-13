//! What the modules talk to: greetd + systemctl for real, or a fake for `-t`.

use crate::greetd::Greetd;
use crate::paths;
use anyhow::{Result, bail};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Greeter,
    Test,
}

#[derive(Debug, Clone)]
pub struct Backend {
    pub mode: Mode,
}

impl Backend {
    /// Blocking: call off the UI thread.
    pub fn login(
        &self,
        user: &str,
        password: &str,
        cmd: Vec<String>,
        env: Vec<String>,
    ) -> Result<()> {
        match self.mode {
            Mode::Greeter => Greetd::connect()?.login(user, password, cmd, env),
            Mode::Test => {
                std::thread::sleep(std::time::Duration::from_millis(600));
                if password == "fail" {
                    bail!("Wrong password");
                }
                println!("[test] login as '{user}' would start: {cmd:?}\n[test] with env: {env:?}");
                Ok(())
            }
        }
    }

    pub fn power(&self, action: &str) {
        match self.mode {
            Mode::Greeter => {
                if let Err(e) = std::process::Command::new("systemctl").arg(action).spawn() {
                    eprintln!("gimplogin: systemctl {action}: {e}");
                }
            }
            Mode::Test => println!("[test] would run: systemctl {action}"),
        }
    }

    fn state_file(&self) -> PathBuf {
        match self.mode {
            Mode::Greeter => PathBuf::from(paths::SYSTEM_STATE_DIR).join("last"),
            Mode::Test => paths::user_state_dir().join("last"),
        }
    }

    /// Last (user, session id) that logged in successfully.
    pub fn load_last(&self) -> (Option<String>, Option<String>) {
        let text = std::fs::read_to_string(self.state_file()).unwrap_or_default();
        let mut lines = text
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty());
        (lines.next(), lines.next())
    }

    pub fn save_last(&self, user: &str, session: &str) {
        let f = self.state_file();
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, format!("{user}\n{session}\n"));
    }
}
