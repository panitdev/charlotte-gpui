#!/usr/bin/env bash
set -euo pipefail
# Linux X11 smoke test for the all-features debug gallery at 1x.
# Requires Fcitx5 with Hangul, xdotool, xclip, ImageMagick and Xvfb.
cd "$(dirname "$0")/.."
if [[ "${1:-}" != --child ]]; then
    scratch=$(mktemp -d /tmp/charlotte-fields.XXXXXXXX)
    mkdir -m 700 "$scratch/run" "$scratch/config"
    exec env -i PATH=/usr/bin:/bin LANG=C.UTF-8 HOME="$scratch" XDG_RUNTIME_DIR="$scratch/run" XDG_CONFIG_HOME="$scratch/config" XDG_SESSION_TYPE=x11 __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json XMODIFIERS=@im=fcitx LP_NUM_THREADS=2 xvfb-run -a -s "-screen 0 1280x960x24 -nolisten tcp" dbus-run-session -- bash scripts/check-ime.sh --child
fi
[[ "$HOME" == /tmp/charlotte-fields.* && -n "$DISPLAY" && -z "${WAYLAND_DISPLAY+x}" ]]
mkdir -p "$XDG_CONFIG_HOME/fcitx5"
cat >"$XDG_CONFIG_HOME/fcitx5/profile" <<'PROFILE'
[Groups/0]
Name=Default
Default Layout=us
DefaultIM=hangul

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[Groups/0/Items/1]
Name=hangul
Layout=

[GroupOrder]
0=Default
PROFILE
fcitx5 --disable=wayland,waylandim,ibusfrontend,notifications,notificationitem,clipboard >target/field-fcitx.log 2>&1 &
ime=$!
trap 'if [[ -n "${app:-}" ]]; then kill "$app" 2>/dev/null || true; fi; kill "$ime" 2>/dev/null || true' EXIT
sleep 0.8
target/debug/examples/gallery >target/field-gallery.log 2>&1 &
app=$!
id=$(timeout 12s xdotool search --sync --onlyvisible --pid "$app" --name "Charlotte Gallery" | head -1)
sleep 0.7
xdotool windowfocus "$id"
sleep 1
xdotool mousemove --window "$id" 115 319 click 1
sleep 0.4
xdotool key --delay 120 ctrl+space
sleep 0.4
fcitx5-remote -n
xdotool key --delay 140 g k s r m f space
sleep 0.6
xdotool key --delay 120 ctrl+space
sleep 0.4
xdotool key --delay 100 a b c
sleep 0.6
import -window "$id" target/field-ime.png
xdotool key --delay 120 ctrl+a ctrl+c
sleep 0.5
text=$(timeout 2s xclip -selection clipboard -out)
echo "Korean and ASCII clipboard: <$text>"
[[ "$text" == '한글 abc' ]]
xdotool mousemove --window "$id" 551 50 click 1
sleep 0.5
xdotool mousemove --window "$id" 430 600 click --repeat 32 --delay 50 5
sleep 0.6
import -window "$id" target/field-form.png
xdotool mousemove --window "$id" 120 444 click 1
sleep 0.4
xdotool key --delay 130 x z Left
sleep 0.3
xdotool mousemove --window "$id" 222 593 click 1
sleep 0.5
xdotool key --delay 120 ctrl+space
sleep 0.4
fcitx5-remote -n
xdotool key --delay 140 g k s r m f space
sleep 0.5
xdotool key --delay 120 ctrl+space
sleep 0.4
xdotool key --delay 120 a b c
sleep 0.5
import -window "$id" target/field-insert.png
xdotool key --delay 120 ctrl+a ctrl+c
sleep 0.5
text=$(timeout 2s xclip -selection clipboard -out)
echo "Insertion clipboard: <$text>"
[[ "$text" == 'xCharlotte한글 abcz' ]]
