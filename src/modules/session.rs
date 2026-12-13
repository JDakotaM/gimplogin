//! mod4: desktop environment / session picker.
//!
//! The picker follows the width of the mod4 rectangle: long names are
//! ellipsized instead of widening it, and the list that opens is as wide as
//! the picker.

use super::{Built, ModuleCtx};
use crate::config::Style;
use gtk::prelude::*;

/// Labels for the picker's items; `ellipsize` for the closed button, so a long
/// name can't push the module wider than its rectangle.
pub(super) fn label_factory(ellipsize: bool, xalign: f32) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = gtk::Label::new(None);
        label.set_xalign(xalign);
        if ellipsize {
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_hexpand(true);
        } else {
            label.set_wrap(true);
        }
        item.set_child(Some(&label));
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let text = item
            .item()
            .and_downcast::<gtk::StringObject>()
            .map(|s| s.string());
        if let (Some(label), Some(text)) = (item.child().and_downcast::<gtk::Label>(), text) {
            label.set_label(&text);
        }
    });
    factory
}

pub fn build(_style: &Style, ctx: &ModuleCtx) -> Built {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    if ctx.sessions.is_empty() {
        let l = gtk::Label::new(Some("No sessions found"));
        l.set_vexpand(true);
        b.append(&l);
        return Built {
            widget: b.upcast(),
            focus: None,
        };
    }
    let names: Vec<&str> = ctx.sessions.iter().map(|s| s.name.as_str()).collect();
    let dropdown = gtk::DropDown::from_strings(&names);
    dropdown.set_factory(Some(&label_factory(true, 0.0)));
    dropdown.set_list_factory(Some(&label_factory(false, 0.0)));
    dropdown.set_selected(ctx.selected_session.get() as u32);
    dropdown.add_css_class("gl-session");
    dropdown.set_hexpand(true);
    dropdown.set_vexpand(true);
    let selected = ctx.selected_session.clone();
    dropdown.connect_selected_notify(move |d| selected.set(d.selected() as usize));

    match_popover_width(&dropdown);

    b.append(&dropdown);
    Built {
        widget: b.upcast(),
        focus: None,
    }
}

/// The open list takes the dropdown's current width (which follows the layer).
pub(super) fn match_popover_width(dropdown: &gtk::DropDown) {
    let mut child = dropdown.first_child();
    while let Some(c) = child {
        if let Some(popover) = c.downcast_ref::<gtk::Popover>() {
            let dd = dropdown.downgrade();
            popover.connect_show(move |p| {
                if let Some(dd) = dd.upgrade() {
                    p.set_size_request(dd.width(), -1);
                }
            });
        }
        child = c.next_sibling();
    }
}
