//! mod1: clock. `format` is a strftime string, so it can also be a date.

use super::{Built, xalign};
use crate::config::Style;
use gtk::glib;
use gtk::prelude::*;
use std::fmt::Write as _;
use std::time::Duration;

pub fn format_now(fmt: &str) -> String {
    let mut s = String::new();
    if write!(s, "{}", chrono::Local::now().format(fmt)).is_err() {
        s = format!("bad format: {fmt}");
    }
    s
}

pub fn build(style: &Style) -> Built {
    let fmt = style.format.clone().unwrap_or_else(|| "%H:%M".into());
    let label = gtk::Label::new(Some(&format_now(&fmt)));
    label.set_xalign(xalign(style));
    label.set_hexpand(true);
    label.set_vexpand(true);

    let l = label.downgrade();
    glib::timeout_add_local(Duration::from_millis(500), move || {
        let Some(label) = l.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let text = format_now(&fmt);
        if label.text() != text {
            label.set_text(&text);
        }
        glib::ControlFlow::Continue
    });

    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    b.append(&label);
    Built {
        widget: b.upcast(),
        focus: None,
    }
}
