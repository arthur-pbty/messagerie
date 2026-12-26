#!/bin/sh
# Lance une commande dans un bureau à part, sans écran. Elle ne voit ni les dossiers, ni le
# trousseau, ni les programmes ouverts de la personne. Tout disparaît avec elle.
#   linux/run.sh [LARGEURxHAUTEUR] commande…
set -eu

if [ "${1:-}" != --inside ]; then
    size=1000x700
    case "${1:-}" in [0-9]*x[0-9]*) size=$1; shift ;; esac
    home=$(mktemp -d)
    trap 'rm -rf "$home"' EXIT
    mkdir -m 700 "$home/run"
    env -i PATH=/usr/bin:/bin LANG=C.UTF-8 TZ="${TZ:-Europe/Paris}" HOME="$home" \
        XDG_RUNTIME_DIR="$home/run" SIZE="$size" MESSAGERIE_SERVER="${MESSAGERIE_SERVER:-}" \
        GSK_RENDERER=cairo GDK_DEBUG=no-portals ADW_DISABLE_PORTAL=1 WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
        dbus-run-session -- sh -c 'DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS exec "$0" "$@"' "$0" --inside "$@"
    exit
fi
shift

# Celui du système passerait par systemd, absent ici.
AT_SPI_BUS_ADDRESS="unix:path=$HOME/run/speech"
export AT_SPI_BUS_ADDRESS
dbus-daemon --config-file=/usr/share/defaults/at-spi2/accessibility.conf --nofork \
    --address="$AT_SPI_BUS_ADDRESS" >/dev/null 2>&1 &
speech=$!
printf essai | gnome-keyring-daemon --unlock --components=secrets >/dev/null 2>&1
cat >"$HOME/sway" <<EOF
output HEADLESS-1 resolution $SIZE
default_border none
exec sh -c 'echo "WAYLAND_DISPLAY=\$WAYLAND_DISPLAY SWAYSOCK=\$SWAYSOCK" >"$HOME/display.new"; mv "$HOME/display.new" "$HOME/display"'
EOF
sway -c "$HOME/sway" >"$HOME/sway.log" 2>&1 &
sway=$!
trap 'kill "$sway" "$speech" ${keyboard:-} 2>/dev/null || true; wait 2>/dev/null || true' EXIT
tries=0
until [ -s "$HOME/display" ] && [ -S "$HOME/run/speech" ]; do
    tries=$((tries + 1))
    [ "$tries" -lt 200 ] || { cat "$HOME/sway.log" >&2; exit 1; }
    sleep 0.05
done
# Un clavier branché, qui n'écrit rien : sans lui, aucune fenêtre n'est jamais active.
env $(cat "$HOME/display") wtype -s 3600000 &
keyboard=$!
env $(cat "$HOME/display") "$@"
