//! Theme compiler: runs GIMP headless (Script-Fu) on theme.xcf and produces
//! `background.png` (module layers hidden), `layout.json` (module rectangles)
//! and a copy of `config.toml`.
//!
//! GIMP does the rendering, so blend modes, effects, text layers etc. all look
//! exactly like they do in GIMP. Rust then measures the module rectangles from
//! a second render that contains *only* the module layers, which means a
//! rectangle painted on a full-canvas layer still gets the right bounds.

use crate::layout::{Layout, ModuleRect, parse_module_name};
use crate::paths;
use anyhow::{Context, Result, anyhow, bail};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Script-Fu run inside GIMP. `@XCF@` and `@OUT@` are replaced before running.
const COMPILE_SCM: &str = r#"
(define out-dir "@OUT@")
(define img (car (gimp-file-load RUN-NONINTERACTIVE "@XCF@")))
(define (truthy v) (or (eq? v #t) (and (number? v) (not (= v 0)))))
(define (mod-item? it)
  (let ((n (car (gimp-item-get-name it))))
    (and (>= (string-length n) 4)
         (string=? (substring n 0 3) "mod")
         (char-numeric? (string-ref n 3)))))
(define mods '())
(define leaves '())
(define groups '())
(define (walk items)
  (for-each
    (lambda (it)
      (cond ((mod-item? it) (set! mods (cons it mods)))
            ((truthy (car (gimp-item-is-group it)))
             (set! groups (cons it groups))
             (walk (vector->list (car (gimp-item-get-children it)))))
            (else (set! leaves (cons it leaves)))))
    items))
(walk (vector->list (car (gimp-image-get-layers img))))

; normalise to 8-bit RGB so the PNGs are simple to read
(if (not (= (car (gimp-image-get-base-type img)) RGB)) (gimp-image-convert-rgb img))
(if (not (= (car (gimp-image-get-precision img)) PRECISION-U8-NON-LINEAR))
    (gimp-image-convert-precision img PRECISION-U8-NON-LINEAR))

; layer list (mods is bottom-most first because walk goes top-down and conses)
(define port (open-output-file (string-append out-dir "/layers.tsv")))
(define (field x) (display x port) (display "\t" port))
(field "canvas") (field (car (gimp-image-get-width img)))
(display (car (gimp-image-get-height img)) port) (newline port)
; bounds of each layer's own painted pixels (alpha -> selection -> bounds),
; falling back to the layer boundary if it's empty
(for-each
  (lambda (m)
    (gimp-image-select-item img CHANNEL-OP-REPLACE m)
    (let ((b (gimp-selection-bounds img))
          (off (gimp-drawable-get-offsets m)))
      (field "layer")
      (if (truthy (car b))
          (begin (field (cadr b)) (field (caddr b))
                 (field (- (cadddr b) (cadr b)))
                 (field (- (car (cddddr b)) (caddr b))))
          (begin (field (car off)) (field (cadr off))
                 (field (car (gimp-drawable-get-width m)))
                 (field (car (gimp-drawable-get-height m)))))
      (display (car (gimp-item-get-name m)) port) (newline port)))
  mods)
(gimp-selection-none img)
(close-output-port port)

; 1) background: everything except module layers
(for-each (lambda (m) (gimp-item-set-visible m FALSE)) mods)
(gimp-file-save RUN-NONINTERACTIVE img (string-append out-dir "/background.png") -1)

; 2) modules only: used to measure each rectangle and sample its colour
(for-each (lambda (l) (gimp-item-set-visible l FALSE)) leaves)
(for-each (lambda (g) (gimp-item-set-visible g TRUE)) groups)
(for-each (lambda (m) (gimp-item-set-visible m TRUE)) mods)
(gimp-file-save RUN-NONINTERACTIVE img (string-append out-dir "/modules.png") -1)
"#;

/// Script-Fu that creates the sample theme for `gimplogin --init`.
const SAMPLE_SCM: &str = r#"
(define (rect img parent name x y w h color opacity)
  (let* ((W (car (gimp-image-get-width img)))
         (H (car (gimp-image-get-height img)))
         (l (car (gimp-layer-new img name W H RGBA-IMAGE opacity LAYER-MODE-NORMAL))))
    (gimp-image-insert-layer img l parent 0)
    (gimp-context-set-foreground color)
    (gimp-image-select-round-rectangle img CHANNEL-OP-REPLACE x y w h 24 24)
    (gimp-drawable-edit-fill l FILL-FOREGROUND)
    (gimp-selection-none img)))
(let* ((img (car (gimp-image-new 1920 1080 RGB)))
       (bg (car (gimp-layer-new img "background" 1920 1080 RGB-IMAGE 100 LAYER-MODE-NORMAL)))
       (glow (car (gimp-layer-new img "glow" 1920 1080 RGBA-IMAGE 45 LAYER-MODE-SCREEN)))
       (grp (car (gimp-group-layer-new img "modules"))))
  (gimp-image-insert-layer img bg 0 0)
  (gimp-context-set-foreground '(34 18 64))
  (gimp-context-set-background '(214 88 62))
  (gimp-context-set-gradient-fg-bg-rgb)
  (gimp-drawable-edit-gradient-fill bg GRADIENT-LINEAR 0 FALSE 1 0 TRUE 0 0 1920 1080)
  (gimp-image-insert-layer img glow 0 -1)
  (gimp-context-set-foreground '(255 200 150))
  (gimp-context-set-background '(0 0 0))
  (gimp-context-set-gradient-fg-transparent)
  (gimp-drawable-edit-gradient-fill glow GRADIENT-RADIAL 0 FALSE 1 0 TRUE 1500 250 1500 1000)
  (gimp-image-insert-layer img grp 0 0)
  (rect img grp "mod3" 1600 990 280 60 '(10 8 20) 55)
  (rect img grp "mod4" 710 760 500 56 '(10 8 20) 55)
  (rect img grp "mod2" 710 470 500 270 '(10 8 20) 55)
  (rect img grp "mod1:date" 660 350 600 56 '(255 255 255) 100)
  (rect img grp "mod1" 660 170 600 180 '(255 255 255) 100)
  (gimp-xcf-save 0 img "@XCF@"))
"#;

fn scheme_str(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

fn find_gimp() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("GIMPLOGIN_GIMP") {
        return Ok(PathBuf::from(p));
    }
    for name in [
        "gimp-console",
        "gimp-console-3.2",
        "gimp-console-3.0",
        "gimp",
    ] {
        if let Some(p) = find_in_path(name) {
            return Ok(p);
        }
    }
    bail!("GIMP 3 not found (looked for gimp-console / gimp). Set GIMPLOGIN_GIMP to its path.")
}

/// Runs a Script-Fu file in headless GIMP.
fn run_script_fu(script: &str, work_dir: &Path) -> Result<()> {
    let gimp = find_gimp()?;
    let scm = work_dir.join("gimplogin.scm");
    std::fs::write(&scm, script)?;
    let load = format!("(load \"{}\")", scheme_str(&scm));
    // --quit rather than a final (gimp-quit 0): after a script error GIMP skips
    // the remaining batch commands, so it would never quit and -rc would hang.
    let out = Command::new(&gimp)
        .args([
            "-i",
            "-n",
            "--quit",
            "--batch-interpreter=plug-in-script-fu-eval",
            "-b",
        ])
        .arg(&load)
        .stdin(std::process::Stdio::null())
        .output()
        .with_context(|| format!("running {}", gimp.display()))?;
    let _ = std::fs::remove_file(&scm);
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if log.contains("execution error") || !out.status.success() {
        // GIMP is chatty; only show lines that look relevant.
        let relevant: Vec<&str> = log
            .lines()
            .filter(|l| {
                let l = l.to_lowercase();
                l.contains("error") || l.contains("script-fu") || l.contains("batch")
            })
            .collect();
        bail!("GIMP failed:\n{}", relevant.join("\n"));
    }
    Ok(())
}

struct RawLayer {
    name: String,
    x: i64,
    y: i64,
    w: i64,
    h: i64,
}

fn parse_layers_tsv(path: &Path) -> Result<([u32; 2], Vec<RawLayer>)> {
    let text = std::fs::read_to_string(path).context("GIMP didn't write layers.tsv")?;
    let mut canvas = None;
    let mut layers = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.splitn(6, '\t').collect();
        match f.first() {
            Some(&"canvas") if f.len() >= 3 => {
                canvas = Some([f[1].trim().parse()?, f[2].trim().parse()?])
            }
            Some(&"layer") if f.len() == 6 => layers.push(RawLayer {
                x: f[1].trim().parse()?,
                y: f[2].trim().parse()?,
                w: f[3].trim().parse()?,
                h: f[4].trim().parse()?,
                name: f[5].to_string(),
            }),
            _ => {}
        }
    }
    Ok((
        canvas.ok_or_else(|| anyhow!("layers.tsv has no canvas line"))?,
        layers,
    ))
}

/// An RGBA8 image.
struct Rgba {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

fn read_png_rgba(path: &Path) -> Result<Rgba> {
    let file = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut dec = png::Decoder::new(file);
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info()?;
    let mut buf = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or_else(|| anyhow!("PNG too large"))?
    ];
    let info = reader.next_frame(&mut buf)?;
    let (w, h) = (info.width, info.height);
    let n = (w * h) as usize;
    let mut px = Vec::with_capacity(n * 4);
    let src = &buf[..info.buffer_size()];
    // rows may be padded: use line_size
    for row in 0..h as usize {
        let line = &src[row * info.line_size..(row + 1) * info.line_size];
        for col in 0..w as usize {
            let rgba = match info.color_type {
                png::ColorType::Rgba => [
                    line[col * 4],
                    line[col * 4 + 1],
                    line[col * 4 + 2],
                    line[col * 4 + 3],
                ],
                png::ColorType::Rgb => [line[col * 3], line[col * 3 + 1], line[col * 3 + 2], 255],
                png::ColorType::GrayscaleAlpha => {
                    let g = line[col * 2];
                    [g, g, g, line[col * 2 + 1]]
                }
                png::ColorType::Grayscale => {
                    let g = line[col];
                    [g, g, g, 255]
                }
                png::ColorType::Indexed => bail!("unexpected indexed PNG"),
            };
            px.extend_from_slice(&rgba);
        }
    }
    Ok(Rgba { w, h, px })
}

/// Bounding box of visible pixels inside the layer bounds, plus their average colour.
fn measure(img: &Rgba, l: &RawLayer) -> Option<(u32, u32, u32, u32, [u8; 4])> {
    let x0 = l.x.clamp(0, img.w as i64) as u32;
    let y0 = l.y.clamp(0, img.h as i64) as u32;
    let x1 = (l.x + l.w).clamp(0, img.w as i64) as u32;
    let y1 = (l.y + l.h).clamp(0, img.h as i64) as u32;
    let (mut bx0, mut by0, mut bx1, mut by1) = (u32::MAX, u32::MAX, 0, 0);
    let (mut sr, mut sg, mut sb, mut sa, mut count) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * img.w + x) * 4) as usize;
            let a = img.px[i + 3] as u64;
            if a <= 8 {
                continue;
            }
            bx0 = bx0.min(x);
            by0 = by0.min(y);
            bx1 = bx1.max(x + 1);
            by1 = by1.max(y + 1);
            sr += img.px[i] as u64 * a;
            sg += img.px[i + 1] as u64 * a;
            sb += img.px[i + 2] as u64 * a;
            sa += a;
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }
    let color = [
        (sr / sa) as u8,
        (sg / sa) as u8,
        (sb / sa) as u8,
        (sa / count) as u8,
    ];
    Some((bx0, by0, bx1 - bx0, by1 - by0, color))
}

fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(".gimplogin-write-test");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// `gimplogin -rc`
pub fn recompile() -> Result<()> {
    let xcf = paths::theme_xcf();
    if !xcf.exists() {
        bail!(
            "no theme found at {}\nCreate one in GIMP, or run `gimplogin --init` for a sample.",
            xcf.display()
        );
    }
    let build = paths::build_dir();
    std::fs::create_dir_all(&build)?;

    // Only one compile at a time: saving config.toml / theme.xcf starts one
    // through gimplogin-recompile.path, and `gimplogin -rc` right after would
    // otherwise run a second GIMP over the same files.
    let lock = std::fs::File::create(build.join(".lock"))?;
    if lock.try_lock().is_err() {
        println!("another recompile is running, waiting for it…");
        lock.lock()?;
    }

    // GIMP writes into a scratch folder of this run, so nothing else can
    // delete its files halfway through.
    let work = build.join(format!(".work-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let result = compile_into(&xcf, &build, &work);
    let _ = std::fs::remove_dir_all(&work);
    result?;

    crate::config::ensure_config_toml()?;
    std::fs::copy(paths::config_toml(), build.join("config.toml"))?;
    let _ = std::fs::remove_file(build.join("fonts.toml"));
    for f in ["modules.png", "layers.tsv"] {
        let _ = std::fs::remove_file(build.join(f)); // left by older versions
    }
    println!("compiled theme -> {}", build.display());

    install_system_theme(&build)
}

/// Renders `xcf` with GIMP in `work`, then writes background.png and
/// layout.json to `build`.
fn compile_into(xcf: &Path, build: &Path, work: &Path) -> Result<()> {
    println!("rendering {} with GIMP…", xcf.display());
    let script = COMPILE_SCM
        .replace("@XCF@", &scheme_str(xcf))
        .replace("@OUT@", &scheme_str(work));
    run_script_fu(&script, work)?;

    let (canvas, raw) = parse_layers_tsv(&work.join("layers.tsv"))?;
    let modules_png = read_png_rgba(&work.join("modules.png")).context("reading modules.png")?;
    if !work.join("background.png").exists() {
        bail!("GIMP didn't write background.png");
    }

    let mut modules = Vec::new();
    for l in &raw {
        let Some((kind, variant)) = parse_module_name(&l.name) else {
            eprintln!(
                "warning: ignoring layer '{}' (module layers are named mod<N> or mod<N>:<variant>)",
                l.name
            );
            continue;
        };
        let (x, y, w, h, color) = match measure(&modules_png, l) {
            Some((x, y, w, h, c)) => (x, y, w, h, Some(c)),
            None => {
                eprintln!(
                    "warning: layer '{}' is empty or transparent, using its layer bounds",
                    l.name
                );
                (
                    l.x.max(0) as u32,
                    l.y.max(0) as u32,
                    l.w as u32,
                    l.h as u32,
                    None,
                )
            }
        };
        if w == canvas[0] && h == canvas[1] {
            eprintln!(
                "warning: '{}' covers the whole canvas. Is the layer missing an alpha channel?",
                l.name
            );
        }
        println!("  {:<12} {:>4}x{:<4} at {:>4},{:<4}", l.name, w, h, x, y);
        modules.push(ModuleRect {
            name: l.name.clone(),
            kind,
            variant,
            x,
            y,
            w,
            h,
            color,
        });
    }
    if !modules.iter().any(|m| m.kind == "mod2") {
        eprintln!("warning: no mod2 (login) layer: nobody will be able to log in with this theme!");
    }

    let layout = Layout { canvas, modules };
    std::fs::write(
        work.join("layout.json"),
        serde_json::to_string_pretty(&layout)?,
    )?;
    // rename is atomic, so the build folder never has half a theme in it
    for f in ["background.png", "layout.json"] {
        std::fs::rename(work.join(f), build.join(f)).with_context(|| format!("moving {f}"))?;
    }
    Ok(())
}

/// Copies the compiled theme to /var/lib/gimplogin for the real greeter.
fn install_system_theme(build: &Path) -> Result<()> {
    let sys = Path::new(paths::SYSTEM_THEME_DIR);
    if sys.is_dir() && dir_writable(sys) {
        for f in ["background.png", "layout.json", "config.toml"] {
            std::fs::copy(build.join(f), sys.join(f)).with_context(|| format!("copying {f}"))?;
        }
        // from before fonts.toml was renamed to config.toml
        let _ = std::fs::remove_file(sys.join("fonts.toml"));
        println!("installed theme -> {}", sys.display());
    } else {
        let user = std::env::var("USER").unwrap_or_else(|_| "$USER".into());
        println!(
            "note: {} doesn't exist or isn't writable, so the login screen wasn't updated.\n      \
             Run once:  sudo install -d -o {user} -m 755 {}",
            sys.display(),
            sys.display()
        );
    }
    Ok(())
}

/// `gimplogin --init`: writes a sample theme.xcf and config.toml if they don't exist.
pub fn init() -> Result<()> {
    let dir = paths::config_dir();
    std::fs::create_dir_all(&dir)?;
    let xcf = paths::theme_xcf();
    if xcf.exists() {
        println!("{} already exists, leaving it alone", xcf.display());
    } else {
        println!("creating sample theme with GIMP…");
        run_script_fu(&SAMPLE_SCM.replace("@XCF@", &scheme_str(&xcf)), &dir)?;
        println!("wrote {}", xcf.display());
    }
    if crate::config::ensure_config_toml()? {
        println!("wrote {}", paths::config_toml().display());
    } else {
        println!(
            "{} already exists, leaving it alone",
            paths::config_toml().display()
        );
    }
    println!("next: open the theme in GIMP, then run `gimplogin -rc` and `gimplogin -t`");
    Ok(())
}
