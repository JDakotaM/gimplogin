//! mod2: username + password, talks to greetd (or the test backend).

use super::{Built, ModuleCtx, xalign};
use crate::config::Style;
use gtk::prelude::*;
use gtk::{gio, glib};

pub fn build(style: &Style, ctx: &ModuleCtx) -> Built {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    col.add_css_class("gl-box");
    col.set_valign(gtk::Align::Center);
    col.set_vexpand(true);
    col.set_hexpand(true);

    let user = gtk::Entry::new();
    user.set_placeholder_text(style.username_placeholder.as_deref());
    EntryExt::set_alignment(&user, xalign(style));
    user.set_hexpand(true);
    if let Some(u) = &ctx.default_user {
        user.set_text(u);
    }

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
            let username = user.text().trim().to_string();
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
    let submit = std::rc::Rc::new(submit);

    {
        let pass = pass.clone();
        user.connect_activate(move |_| {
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
    let focus: gtk::Widget = if ctx.default_user.is_some() {
        pass.upcast()
    } else {
        user.upcast()
    };
    Built {
        widget: outer.upcast(),
        focus: Some(focus),
    }
}
