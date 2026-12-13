//! Builds the greeter window: background picture + a module widget placed
//! over each rectangle from layout.json.

use crate::backend::{Backend, Mode};
use crate::config::{Config, FontSize, Style};
use crate::layout::{Layout, ModuleRect};
use crate::modules::{self, CurrentUser, ModuleCtx};
use crate::sessions;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::Cell;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::rc::Rc;

pub struct Options {
    pub mode: Mode,
    /// Where background.png and layout.json are.
    pub theme_dir: PathBuf,
    /// config.toml
    pub config: PathBuf,
    pub fullscreen: bool,
    /// Render the window to this PNG and quit (with -t).
    pub screenshot: Option<PathBuf>,
}

/// Canvas → screen mapping.
#[derive(Clone, Copy)]
struct Transform {
    sx: f64,
    sy: f64,
    ox: f64,
    oy: f64,
    screen_w: i32,
    screen_h: i32,
}

impl Transform {
    fn new(canvas: [u32; 2], w: i32, h: i32, fit: &str) -> Self {
        let (cw, ch) = (canvas[0].max(1) as f64, canvas[1].max(1) as f64);
        let (fx, fy) = (w as f64 / cw, h as f64 / ch);
        let (sx, sy) = match fit {
            "cover" => (fx.max(fy), fx.max(fy)),
            "contain" => (fx.min(fy), fx.min(fy)),
            _ => (fx, fy),
        };
        Transform {
            sx,
            sy,
            ox: (w as f64 - cw * sx) / 2.0,
            oy: (h as f64 - ch * sy) / 2.0,
            screen_w: w,
            screen_h: h,
        }
    }

    /// Module rectangle in screen pixels, kept on screen.
    fn rect(&self, m: &ModuleRect) -> (i32, i32, i32, i32) {
        let mut x = (m.x as f64 * self.sx + self.ox).round() as i32;
        let mut y = (m.y as f64 * self.sy + self.oy).round() as i32;
        let w = ((m.w as f64 * self.sx).round() as i32).clamp(1, self.screen_w);
        let h = ((m.h as f64 * self.sy).round() as i32).clamp(1, self.screen_h);
        x = x.clamp(0, self.screen_w - w);
        y = y.clamp(0, self.screen_h - h);
        (x, y, w, h)
    }

    /// Scale for lengths given in canvas pixels (fonts, padding, radius).
    fn len(&self) -> f64 {
        self.sx.min(self.sy)
    }
}

/// Used when layout.json is missing or broken, so you can always log in.
fn fallback_layout() -> Layout {
    let dark = Some([10, 8, 20, 140]);
    let m = |name: &str, x, y, w, h, color| ModuleRect {
        name: name.into(),
        kind: name.into(),
        variant: None,
        x,
        y,
        w,
        h,
        color,
    };
    Layout {
        canvas: [1920, 1080],
        modules: vec![
            m("mod1", 660, 170, 600, 180, None),
            m("mod2", 710, 470, 500, 270, dark),
            m("mod4", 710, 760, 500, 56, dark),
            m("mod3", 1600, 990, 280, 60, dark),
        ],
    }
}

fn css_color(spec: &str, layer: Option<[u8; 4]>) -> String {
    match spec.trim() {
        "none" | "" => "transparent".into(),
        "layer" => match layer {
            Some([r, g, b, a]) => format!("rgba({r},{g},{b},{:.3})", a as f64 / 255.0),
            None => "transparent".into(),
        },
        other => other.to_string(),
    }
}

