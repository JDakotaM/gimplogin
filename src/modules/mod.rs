//! The modules that replace the modN rectangles.
//!
//! mod1 = clock, mod2 = login, mod3 = power menu, mod4 = session picker.

pub mod clock;
pub mod login;
pub mod power;
pub mod session;

use crate::backend::Backend;
use crate::config::Style;
use crate::sessions::Session;
use std::cell::Cell;
use std::rc::Rc;

/// State shared between modules (the login module needs the session picker's choice).
pub struct ModuleCtx {
    pub app: gtk::Application,
    pub backend: Backend,
    pub sessions: Rc<Vec<Session>>,
    pub selected_session: Rc<Cell<usize>>,
    pub default_user: Option<String>,
    pub xsession_wrapper: String,
}

pub struct Built {
    pub widget: gtk::Widget,
    /// Widget that should get keyboard focus first.
    pub focus: Option<gtk::Widget>,
}

pub fn xalign(style: &Style) -> f32 {
    match style.align.as_deref() {
        Some("left") | Some("start") => 0.0,
        Some("right") | Some("end") => 1.0,
        _ => 0.5,
    }
}
