#!/bin/sh
# Gives the logged-in user access to the Perixx PERIMICE-822 (dongle and Bluetooth) and to
# /dev/uinput. Not needed with the RPM, which ships the rule. Usage: sudo ./setup.sh
# (the app's "Set Up…" button runs this through pkexec and passes the rule as $1).
set -e
rules=${1:-$(cat "$(dirname "$0")/data/70-perimice-ball-scroll.rules")}
printf '%s\n' "$rules" > /etc/udev/rules.d/70-perimice-ball-scroll.rules
rm -f /etc/udev/rules.d/70-perixx.rules /etc/udev/rules.d/70-perixx-scroll.rules # older names
udevadm control --reload
udevadm trigger --action=add --subsystem-match=input --subsystem-match=misc --subsystem-match=hidraw
udevadm settle