/// Font size in screen pixels.
fn font_px(style: &Style, kind: &str, w: i32, h: i32, pad: f64, t: &Transform) -> f64 {
    let (w, h) = (
        (w as f64 - 2.0 * pad).max(1.0),
        (h as f64 - 2.0 * pad).max(1.0),
    );
    match &style.size {
        Some(FontSize::Px(px)) => px * t.len(),
        Some(FontSize::Word(word)) => {
            if word != "fit" {
                eprintln!("gimplogin: size = \"{word}\" not understood (use a number or \"fit\")");
            }
            match kind {
                "mod1" => {
                    let sample =
                        modules::clock::format_now(style.format.as_deref().unwrap_or("%H:%M"));
                    let chars = sample.chars().count().max(1) as f64;
                    (h * 0.75).min(w / (0.58 * chars))
                }
                "mod2" => h / 10.0,
                // dropdown: the rectangle only holds the icon, the text is in the menu
                "mod3" if style.dropdown == Some(true) => h.min(w) * 0.3,
                "mod3" => (h * 0.38).min(w / 18.0),
                _ => h * 0.4,
            }
        }
        None => 18.0 * t.len(),
    }
}

fn module_css(sel: &str, style: &Style, m: &ModuleRect, w: i32, h: i32, t: &Transform) -> String {
    let pad = style.padding_px(&m.kind) * t.len();
    let radius = style.radius.unwrap_or(0.0).max(0.0) * t.len();
    let size = font_px(style, &m.kind, w, h, pad, t).max(4.0);
    // color = "layer": text in the rectangle's own colour from GIMP
    let fg = match style.color.as_deref().map(str::trim) {
        Some("layer") => css_color("layer", m.color.map(|[r, g, b, _]| [r, g, b, 255])),
        Some(c) => c.to_string(),
        None => "#ffffff".into(),
    };
    let family = style
        .family
        .clone()
        .unwrap_or_else(|| "Sans".into())
        .replace('"', "");
    let weight = style
        .weight
        .as_ref()
        .map(|w| w.css())
        .unwrap_or_else(|| "400".into());
    let italic = if style.italic == Some(true) {
        "italic"
    } else {
        "normal"
    };
    let bg = css_color(style.background.as_deref().unwrap_or("none"), m.color);
    let field = css_color(style.field_background.as_deref().unwrap_or("none"), m.color);
    let accent = css_color(style.accent.as_deref().unwrap_or("none"), m.color);
    // fields and buttons follow the module's corners (radius = 0: all square)
    let inner_r = radius * 0.5;
    let ctrl_h = size * 2.2;

    let mut css = String::new();
    let _ = write!(
        css,
        r#"
{sel} {{ background-color: {bg}; border-radius: {radius:.1}px; padding: {pad:.1}px; }}
{sel}, {sel} * {{ font-family: "{family}"; font-size: {size:.1}px; font-weight: {weight};
  font-style: {italic}; color: {fg}; text-shadow: none; -gtk-icon-size: {size:.1}px; }}
{sel} entry, {sel} dropdown > button {{
  background: {field}; background-image: none; border: none; outline: none; box-shadow: none;
  border-radius: {inner_r:.1}px; min-height: {ctrl_h:.1}px; padding: 0 {p2:.1}px; caret-color: {fg}; }}
{sel} entry:focus-within {{ box-shadow: inset 0 0 0 2px {accent}; }}
{sel} entry placeholder, {sel} entry > text > placeholder {{ color: alpha({fg}, 0.5); }}
{sel} button.gl-action {{
  background: {accent}; background-image: none; border: none; outline: none; box-shadow: none;
  border-radius: {inner_r:.1}px; min-height: {ctrl_h:.1}px; padding: 0 {p2:.1}px; }}
{sel} button.gl-action:hover, {sel} dropdown > button:hover {{ box-shadow: inset 0 0 0 999px rgba(255,255,255,0.08); }}
{sel} button.gl-action:active {{ box-shadow: inset 0 0 0 999px rgba(0,0,0,0.15); }}
{sel} button.gl-action:disabled, {sel} entry:disabled {{ opacity: 0.6; }}
{sel} popover > contents {{ background: rgba(18,16,26,0.96); border-radius: {inner_r:.1}px; }}
{sel} .gl-box {{ border-spacing: {gap:.1}px; }}
{sel} dropdown.gl-session > button, {sel} dropdown.gl-session > button:hover,
{sel} dropdown.gl-session > button:checked {{
  background: transparent; background-image: none; box-shadow: none; border: none;
  border-radius: 0; min-height: 0; min-width: 0; padding: 0; }}
{sel} .gl-error {{ color: #ff9a8a; font-size: {small:.1}px; }}
"#,
        p2 = size * 0.7,
        small = size * 0.85,
        gap = style.spacing.unwrap_or(10.0) * t.len(),
    );
    if m.kind == "mod5" {
        // the picture's frame carries the background and shape, not the rectangle
        let side = (w.min(h) as f64 - 2.0 * pad).max(1.0);
        let r = if style.frame.as_deref().map(str::trim) == Some("square") {
            0.0
        } else {
            side / 2.0
        };
        let icon = side * 0.6;
        let _ = write!(
            css,
            r#"
{sel} {{ background-color: transparent; border-radius: 0; }}
{sel} .gl-avatar {{ background-color: {bg}; border-radius: {r:.1}px; }}
{sel} .gl-avatar image {{ -gtk-icon-size: {icon:.1}px; color: alpha({fg}, 0.85); }}
"#
        );
    }
    if style.dropdown == Some(true) && m.kind == "mod3" {
        // the icon fills most of the rectangle; the menu looks like the module
        let icon = ((w.min(h) as f64 - 2.0 * pad) * 0.55).max(8.0);
        let menu_bg = if bg == "transparent" {
            "rgba(18,16,26,0.96)".to_string()
        } else {
            bg.clone()
        };
        let menu_pad = pad.max(size * 0.4);
        let _ = write!(
            css,
            r#"
{sel} menubutton.gl-power-toggle > button {{
  background: transparent; background-image: none; border: none; outline: none; box-shadow: none;
  min-width: 0; min-height: 0; padding: 0; border-radius: {inner_r:.1}px; }}
{sel} menubutton.gl-power-toggle > button image {{ -gtk-icon-size: {icon:.1}px; }}
{sel} menubutton.gl-power-toggle > button:hover {{ box-shadow: inset 0 0 0 999px rgba(255,255,255,0.08); }}
{sel} menubutton.gl-power-toggle > button:checked, {sel} menubutton.gl-power-toggle > button:checked:hover {{
  background: rgba(255,255,255,0.12); box-shadow: none; filter: none; opacity: 1; }}
{sel} popover.gl-power-popover, {sel} popover.gl-power-popover > contents {{
  background: transparent; box-shadow: none; border: none; padding: 0; margin: 0; }}
{sel} .gl-power-menu {{ background: {menu_bg}; border-radius: {radius:.1}px; padding: {menu_pad:.1}px; }}
"#
        );
    }
    css
}

pub fn run(opts: Options) -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("dev.gimplogin.Greeter")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    let opts = Rc::new(opts);
    app.connect_activate(move |app| build(app, &opts));
    // our own argument parser already ran; don't let GTK see the args
    app.run_with_args::<&str>(&[])
}

fn build(app: &gtk::Application, opts: &Options) {
    let display = gdk::Display::default().expect("no display");
    if let Some(settings) = gtk::Settings::default() {
        let dark = settings
            .find_property("gtk-interface-color-scheme")
            .and_then(|p| glib::EnumClass::with_type(p.value_type())?.to_value_by_nick("dark"));
        if let Some(v) = dark {
            settings.set_property_from_value("gtk-interface-color-scheme", &v);
        } else {
            settings.set_gtk_application_prefer_dark_theme(true);
        }
    }

    let layout = match Layout::load(&opts.theme_dir.join("layout.json")) {
        Ok(l) => l,
        Err(e) => {
            eprintln!(
                "gimplogin: can't read {}: {e}\n  using the built-in layout (run `gimplogin -rc`)",
                opts.theme_dir.join("layout.json").display()
            );
            fallback_layout()
        }
    };
    let config = Config::load_or_default(&opts.config);
    let backend = Backend { mode: opts.mode };

    let monitor = display.monitors().item(0).and_downcast::<gdk::Monitor>();
    let (mon_w, mon_h) = monitor
        .as_ref()
        .map(|m| (m.geometry().width(), m.geometry().height()))
        .unwrap_or((1920, 1080));
    let fullscreen = opts.mode == Mode::Greeter || opts.fullscreen;
    // initial/natural size; the real layout follows whatever size we get
    let (w, h) = if fullscreen {
        (mon_w, mon_h)
    } else {
        // test window: the canvas shape, at most 80% of the monitor
        let (cw, ch) = (layout.canvas[0] as f64, layout.canvas[1] as f64);
        let s = (mon_w as f64 * 0.8 / cw)
            .min(mon_h as f64 * 0.8 / ch)
            .min(1.0);
        ((cw * s).round() as i32, (ch * s).round() as i32)
    };
    let canvas = layout.canvas;
    let fit = config.general.fit.clone();

    // shared state between modules
    let sessions = Rc::new(sessions::discover());
    let (last_user, last_session) = backend.load_last();
    let wanted = config.general.default_session.clone().or(last_session);
    let selected = wanted
        .and_then(|k| sessions.iter().position(|s| s.matches(&k)))
        .unwrap_or(0);
    let default_user = config.general.default_user.clone().or(last_user);
    let ctx = ModuleCtx {
        app: app.clone(),
        backend,
        sessions,
        selected_session: Rc::new(Cell::new(selected)),
        user: Rc::new(CurrentUser::new(default_user.as_deref().unwrap_or(""))),
        default_user,
        xsession_wrapper: config.general.xsession_wrapper.clone(),
    };

    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);

    // background: drawn with cairo using the same transform as the modules
    let bg = gtk::DrawingArea::new();
    bg.set_widget_name("gl-bg");
    let bg_path = opts.theme_dir.join("background.png");
    let surface = std::fs::File::open(&bg_path)
        .map_err(anyhow::Error::from)
        .and_then(|mut f| {
            cairo::ImageSurface::create_from_png(&mut f).map_err(anyhow::Error::from)
        });
    match surface {
        Ok(surface) => {
            let fit = fit.clone();
            bg.set_draw_func(move |_, cr, aw, ah| {
                let t = Transform::new(canvas, aw, ah, &fit);
                cr.translate(t.ox, t.oy);
                cr.scale(
                    t.sx * canvas[0] as f64 / surface.width().max(1) as f64,
                    t.sy * canvas[1] as f64 / surface.height().max(1) as f64,
                );
                let _ = cr.set_source_surface(&surface, 0.0, 0.0);
                cr.source().set_filter(cairo::Filter::Good);
                let _ = cr.paint();
            })
        }
        Err(e) => eprintln!("gimplogin: can't load {}: {e}", bg_path.display()),
    }
    root.append(&bg);

    // modules, in layer order (top-most GIMP layer is appended last = drawn on top)
    let mut placed: Vec<(String, Style, ModuleRect)> = Vec::new();
    let mut first_focus: Option<gtk::Widget> = None;
    for m in &layout.modules {
        let style = config.style(&m.kind, m.variant.as_deref());
        let built = match m.kind.as_str() {
            "mod1" => modules::clock::build(&style),
            "mod2" => modules::login::build(&style, &ctx),
            "mod3" => modules::power::build(&style, &ctx),
            "mod4" => modules::session::build(&style, &ctx),
            "mod5" => modules::avatar::build(&style, &ctx),
            other => {
                eprintln!(
                    "gimplogin: no module called {other} (layer '{}'), skipping",
                    m.name
                );
                continue;
            }
        };
        let name = format!("gl-m{}", placed.len());
        built.widget.set_widget_name(&name);
        built.widget.add_css_class("gl-module");
        built.widget.set_overflow(gtk::Overflow::Hidden);
        root.append(&built.widget);
        if first_focus.is_none() {
            first_focus = built.focus;
        }
        placed.push((format!("#{name}"), style, m.clone()));
    }
    let placed = Rc::new(placed);

    // CSS depends on the size (fonts scale with the screen), so it's rebuilt on resize
    let provider = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );
    let regen_css = {
        let (placed, provider, fit) = (placed.clone(), provider.clone(), fit.clone());
        let base = format!(
            "window.gimplogin {{ background: {}; }}\n",
            config.general.background_color
        );
        Rc::new(move |width: i32, height: i32| {
            let t = Transform::new(canvas, width, height, &fit);
            let mut css = base.clone();
            for (sel, style, m) in placed.iter() {
                let (_, _, mw, mh) = t.rect(m);
                css.push_str(&module_css(sel, style, m, mw, mh, &t));
            }
            provider.load_from_string(&css);
        })
    };
    regen_css(w, h);

    let last_size = Rc::new(Cell::new((w, h)));
    let layout_manager = {
        let (placed, fit) = (placed.clone(), fit.clone());
        crate::themelayout::ThemeLayout::new((w, h), move |widget, width, height| {
            let t = Transform::new(canvas, width, height, &fit);
            let mut child = widget.first_child();
            while let Some(c) = child {
                let index = c
                    .widget_name()
                    .strip_prefix("gl-m")
                    .and_then(|s| s.parse::<usize>().ok());
                match index.and_then(|i| placed.get(i)) {
                    Some((_, _, m)) => {
                        let (x, y, mw, mh) = t.rect(m);
                        let mw = mw.max(c.measure(gtk::Orientation::Horizontal, -1).0);
                        let mh = mh.max(c.measure(gtk::Orientation::Vertical, mw).0);
                        // a module bigger than its rectangle still stays on screen
                        let x = x.min(width - mw).max(0);
                        let y = y.min(height - mh).max(0);
                        let pos = gtk::graphene::Point::new(x as f32, y as f32);
                        c.allocate(mw, mh, -1, Some(gtk::gsk::Transform::new().translate(&pos)));
                    }
                    None => c.allocate(width, height, -1, None),
                }
                child = c.next_sibling();
            }
            if last_size.get() != (width, height) {
                last_size.set((width, height));
                let regen = regen_css.clone();
                glib::idle_add_local_once(move || regen(width, height));
            }
        })
    };
    root.set_layout_manager(Some(layout_manager));

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("gimplogin")
        .default_width(w)
        .default_height(h)
        .child(&root)
        .build();
    window.add_css_class("gimplogin");

    if opts.mode == Mode::Test {
        window.set_title(Some("gimplogin (test: password \"fail\" fails, Esc quits)"));
        let keys = gtk::EventControllerKey::new();
        let win = window.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                win.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
    }
    if fullscreen {
        match &monitor {
            Some(m) => window.fullscreen_on_monitor(m),
            None => window.fullscreen(),
        }
    }
    window.present();
    if let Some(path) = opts.screenshot.clone() {
        let (win, root) = (window.clone(), root.clone());
        glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || {
            let paintable = gtk::WidgetPaintable::new(Some(&root));
            let snap = gtk::Snapshot::new();
            paintable.snapshot(&snap, root.width() as f64, root.height() as f64);
            let saved = snap
                .to_node()
                .zip(win.renderer())
                .map(|(node, r)| r.render_texture(&node, None).save_to_png(&path));
            match saved {
                Some(Ok(())) => println!(
                    "saved {} ({}x{})",
                    path.display(),
                    root.width(),
                    root.height()
                ),
                Some(Err(e)) => eprintln!("gimplogin: saving screenshot: {e}"),
                None => eprintln!("gimplogin: nothing to screenshot"),
            }
            win.close();
        });
    }
    if let Some(f) = first_focus {
        f.grab_focus();
    }
}
