//! Minimal greetd IPC client. Each message is a native-endian u32 length
//! followed by JSON. See greetd-ipc(7).

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

pub struct Greetd {
    sock: UnixStream,
}

impl Greetd {
    pub fn connect() -> Result<Self> {
        let path = std::env::var("GREETD_SOCK")
            .context("GREETD_SOCK not set (are we running under greetd?)")?;
        Ok(Greetd {
            sock: UnixStream::connect(&path).with_context(|| format!("connecting to {path}"))?,
        })
    }

    fn request(&mut self, msg: Value) -> Result<Value> {
        let data = serde_json::to_vec(&msg)?;
        self.sock.write_all(&(data.len() as u32).to_ne_bytes())?;
        self.sock.write_all(&data)?;
        let mut len = [0u8; 4];
        self.sock.read_exact(&mut len)?;
        let mut buf = vec![0u8; u32::from_ne_bytes(len) as usize];
        self.sock.read_exact(&mut buf)?;
        Ok(serde_json::from_slice(&buf)?)
    }

    /// Authenticates and, on success, asks greetd to start `cmd`.
    /// greetd launches it once the greeter exits.
    pub fn login(
        &mut self,
        user: &str,
        password: &str,
        cmd: Vec<String>,
        env: Vec<String>,
    ) -> Result<()> {
        let mut r = self.request(json!({"type": "create_session", "username": user}))?;
        let mut info = Vec::new();
        loop {
            match r["type"].as_str() {
                Some("auth_message") => {
                    let kind = r["auth_message_type"].as_str().unwrap_or("");
                    let resp = match kind {
                        "secret" | "visible" => Value::String(password.to_string()),
                        _ => {
                            if let Some(m) = r["auth_message"].as_str() {
                                info.push(m.trim().to_string());
                            }
                            Value::Null
                        }
                    };
                    r = self
                        .request(json!({"type": "post_auth_message_response", "response": resp}))?;
                }
                Some("success") => break,
                Some("error") => {
                    let _ = self.request(json!({"type": "cancel_session"}));
                    let desc = r["description"].as_str().unwrap_or("login failed");
                    if r["error_type"].as_str() == Some("auth_error") {
                        bail!("Wrong password");
                    }
                    bail!("{desc}");
                }
                _ => {
                    let _ = self.request(json!({"type": "cancel_session"}));
                    return Err(anyhow!("unexpected reply from greetd: {r}"));
                }
            }
        }
        let r = self.request(json!({"type": "start_session", "cmd": cmd, "env": env}))?;
        if r["type"] != "success" {
            let _ = self.request(json!({"type": "cancel_session"}));
            bail!(
                "{}",
                r["description"]
                    .as_str()
                    .unwrap_or("couldn't start session")
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn send_msg(s: &mut UnixStream, v: Value) {
        let d = serde_json::to_vec(&v).unwrap();
        s.write_all(&(d.len() as u32).to_ne_bytes()).unwrap();
        s.write_all(&d).unwrap();
    }

    /// A fake greetd that accepts the password "hunter2".
    fn fake_greetd() -> (std::path::PathBuf, std::thread::JoinHandle<Vec<Value>>) {
        let path = std::env::temp_dir().join(format!(
            "gimplogin-test-{}-{:?}.sock",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let handle = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut seen = Vec::new();
            loop {
                let mut len = [0u8; 4];
                if s.read_exact(&mut len).is_err() {
                    break;
                }
                let mut buf = vec![0u8; u32::from_ne_bytes(len) as usize];
                s.read_exact(&mut buf).unwrap();
                let m: Value = serde_json::from_slice(&buf).unwrap();
                let reply = match m["type"].as_str().unwrap() {
                    "create_session" => {
                        json!({"type": "auth_message", "auth_message_type": "secret", "auth_message": "Password: "})
                    }
                    "post_auth_message_response" if m["response"] == "hunter2" => {
                        json!({"type": "success"})
                    }
                    "post_auth_message_response" => {
                        json!({"type": "error", "error_type": "auth_error", "description": "pam"})
                    }
                    _ => json!({"type": "success"}),
                };
                seen.push(m);
                send_msg(&mut s, reply);
            }
            seen
        });
        (path, handle)
    }

    #[test]
    fn login_success_starts_session() {
        let (path, h) = fake_greetd();
        let mut g = Greetd {
            sock: UnixStream::connect(&path).unwrap(),
        };
        g.login(
            "dakota",
            "hunter2",
            vec!["niri-session".into()],
            vec!["A=b".into()],
        )
        .unwrap();
        drop(g);
        let seen = h.join().unwrap();
        let types: Vec<_> = seen
            .iter()
            .map(|m| m["type"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            types,
            [
                "create_session",
                "post_auth_message_response",
                "start_session"
            ]
        );
        assert_eq!(seen[2]["cmd"], json!(["niri-session"]));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn wrong_password_cancels() {
        let (path, h) = fake_greetd();
        let mut g = Greetd {
            sock: UnixStream::connect(&path).unwrap(),
        };
        let err = g
            .login("dakota", "nope", vec!["x".into()], vec![])
            .unwrap_err();
        assert_eq!(err.to_string(), "Wrong password");
        drop(g);
        let seen = h.join().unwrap();
        assert_eq!(seen.last().unwrap()["type"], "cancel_session");
        let _ = std::fs::remove_file(path);
    }
}
