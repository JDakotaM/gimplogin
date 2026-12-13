//! mod5: the profile picture of the user picked or typed in mod2.
//!
//! The picture comes from AccountsService (what GNOME/KDE settings, Mugshot
//! and similar tools set) or `~/.face`. Without one, a generic person icon is
//! shown. `frame = circle` or `frame = square` sets its shape; the shape is a
//! square as big as fits in the mod5 rectangle, centred in it.

use super::{Built, ModuleCtx};
use crate::config::Style;
use gtk::prelude::*;
use std::path::PathBuf;

pub fn build(style: &Style, ctx: &ModuleCtx) -> Built {
    match style.frame.as_deref().map(str::trim) {
        Some("circle") | Some("square") | None => {}
        Some(other) => {
            eprintln!("gimplogin: frame = \"{other}\" not understood (use circle or square)")
        }
    }

    let picture = gtk::Picture::new();
    picture.set_content_fit(gtk::ContentFit::Cover);
    picture.set_can_shrink(true);
    picture.set_hexpand(true);
    picture.set_vexpand(true);

    let fallback = gtk::Image::from_icon_name("avatar-default-symbolic");
    fallback.set_hexpand(true);
    fallback.set_vexpand(true);

    // the frame carries the shape (rounded clip) and background
    let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
    frame.add_css_class("gl-avatar");
    frame.set_overflow(gtk::Overflow::Hidden);
    frame.append(&picture);
    frame.append(&fallback);

    // keeps the frame square, centred in the rectangle
    let square = gtk::AspectFrame::new(0.5, 0.5, 1.0, false);
    square.set_child(Some(&frame));
    square.set_hexpand(true);
    square.set_vexpand(true);

    let show = {
        let (picture, fallback) = (picture.clone(), fallback.clone());
        let shown = std::cell::RefCell::new(None::<PathBuf>);
        move |user: &str| {
            let path = crate::users::avatar(user);
            if *shown.borrow() == path && path.is_some() {
                return;
            }
            match &path {
                Some(p) => picture.set_filename(Some(p)),
                None => picture.set_paintable(gtk::gdk::Paintable::NONE),
            }
            picture.set_visible(path.is_some());
            fallback.set_visible(path.is_none());
            *shown.borrow_mut() = path;
        }
    };
    show(&ctx.user.get());
    ctx.user.subscribe(show);

    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    b.append(&square);
    Built {
        widget: b.upcast(),
        focus: None,
    }
}
