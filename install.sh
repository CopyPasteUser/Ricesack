#!/usr/bin/env bash
set -euo pipefail
dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
root="${CARGO_HOME:-$HOME/.cargo}"
mode="system"
[[ "${1:-}" == "--user" ]] && mode="user"
if [[ "$mode" == "user" ]]; then
    bindir="$HOME/.local/bin"
else
    bindir="/usr/local/bin"
fi
if [ -f "$dir/Cargo.toml" ]; then
    cargo build --manifest-path "$dir/Cargo.toml" --locked --release
    src="$dir/target/release/ricesack"
else
    src="$dir/ricesack"
fi
if [[ "$mode" == "user" || "${EUID:-$(id -u)}" -eq 0 ]]; then
    mkdir -p "$bindir"
    install -m755 "$src" "$bindir/ricesack"
else
    sudo install -m755 "$src" "$bindir/ricesack"
fi
if [[ "$mode" == "system" && -d "$root/bin" ]]; then
    ln -sf "$bindir/ricesack" "$root/bin/ricesack"
fi
data="${XDG_DATA_HOME:-$HOME/.local/share}"
icons="$data/icons/hicolor"
mkdir -p "$data/applications" "$icons/scalable/apps"
sed "s|^Exec=ricesack|Exec=$bindir/ricesack|" "$dir/packaging/ricesack.desktop" > "$data/applications/ricesack.desktop"
install -m644 "$dir/assets/icons/ricesack.svg" "$icons/scalable/apps/ricesack.svg"
for size in 16 24 32 48 64 128 256; do
    mkdir -p "$icons/${size}x${size}/apps"
    install -m644 "$dir/assets/icons/ricesack-$size.png" "$icons/${size}x${size}/apps/ricesack.png"
done
command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$icons" || true
echo "Installed RiceSack to $bindir/ricesack"
