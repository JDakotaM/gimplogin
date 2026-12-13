//! mod3: power menu.
//!
//! `dropdown = no`: a row (or column) of buttons filling the rectangle.
//! `dropdown = yes`: one power icon; clicking it slides the buttons out below
//! it, or above it when there isn't room underneath.

use super::{Built, ModuleCtx};
use crate::config::Style;
use gtk::prelude::*;

/// Gap between the power icon and the menu, in screen pixels.
const MENU_GAP: i32 = 6;

fn default_label(action: &str) -> Option<&'static str> {
    Some(match action {
        "suspend" => "Suspend",
        "hibernate" => "Hibernate",
        "reboot" => "Restart",
        "poweroff" => "Shut down",
        _ => return None,
    })
}

fn action_buttons(style: &Style, ctx: &ModuleCtx) -> Vec<gtk::Button> {
    let labels = style.labels.clone().unwrap_or_default();
    let mut out = Vec::new();
    for action in style.buttons.clone().unwrap_or_default() {
        let Some(default) = default_label(&action) else {
            eprintln!(
                "gimplogin: unknown power button '{action}' (use suspend, hibernate, reboot, poweroff)"
            );
            continue;
        };
        let text = labels
            .get(&action)
            .cloned()
            .unwrap_or_else(|| default.to_string());
        let button = gtk::Button::with_label(&text);
        button.add_css_class("gl-action");
        button.set_tooltip_text(Some(default));
        button.set_hexpand(true);
        button.set_vexpand(true);
        let backend = ctx.backend.clone();
        button.connect_clicked(move |_| backend.power(&action));
        out.push(button);
    }
    out
}

pub fn build(style: &Style, ctx: &ModuleCtx) -> Built {
    if style.dropdown == Some(true) {
        return build_dropdown(style, ctx);
    }
    let orientation = match style.orientation.as_deref() {
        Some("vertical") => gtk::Orientation::Vertical,
        _ => gtk::Orientation::Horizontal,
    };
    let row = gtk::Box::new(orientation, 0);
    row.add_css_class("gl-box");
    row.set_homogeneous(true);
    row.set_hexpand(true);
    row.set_vexpand(true);
    for button in action_buttons(style, ctx) {
        row.append(&button);
    }
    Built {
        widget: row.upcast(),
        focus: None,
    }
}

fn build_dropdown(style: &Style, ctx: &ModuleCtx) -> Built {
    let menu = gtk::Box::new(gtk::Orientation::Vertical, 0);
    menu.add_css_class("gl-box");
    menu.add_css_class("gl-power-menu");
    menu.set_homogeneous(true);
    for button in action_buttons(style, ctx) {
        button.set_vexpand(false);
        menu.append(&button);
    }

    let revealer = gtk::Revealer::new();
    revealer.set_transition_duration(220);
    revealer.set_child(Some(&menu));
    // keeps the popover at full size while the menu slides inside it
    let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
    holder.append(&revealer);

    let popover = gtk::Popover::new();
    popover.set_has_arrow(false);
    popover.add_css_class("gl-power-popover");
    popover.set_child(Some(&holder));

    let toggle = gtk::MenuButton::new();
    toggle.add_css_class("gl-power-toggle");
    toggle.set_icon_name("system-shutdown-symbolic");
    toggle.set_tooltip_text(Some("Power"));
    toggle.set_hexpand(true);
    toggle.set_vexpand(true);
    toggle.set_popover(Some(&popover));

    // decide the direction each time, from where the button is on screen right now
    {
        let (menu, revealer, holder, popover) = (
            menu.clone(),
            revealer.clone(),
            holder.clone(),
            popover.clone(),
        );
        toggle.set_create_popup_func(move |button| {
            let Some(root) = button.root() else { return };
            let root: &gtk::Widget = root.upcast_ref();
            let Some(bounds) = button.compute_bounds(root) else {
                return;
            };

            // at least as wide as the icon, so it lines up with it
            menu.set_size_request(bounds.width().round() as i32, -1);
            let (_, menu_w, _, _) = menu.measure(gtk::Orientation::Horizontal, -1);
            let (_, menu_h, _, _) = menu.measure(gtk::Orientation::Vertical, menu_w);

            let below = root.height() as f32 - (bounds.y() + bounds.height());
            let above = bounds.y();
            let up = below < (menu_h + MENU_GAP) as f32 && above > below;

            button.set_direction(if up {
                gtk::ArrowType::Up
            } else {
                gtk::ArrowType::Down
            });
            popover.set_offset(0, if up { -MENU_GAP } else { MENU_GAP });
            revealer.set_transition_type(if up {
                gtk::RevealerTransitionType::SlideUp
            } else {
                gtk::RevealerTransitionType::SlideDown
            });
            // slide out of the button's edge
            revealer.set_valign(if up {
                gtk::Align::End
            } else {
                gtk::Align::Start
            });
            holder.set_size_request(menu_w, menu_h);
            revealer.set_reveal_child(false);
        });
    }
    {
        let revealer = revealer.clone();
        popover.connect_map(move |_| {
            let revealer = revealer.clone();
            gtk::glib::idle_add_local_once(move || revealer.set_reveal_child(true));
        });
    }
    // hidden again (instantly, it's unmapped) so the next open slides too
    popover.connect_closed(move |_| revealer.set_reveal_child(false));

    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    b.append(&toggle);
    Built {
        widget: b.upcast(),
        focus: None,
    }
}
