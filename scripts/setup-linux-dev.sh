#!/usr/bin/env bash
# Opifex Linux build-host setup.
#
# npm install and cargo cannot tell you that a system library is missing. The app
# crate links WebKitGTK, GTK 3, libsoup 3 and OpenSSL through -sys crates, so a
# missing package stops the build inside webkit2gtk-sys with a pkg-config error,
# and tauri-build refuses a bundled icon that is not an RGBA PNG. This script
# checks both in one pass, names what is missing and prints the command that
# installs it, so a clean machine can get to `cargo test` from the README.
#
#   scripts/setup-linux-dev.sh             check; exit 1 if anything is missing
#   scripts/setup-linux-dev.sh --install   install the packages, then re-check
#   scripts/setup-linux-dev.sh --help
#
# No root, no sudo? Do not assemble a sysroot by hand. Run the same list in a
# container, which also reproduces the Rust gates on a machine that cannot
# install anything:
#
#   docker run --rm -it -v "$PWD:/src" -w /src debian:12 bash -c '
#     apt-get update && apt-get install -y --no-install-recommends \
#       libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libssl-dev libxdo-dev \
#       librsvg2-dev libayatana-appindicator3-dev build-essential pkg-config file \
#       curl wget python3 nodejs npm &&
#     npm install && cargo test'

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ICON_DIR="$ROOT_DIR/src-tauri/icons"
TAURI_DOCS="https://v2.tauri.app/start/prerequisites/#linux"

MODE=check

usage() {
  cat <<'EOF'
Usage: scripts/setup-linux-dev.sh [--install]

  (no option)  check the Linux build prerequisites; exit 1 if any is missing
  --install    install the packages with the detected package manager
  --help       show this text
EOF
}

for arg in "$@"; do
  case "$arg" in
    --install) MODE=install ;;
    --help|-h) usage; exit 0 ;;
    *) printf 'setup-linux-dev: unknown option %s\n\n' "$arg" >&2; usage >&2; exit 2 ;;
  esac
done

if [ "$(uname -s)" != "Linux" ]; then
  printf 'setup-linux-dev: this prepares a Linux build host; this one is %s.\n' "$(uname -s)"
  printf 'Elsewhere no system packages are needed: npm install, then cargo build.\n'
  exit 1
fi

PROBLEMS=0
ok()   { printf '  ok       %s\n' "$*"; }
miss() { printf '  MISSING  %s\n' "$*"; PROBLEMS=$((PROBLEMS + 1)); }
section() { printf '\n%s\n' "$*"; }

# Package lists are the ones Tauri documents for each distribution, plus the
# Python that the QA plan's catalogue fixture needs.
APT_PACKAGES=(
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev
  libssl-dev libxdo-dev librsvg2-dev libayatana-appindicator3-dev
  build-essential pkg-config file curl wget python3
)
DNF_PACKAGES=(
  webkit2gtk4.1-devel openssl-devel libxdo-devel libappindicator-gtk3-devel
  librsvg2-devel pkgconf-pkg-config file curl wget python3
)
PACMAN_PACKAGES=(
  webkit2gtk-4.1 base-devel openssl appmenu-gtk-module libappindicator-gtk3
  librsvg xdotool file curl wget python
)

PM=""
if command -v apt-get >/dev/null 2>&1; then PM=apt
elif command -v dnf >/dev/null 2>&1; then PM=dnf
elif command -v pacman >/dev/null 2>&1; then PM=pacman
fi

case "$PM" in
  apt) PM_INSTALL=(apt-get install -y "${APT_PACKAGES[@]}") ;;
  dnf) PM_INSTALL=(dnf install -y "${DNF_PACKAGES[@]}") ;;
  pacman) PM_INSTALL=(pacman -S --needed --noconfirm "${PACMAN_PACKAGES[@]}") ;;
  *) PM_INSTALL=() ;;
esac

