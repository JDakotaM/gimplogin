//! The modules that replace the modN rectangles.
//!
//! mod1 = clock, mod2 = login, mod3 = power menu, mod4 = session picker,
//! mod5 = profile picture.

pub mod avatar;
pub mod clock;
pub mod login;
pub mod power;
pub mod session;

use crate::backend::Backend;
use crate::config::Style;
use crate::sessions::Session;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// State shared between modules (the login module needs the session picker's choice).
pub struct ModuleCtx {
    pub app: gtk::Application,
    pub backend: Backend,
    pub sessions: Rc<Vec<Session>>,
    pub selected_session: Rc<Cell<usize>>,
    pub default_user: Option<String>,
    pub xsession_wrapper: String,
    /// The username currently typed or picked in mod2 (mod5 follows it).
    pub user: Rc<CurrentUser>,
}

type Listener = Box<dyn Fn(&str)>;

#[derive(Default)]
pub struct CurrentUser {
    name: RefCell<String>,
    listeners: RefCell<Vec<Listener>>,
}

impl CurrentUser {
    pub fn new(name: &str) -> Self {
        CurrentUser {
            name: RefCell::new(name.to_string()),
            listeners: RefCell::default(),
        }
    }

    pub fn get(&self) -> String {
        self.name.borrow().clone()
    }

    pub fn set(&self, name: &str) {
        if *self.name.borrow() == name {
            return;
        }
        *self.name.borrow_mut() = name.to_string();
        for f in self.listeners.borrow().iter() {
            f(name);
        }
    }

    /// Calls `f` whenever the user changes.
    pub fn subscribe(&self, f: impl Fn(&str) + 'static) {
        self.listeners.borrow_mut().push(Box::new(f));
    }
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
