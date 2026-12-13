# gimplogin

**Design your Linux login screen in GIMP.** Paint whatever you want, mark where the clock,
login box and buttons go, and that image becomes your login screen.

![preview](docs/preview.png)

gimplogin is a greeter for [greetd](https://sr.ht/~kennylevinsen/greetd/), meaning the login
screen you see when your computer boots.

---

## 1. Install

Open a terminal and paste these three lines:

```sh
git clone https://github.com/JDakotaM/gimplogin.git
cd gimplogin
./install.sh
```

Type your password when asked. The installer:

1. installs everything it needs (greetd, cage, GIMP, GTK 4, Rust) with your package manager
   (Arch, Debian/Ubuntu, Fedora or openSUSE)
2. builds gimplogin and copies it to `/usr/local/bin`
3. creates a starter theme in `~/.config/gimplogin/`
4. points greetd at gimplogin
5. **turns on greetd as your login screen, but only if you don't already have one.**
   If you use another login screen (GDM, SDDM, LightDM…), the installer leaves it alone and
   prints the two commands that switch over.

> Run it as your normal user, **not** with `sudo ./install.sh`.

## 2. Preview it

```sh
gimplogin -t
```

A window shows your login screen. Any password "works" here, and typing `fail` shows the error
message. Press **Esc** to close it.

## 3. Make it yours

Open the theme in GIMP:

```sh
gimp ~/.config/gimplogin/theme.xcf
```

- **Paint anything** you like: photos, text, filters, blend modes. It all shows up exactly as in GIMP.
- **To place a widget**, add a new layer, draw a filled rectangle where the widget should go, and
  rename the layer to one of these names:

| Layer name | What appears there |
|---|---|
| `mod1` | clock |
| `mod2` | login box (username, password, button) |
| `mod3` | power buttons (suspend, restart, shut down…) |
| `mod4` | desktop picker (GNOME, KDE, Hyprland, …) |
| `mod5` | profile picture of the user logging in |

Then save (**File → Save**, or Ctrl+S).

The installer turns on auto-recompile, so the login screen updates every time you save. To push
changes by hand, run `gimplogin -rc`.

## 4. Reboot

That's it. Your new login screen appears on the next boot.

---

## Settings: fonts, colours and options

Fonts, text colours, button styles and module options live in `~/.config/gimplogin/config.toml`.
Every option is explained in comments inside the file. (It used to be called `fonts.toml`; an old
`fonts.toml` is renamed to `config.toml` the next time you run `gimplogin -rc`.) After editing it,
run `gimplogin -t` to see the change right away.

Some handy options:

- `color = "layer"` makes text the same colour as the rectangle you drew.
- `background = "layer"` uses the rectangle itself as the widget's background.
- `size = "fit"` sizes the text to fill its rectangle.
- `radius = 24` sets a module's corner radius (`0` for square corners).
- Under `[mod2]` (login), `padding = no` removes the padding so the fields stretch to fill the
  layer edge to edge; `padding = yes` keeps it.
- Under `[mod2]`, `dropdown = yes` lets you pick the username from a list of the computer's
  users instead of typing it. The default user (`default_user`, or whoever logged in last) is
  picked when the screen appears.
- Under `[mod3]`, `dropdown = yes` turns the power buttons into a single icon that opens a menu.
- Under `[mod5]`, `frame = circle` or `frame = square` sets the profile picture's shape.

## Tips

- **Two clocks?** Name a second layer `mod1:date` and give it a date format under
  `["mod1:date"]` in config.toml. Any `modN:something` name works for styled copies.
- **Don't want a widget?** Leave its layer out. With no `mod3` you get no power buttons.
  (Keep `mod2`, though, or nobody can log in.)
- **Groups work:** a layer group named `mod2` counts as one widget covering everything inside it.
- **Rectangles are measured by their pixels**, so drawing on a full-size layer is fine. The layer
  needs transparency (Layer → Transparency → Add Alpha Channel).
- **Different screen shape than your image?** Set `fit = "stretch"`, `"cover"` or `"contain"`
  under `[general]` in config.toml.
- **Profile picture (`mod5`)** shows the picture of whoever is typed or picked in the login box:
  the one you set in your desktop's settings (GNOME, KDE…), with Mugshot, or anything else that
  uses AccountsService. A `~/.face` file also works if your home folder is readable by others.
  Without a picture you get a plain person icon.
- **Custom fonts** must be installed system-wide (in `/usr/share/fonts`). The login screen
  can't see fonts in your home folder.

## All commands

```sh
gimplogin -t                  # preview in a window (Esc to quit)
gimplogin -t -f               # preview fullscreen
gimplogin -t --screenshot out.png
gimplogin -rc                 # recompile theme.xcf and update the login screen
gimplogin --init              # create the starter theme (won't overwrite yours)
gimplogin --help
```

## Something went wrong?

**The login screen won't start after a reboot.** Press **Ctrl+Alt+F2** to get a text login,
sign in, and run:

```sh
cd gimplogin
./install.sh --uninstall
```

This puts your old greetd settings back. To switch back to your old login screen:
`sudo systemctl disable greetd && sudo systemctl enable gdm` (or `sddm`, `lightdm`, …).

**My changes don't show up.** Run `gimplogin -rc` and read what it says. It warns about
problems such as a missing `mod2` layer.

**I already had another login screen.** The installer didn't replace it. To switch, run:

```sh
sudo systemctl disable <your login screen, e.g. sddm>
sudo systemctl enable greetd
```

## Where things live

```
~/.config/gimplogin/theme.xcf    your theme (edit in GIMP)
~/.config/gimplogin/config.toml  fonts, styling and options
/var/lib/gimplogin/              compiled theme the login screen reads
/etc/greetd/config.toml          greetd config (old one saved as config.toml.orig)
```

## How it works

1. `gimplogin -rc` runs GIMP in the background. GIMP hides the `mod*` layers, exports the rest
   as `background.png`, and exports each module layer by itself.
2. gimplogin measures each rectangle and its colour and writes `layout.json`.
3. At boot, greetd runs gimplogin inside [cage](https://github.com/cage-kiosk/cage), a tiny
   fullscreen Wayland compositor. gimplogin draws the background and places each widget in its
   rectangle, scaled to your screen.
4. Logging in goes through greetd, which handles passwords, sessions and starting your desktop.

## License

MIT, see [LICENSE](LICENSE).
