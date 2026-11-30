#!/bin/sh
# Builds and installs for the current user from source (no root). Fedora users can use the RPM instead.
set -e
cd "$(dirname "$0")"
cargo build --release
install -Dm755 target/release/perimice-ball-scroll ~/.local/bin/perimice-ball-scroll
install -Dm644 data/io.github.cyyth.PerimiceBallScroll.svg ~/.local/share/icons/hicolor/scalable/apps/io.github.cyyth.PerimiceBallScroll.svg
mkdir -p ~/.local/share/applications
sed "s|^Exec=.*|Exec=$HOME/.local/bin/perimice-ball-scroll|" data/io.github.cyyth.PerimiceBallScroll.desktop > ~/.local/share/applications/io.github.cyyth.PerimiceBallScroll.desktop
echo "Installed. Run 'sudo ./setup.sh' once for mouse access, then launch PeriMice Ball Scroll from the app grid."
