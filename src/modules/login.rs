//! mod2: username + password, talks to greetd (or the test backend).
//!
//! `dropdown = yes`: the username is picked from a list of the system's users
//! (the default user is preselected) instead of typed.
//! `padding = no`: no padding, and the fields stretch to fill the layer.

use super::session::{label_factory, match_popover_width};
use super::{Built, ModuleCtx, xalign};
use crate::config::Style;
use gtk::prelude::*;
use gtk::{gio, glib};
use std::rc::Rc;

/// The username field: typed, or picked from a list.
struct UserInput {
    widget: gtk::Widget,
    /// Gets the chosen username.
    get: Rc<dyn Fn() -> String>,
    /// Typed: Enter in it moves on to the password.
    entry: Option<gtk::Entry>,
}

fn user_entry(style: &Style, ctx: &ModuleCtx) -> UserInput {
    let user = gtk::Entry::new();
    user.set_placeholder_text(style.username_placeholder.as_deref());
    EntryExt::set_alignment(&user, xalign(style));
    user.set_hexpand(true);
    if let Some(u) = &ctx.default_user {
        user.set_text(u);
    }
    let current = ctx.user.clone();
    user.connect_changed(move |e| current.set(e.text().trim()));
    let e = user.clone();
    UserInput {
        widget: user.clone().upcast(),
        get: Rc::new(move || e.text().trim().to_string()),
        entry: Some(user),
    }
}

/// None if there are no users to list (then the username is typed).
fn user_dropdown(style: &Style, ctx: &ModuleCtx) -> Option<UserInput> {
    let mut names: Vec<String> = crate::users::list().into_iter().map(|u| u.name).collect();
    // the default user is always offered, even if it isn't a "normal" account
    if let Some(u) = ctx.default_user.as_ref().filter(|u| !u.is_empty())
        && !names.contains(u)
    {
        names.insert(0, u.clone());
    }
    if names.is_empty() {
        eprintln!("gimplogin: no users found for the username dropdown, showing a text field");
        return None;
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let dropdown = gtk::DropDown::from_strings(&refs);
    dropdown.set_factory(Some(&label_factory(true, xalign(style))));
    dropdown.set_list_factory(Some(&label_factory(false, xalign(style))));
    dropdown.add_css_class("gl-user");
    dropdown.set_hexpand(true);
    let start = ctx
        .default_user
        .as_ref()
        .and_then(|u| names.iter().position(|n| n == u))
        .unwrap_or(0);
    dropdown.set_selected(start as u32);
    ctx.user.set(&names[start]);
    match_popover_width(&dropdown);

    let names = Rc::new(names);
    {
        let (names, current) = (names.clone(), ctx.user.clone());
        dropdown.connect_selected_notify(move |d| {
            if let Some(n) = names.get(d.selected() as usize) {
                current.set(n);
            }
        });
    }
    let d = dropdown.clone();
    Some(UserInput {
        widget: dropdown.upcast(),
        get: Rc::new(move || {
            names
                .get(d.selected() as usize)
                .cloned()
                .unwrap_or_default()
        }),
        entry: None,
    })
}

pub fn build(style: &Style, ctx: &ModuleCtx) -> Built {
    let wrap = style.wraps_layer();
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    col.add_css_class("gl-box");
    col.set_valign(if wrap {
        gtk::Align::Fill
    } else {
        gtk::Align::Center
    });
    col.set_vexpand(true);
    col.set_hexpand(true);

    let input = if style.dropdown == Some(true) {
        user_dropdown(style, ctx)
    } else {
        None
    }
    .unwrap_or_else(|| user_entry(style, ctx));
    let picked = input.entry.is_none();
    let user = input.widget.clone();
    let username_of = input.get.clone();

    let pass = gtk::Entry::new();
    pass.set_placeholder_text(style.password_placeholder.as_deref());
    pass.set_visibility(false);
    pass.set_input_purpose(gtk::InputPurpose::Password);
    EntryExt::set_alignment(&pass, xalign(style));
    pass.set_hexpand(true);

    let status = gtk::Label::new(None);
    status.add_css_class("gl-error");
    status.set_wrap(true);
    status.set_visible(false);

    col.append(&user);
    col.append(&pass);
    col.append(&status);

    let label = style.button_label.clone().unwrap_or_default();
    let button = (!label.is_empty()).then(|| {
        let b = gtk::Button::with_label(&label);
        b.add_css_class("gl-action");
        col.append(&b);
        b
    });
    if wrap {
        // the controls share the layer's height
        user.set_vexpand(true);
        pass.set_vexpand(true);
        if let Some(b) = &button {
            b.set_vexpand(true);
        }
    }

    let submit = {
        let (user, pass, status, button) =
            (user.clone(), pass.clone(), status.clone(), button.clone());
        let (backend, sessions, selected) = (
            ctx.backend.clone(),
            ctx.sessions.clone(),
            ctx.selected_session.clone(),
        );
        let (app, wrapper) = (ctx.app.clone(), ctx.xsession_wrapper.clone());
        move || {
            let username = username_of();
            if username.is_empty() {
                user.grab_focus();
                return;
            }
            let Some(session) = sessions.get(selected.get()).cloned() else {
                status.set_text("No desktop session installed");
                status.set_visible(true);
                return;
            };
            let password = pass.text().to_string();
            let (cmd, env) = session.command(&wrapper);

            let set_busy = {
                let (user, pass, button) = (user.clone(), pass.clone(), button.clone());
                move |busy: bool| {
                    user.set_sensitive(!busy);
                    pass.set_sensitive(!busy);
                    if let Some(b) = &button {
                        b.set_sensitive(!busy);
                    }
                }
            };
            set_busy(true);
            status.set_visible(false);

            let (backend, pass, status, app) =
                (backend.clone(), pass.clone(), status.clone(), app.clone());
            glib::spawn_future_local(async move {
                let b = backend.clone();
                let u = username.clone();
                // PAM can take seconds (especially on a wrong password): don't freeze the UI
                let result = gio::spawn_blocking(move || {
                    b.login(&u, &password, cmd, env).map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|_| Err("login thread crashed".into()));
                match result {
                    Ok(()) => {
                        backend.save_last(&username, &session.id);
                        app.quit(); // greetd starts the session once we exit
                    }
                    Err(msg) => {
                        set_busy(false);
                        status.set_text(&msg);
                        status.set_visible(true);
                        pass.set_text("");
                        pass.grab_focus();
                    }
                }
            });
        }
    };
    let submit = Rc::new(submit);

    if let Some(entry) = &input.entry {
        let pass = pass.clone();
        entry.connect_activate(move |_| {
            pass.grab_focus();
        });
    }
    {
        let submit = submit.clone();
        pass.connect_activate(move |_| submit());
    }
    if let Some(b) = &button {
        let submit = submit.clone();
        b.connect_clicked(move |_| submit());
    }

    // outer box fills the rectangle (and carries its background); the form is centred in it
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    outer.append(&col);
    let focus: gtk::Widget = if picked || ctx.default_user.is_some() {
        pass.upcast()
    } else {
        user.upcast()
    };
    Built {
        widget: outer.upcast(),
        focus: Some(focus),
    }
}
