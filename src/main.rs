//! gimplogin: a greetd greeter whose theme is a GIMP .xcf file.

mod backend;
mod compile;
mod config;
mod greetd;
mod layout;
mod modules;
mod paths;
mod sessions;
mod themelayout;
mod ui;
mod users;

use backend::Mode;
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
gimplogin: a login screen themed in GIMP

USAGE:
  gimplogin -rc, --recompile   render ~/.config/gimplogin/theme.xcf with GIMP and
                               install it for the login screen
  gimplogin -t,  --test        preview the theme in a window (fake login:
                               any password works, \"fail\" fails, Esc quits)
         add -f, --fullscreen  to preview fullscreen at your monitor's size
             --screenshot FILE save the preview as a PNG and quit
  gimplogin --init             create a sample theme.xcf and config.toml
  gimplogin [--theme-dir DIR]  run as the greetd greeter (default DIR: /var/lib/gimplogin)
  gimplogin -h, --help

LAYERS (in theme.xcf):
  mod1  clock          mod2  login
  mod3  power menu     mod4  desktop session picker
  mod5  profile picture
  Name a layer mod1:date (etc.) to style it with [\"mod1:date\"] in config.toml.

FILES:
  ~/.config/gimplogin/theme.xcf    the theme (edit in GIMP)
  ~/.config/gimplogin/config.toml  fonts, styling and options per module
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |names: &[&str]| args.iter().any(|a| names.contains(&a.as_str()));

    if has(&["-h", "--help"]) {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let known = [
        "-rc",
        "--recompile",
        "-t",
        "--test",
        "-f",
        "--fullscreen",
        "--init",
        "--theme-dir",
        "--screenshot",
    ];
    let mut iter = args.iter();
    let mut theme_dir = PathBuf::from(paths::SYSTEM_THEME_DIR);
    let mut screenshot = None;
    while let Some(a) = iter.next() {
        if a == "--screenshot" {
            match iter.next() {
                Some(f) => screenshot = Some(PathBuf::from(f)),
                None => {
                    eprintln!("--screenshot needs a file name");
                    return ExitCode::FAILURE;
                }
            }
            continue;
        }
        if a == "--theme-dir" {
            match iter.next() {
                Some(d) => theme_dir = PathBuf::from(d),
                None => {
                    eprintln!("--theme-dir needs a directory");
                    return ExitCode::FAILURE;
                }
            }
        } else if !known.contains(&a.as_str()) {
            eprintln!("unknown option '{a}' (see gimplogin --help)");
            return ExitCode::FAILURE;
        }
    }

    let result = if has(&["--init"]) {
        compile::init()
    } else if has(&["-rc", "--recompile"]) {
        compile::recompile()
    } else if has(&["-t", "--test"]) {
        warn_if_stale();
        return exit(ui::run(ui::Options {
            mode: Mode::Test,
            theme_dir: paths::build_dir(),
            config: paths::config_in(&paths::config_dir()),
            fullscreen: has(&["-f", "--fullscreen"]),
            screenshot,
        }));
    } else {
        let config = paths::config_in(&theme_dir);
        return exit(ui::run(ui::Options {
            mode: Mode::Greeter,
            theme_dir,
            config,
            fullscreen: true,
            screenshot: None,
        }));
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("gimplogin: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn exit(code: gtk::glib::ExitCode) -> ExitCode {
    if code == gtk::glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Tells you when theme.xcf changed since the last -rc.
fn warn_if_stale() {
    let modified = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    match (
        modified(paths::theme_xcf()),
        modified(paths::build_dir().join("layout.json")),
    ) {
        (Some(_), None) => eprintln!("note: theme not compiled yet, run `gimplogin -rc` first"),
        (Some(x), Some(b)) if x > b => {
            eprintln!("note: theme.xcf changed since the last `gimplogin -rc`")
        }
        _ => {}
    }
}
