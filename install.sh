#!/bin/sh
# gimplogin installer
#
#   ./install.sh              install deps, build, install, and turn on greetd
#                             (only if no other login screen is active)
#   ./install.sh --uninstall  remove gimplogin and put back your old greetd config
#
# Run it as your normal user (not with sudo); it asks for your password when needed.
set -eu
cd "$(dirname "$0")"

say()  { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m==>\033[0m %s\n' "$*"; }
die()  { printf '\033[1;31m==>\033[0m %s\n' "$*" >&2; exit 1; }

[ "$(id -u)" -ne 0 ] || die "Run this as your normal user, not root/sudo. It will ask for sudo when needed."
command -v sudo >/dev/null || die "sudo is required."
ME="$(id -un)"

# ---------------------------------------------------------------- uninstall
if [ "${1:-}" = "--uninstall" ]; then
    say "Removing gimplogin"
    systemctl --user disable --now gimplogin-recompile.path 2>/dev/null || true
    rm -f "$HOME/.config/systemd/user/gimplogin-recompile.path" \
          "$HOME/.config/systemd/user/gimplogin-recompile.service"
    sudo rm -f /usr/local/bin/gimplogin
    sudo rm -rf /var/lib/gimplogin /var/cache/gimplogin
    if [ -f /etc/greetd/config.toml.orig ]; then
        sudo mv /etc/greetd/config.toml.orig /etc/greetd/config.toml
        say "Restored your previous /etc/greetd/config.toml"
    elif grep -q gimplogin /etc/greetd/config.toml 2>/dev/null; then
        # no backup: fall back to greetd's built-in text greeter so login still works
        sudo sed -i 's|^command = .*|command = "agreety --cmd /bin/sh"|' /etc/greetd/config.toml
        say "Set greetd back to its plain text greeter (agreety)"
    fi
    say "Done. Your theme is still in ~/.config/gimplogin (delete it if you like)."
    warn "greetd is still enabled. To go back to another login screen:"
    echo "    sudo systemctl disable greetd && sudo systemctl enable <sddm|gdm|lightdm|...>"
    exit 0
fi

# ---------------------------------------------------------------- 1. dependencies
say "Installing dependencies"
if command -v pacman >/dev/null; then
    sudo pacman -S --needed --noconfirm greetd cage gimp gtk4 pkgconf base-devel
    command -v cargo >/dev/null || sudo pacman -S --needed --noconfirm rust
elif command -v apt-get >/dev/null; then
    sudo apt-get update
    sudo apt-get install -y greetd cage gimp libgtk-4-dev pkg-config build-essential
    command -v cargo >/dev/null || sudo apt-get install -y cargo
elif command -v dnf >/dev/null; then
    sudo dnf install -y greetd cage gimp gtk4-devel pkgconf-pkg-config gcc
    command -v cargo >/dev/null || sudo dnf install -y cargo
elif command -v zypper >/dev/null; then
    sudo zypper --non-interactive install greetd cage gimp gtk4-devel pkg-config gcc
    command -v cargo >/dev/null || sudo zypper --non-interactive install cargo
else
    warn "Unknown package manager. Please install these yourself, then re-run:"
    warn "  greetd, cage, gimp (3.x), gtk4 (dev headers), pkg-config, a C compiler, rust/cargo"
fi

for bin in greetd cage cargo pkg-config; do
    command -v "$bin" >/dev/null || die "'$bin' is still missing. Install it and run ./install.sh again."
done
GIMP_BIN="$(command -v gimp-console || command -v gimp || true)"
[ -n "$GIMP_BIN" ] || die "GIMP is still missing. Install GIMP 3 and run ./install.sh again."
case "$("$GIMP_BIN" --version 2>/dev/null)" in
    *" 2."*) die "gimplogin needs GIMP 3 or newer, you have: $("$GIMP_BIN" --version)" ;;
esac
# File::try_lock needs Rust 1.89+
rust_minor="$(rustc --version | sed -E 's/^rustc 1\.([0-9]+).*/\1/')"
if [ "$rust_minor" -lt 89 ] 2>/dev/null; then
    die "Rust is too old ($(rustc --version)). Install a newer one with https://rustup.rs and re-run."
fi

# The user greetd runs the greeter as differs between distros.
GREETER=""
if [ -f /etc/greetd/config.toml ]; then
    GREETER="$(sed -nE 's/^[[:space:]]*user[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' /etc/greetd/config.toml | head -n1)"
fi
if [ -z "$GREETER" ] || ! getent passwd "$GREETER" >/dev/null; then
    GREETER=""
    for u in greeter _greetd greetd; do
        getent passwd "$u" >/dev/null && { GREETER="$u"; break; }
    done
fi
[ -n "$GREETER" ] || die "Couldn't find greetd's greeter user. Is greetd installed correctly?"

# ---------------------------------------------------------------- 2. build + install
say "Building gimplogin (takes a minute the first time)"
cargo build --release
sudo install -Dm755 target/release/gimplogin /usr/local/bin/gimplogin

# compiled theme: written by you, read by the greeter
sudo install -d -o "$ME" -m 755 /var/lib/gimplogin
# where the greeter remembers the last user/session
sudo install -d -o "$GREETER" -m 755 /var/cache/gimplogin

# ---------------------------------------------------------------- 3. theme
if [ ! -f "$HOME/.config/gimplogin/theme.xcf" ]; then
    say "Creating a starter theme in ~/.config/gimplogin"
    gimplogin --init
fi
say "Compiling your theme with GIMP"
gimplogin --recompile

# ---------------------------------------------------------------- 4. greetd config
say "Configuring greetd to use gimplogin (greeter user: $GREETER)"
if [ -f /etc/greetd/config.toml ] && [ ! -f /etc/greetd/config.toml.orig ]; then
    sudo cp /etc/greetd/config.toml /etc/greetd/config.toml.orig
fi
sudo install -d -m 755 /etc/greetd
sed "s/^user = .*/user = \"$GREETER\"/" extra/greetd-config.toml \
    | sudo tee /etc/greetd/config.toml >/dev/null

# ---------------------------------------------------------------- 5. auto-recompile
mkdir -p "$HOME/.config/systemd/user"
cp extra/gimplogin-recompile.path extra/gimplogin-recompile.service "$HOME/.config/systemd/user/"
systemctl --user daemon-reload 2>/dev/null || true
systemctl --user enable --now gimplogin-recompile.path 2>/dev/null \
    && say "Auto-recompile is on: saving theme.xcf or config.toml updates the login screen" \
    || warn "Couldn't turn on auto-recompile; run 'gimplogin -rc' after editing your theme."

# ---------------------------------------------------------------- 6. enable greetd
current_dm=""
if [ -L /etc/systemd/system/display-manager.service ]; then
    current_dm="$(basename "$(readlink /etc/systemd/system/display-manager.service)" .service)"
fi

echo
case "$current_dm" in
    greetd)
        sudo systemctl enable greetd >/dev/null 2>&1 || true
        say "All done! greetd was already your login screen; it now shows gimplogin."
        ;;
    "")
        sudo systemctl enable greetd
        say "All done! greetd + gimplogin is now your login screen."
        ;;
    *)
        warn "gimplogin is installed, but '$current_dm' is still your login screen."
        warn "I didn't touch it. To switch to gimplogin, run:"
        echo "    sudo systemctl disable $current_dm"
        echo "    sudo systemctl enable greetd"
        ;;
esac
cat <<MSG

Next steps:
  gimplogin -t        preview your login screen in a window (Esc to quit)
  gimp ~/.config/gimplogin/theme.xcf     edit the theme

Reboot to see it for real. If anything goes wrong, press Ctrl+Alt+F2 for a
text login and run:  ./install.sh --uninstall
MSG
