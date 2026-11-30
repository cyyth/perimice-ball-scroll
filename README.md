# PeriMice Ball Scroll

Scroll with the trackball of a Perixx PERIMICE-822 on Linux (GNOME). Hold (or toggle) a
button and trackball motion becomes scrolling. Lives in the top bar; works over the
2.4 GHz dongle and Bluetooth.

## Setup

1. The DPI button isn't visible to the computer, so remap it in the
   [Perixx web configurator](https://configure.perixx.com/) (Chrome) to **Play/Pause**,
   or pick another key and choose it in the app's settings.
2. Install the RPM from [Releases](../../releases) (any Fedora, x86_64):
   `sudo dnf install ./perimice-ball-scroll-*.x86_64.rpm`
3. Launch **PeriMice Ball Scroll**. The top bar circle fills in while scroll mode is on.

GNOME needs the AppIndicator extension for the top bar icon (enabled by default on Fedora).

## Settings

Speed, acceleration, direction (vertical / horizontal / both), reverse scrolling, the
trigger button, hold-to-scroll or press-to-toggle, connection (auto / dongle / Bluetooth),
and start at login.

## From source

Needs `cargo gtk4-devel libadwaita-devel`. Run `./install.sh`, then `sudo ./setup.sh` once
for access to the mouse (or click **Set Up…** in the app).

## Releasing

Bump `version` in `Cargo.toml`, then push a matching tag (`v0.1.0`). CI builds the RPM on
the oldest supported Fedora and attaches it to a GitHub release.
