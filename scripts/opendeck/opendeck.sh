# shellcheck shell=bash
# Stream Deck plugins and profiles. Sourced by dot.

PLUGIN_ROOT="${PLUGIN_ROOT:-$HOME/.config/opendeck/plugins}"

build_plugin() {
  local name="$1" crate binary destination target
  case "$name" in clip|limusic|macro) ;; *) die "unknown plugin: ${name:-none}" ;; esac
  crate="$REPO/crates/oa-$name"
  binary="oa$name"
  destination="$PLUGIN_ROOT/com.github.justmangoou.$binary.sdPlugin"
  target="$(rustc -vV | sed -n 's/^host: //p')"
  [[ -n "$target" ]] || die 'could not read the Rust host target.'

  [[ ! -d "$crate/pi" ]] || (cd "$crate/pi" && deno task build)
  mkdir -p -- "$PLUGIN_ROOT"
  rm -rf -- "$destination"
  cp -r -- "$crate/assets" "$destination"
  (cd "$REPO" && cargo build --release --target "$target" -p "$binary")
  cp -- "$REPO/target/$target/release/$binary" "$destination/$binary-$target"
}

cmd_build() {
  local name
  case "${1:-}" in
    all)
      cmd_check
      for name in macro limusic clip; do build_plugin "$name"; done
      ;;
    *) build_plugin "${1:-}" ;;
  esac
}

cmd_check() { (cd "$REPO" && deno task --recursive check); }

cmd_profiles() { python3 "$REPO/scripts/opendeck/sync.py" "$1"; }

# A new machine, from a clone to a working deck. Safe to run again.
cmd_setup() {
  paru -S --needed opendeck gpu-screen-recorder limusic-bin obs-studio deno base-devel openssl libxkbcommon libnotify xdg-utils
  command -v cargo >/dev/null || paru -S --needed rustup
  rustc -vV >/dev/null 2>&1 || rustup default stable
  # The Keys macro types through a virtual keyboard, which needs access to /dev/uinput.
  [[ -w /dev/uinput ]] || { echo 'KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"' | sudo tee /etc/udev/rules.d/60-oaplugins-uinput.rules >/dev/null && sudo modprobe uinput && sudo udevadm control --reload && sudo udevadm trigger --name-match=uinput; }
  (cd "$REPO" && deno install)
  cmd_build all
  cmd_profiles install
}