install_command() {
  case "$PM" in
    apt) printf 'sudo apt-get update && sudo apt-get install -y %s\n' "${APT_PACKAGES[*]}" ;;
    dnf) printf "sudo dnf group install -y 'c-development' && sudo dnf install -y %s\n" "${DNF_PACKAGES[*]}" ;;
    pacman) printf 'sudo pacman -S --needed %s\n' "${PACMAN_PACKAGES[*]}" ;;
    *) printf 'see %s for your distribution\n' "$TAURI_DOCS" ;;
  esac
}

run_root() {
  if [ "$(id -u)" -eq 0 ]; then
    "$@"
  elif command -v sudo >/dev/null 2>&1; then
    sudo "$@"
  else
    printf 'setup-linux-dev: no sudo, so run this yourself:\n  %s\n' "$*" >&2
    return 1
  fi
}

HOST_NAME=Linux
if [ -r /etc/os-release ]; then
  HOST_NAME="$(. /etc/os-release && printf '%s' "${PRETTY_NAME:-Linux}")"
fi

printf 'Opifex Linux build prerequisites\n'
printf '  host     %s\n' "$HOST_NAME"
printf '  manager  %s\n' "${PM:-none detected}"

section 'system libraries (found through pkg-config)'
if ! command -v pkg-config >/dev/null 2>&1; then
  miss 'pkg-config (nothing below can be found without it)'
else
  for module in webkit2gtk-4.1 javascriptcoregtk-4.1 gtk+-3.0 libsoup-3.0 openssl glib-2.0; do
    if version="$(pkg-config --modversion "$module" 2>/dev/null)"; then
      ok "$module $version"
    else
      miss "$module"
    fi
  done
fi

if [ -f /usr/include/xdo.h ]; then
  ok 'xdo.h (libxdo)'
else
  miss 'xdo.h (libxdo-dev, libxdo-devel or xdotool package)'
fi

section 'toolchain'
for tool in rustc cargo node npm; do
  if command -v "$tool" >/dev/null 2>&1; then
    if line="$("$tool" --version 2>/dev/null | head -n 1)" && [ -n "$line" ]; then
      ok "$tool ${line#"$tool "}"
    else
      ok "$tool (present, no version reported)"
    fi
  else
    miss "$tool"
  fi
done

if command -v python3 >/dev/null 2>&1; then
  if line="$(python3 --version 2>&1 | head -n 1)" && [ -n "$line" ]; then
    ok "python3 ${line#Python }"
  else
    ok 'python3 (present, no version reported)'
  fi
else
  miss 'python3 (QA plan Appendix A serves the catalogue fixture with python3 -m http.server)'
fi

section 'icons (tauri-build embeds them and requires RGBA PNGs)'
if ! command -v file >/dev/null 2>&1; then
  miss 'file (needed to read the icon colour type)'
else
  for png in 32x32.png 128x128.png 128x128@2x.png; do
    if [ ! -f "$ICON_DIR/$png" ]; then
      miss "src-tauri/icons/$png (absent)"
    elif file -b "$ICON_DIR/$png" | grep -qi 'RGBA'; then
      ok "src-tauri/icons/$png"
    else
      miss "src-tauri/icons/$png is not RGBA (rewrite it with npm run generate-icons, or give opifex_icon.png an alpha channel)"
    fi
  done
fi

if [ "$MODE" = install ]; then
  if [ -z "$PM" ]; then
    printf '\nNo supported package manager found.\n'
    printf 'Install the packages listed at %s, then re-run this script.\n' "$TAURI_DOCS"
    exit 1
  fi
  printf '\nInstalling with %s...\n' "$PM"
  case "$PM" in
    apt) run_root apt-get update ;;
    dnf) run_root dnf group install -y 'c-development' ;;
  esac
  run_root "${PM_INSTALL[@]}"
  printf '\nRe-checking...\n'
  exec bash "$ROOT_DIR/scripts/setup-linux-dev.sh"
fi

printf '\n'
if [ "$PROBLEMS" -eq 0 ]; then
  printf 'All prerequisites present. Next:\n'
  printf '  npm install && npm run build && npx vitest run && cargo test\n'
  exit 0
fi

printf '%d prerequisite(s) missing. Install them with:\n  %s\n' "$PROBLEMS" "$(install_command)"
printf 'or re-run: scripts/setup-linux-dev.sh --install\n'
exit 1
