#!/usr/bin/env bash
set -euo pipefail
export STARSHIP_CONFIG="$HOME/.config/lamna/starship/starship.toml"
FOOT_CONF="$HOME/.config/lamna/foot/foot.ini"
KITTY_CONF="$HOME/.config/lamna/kitty/kitty.conf"

APP_ID=""
if [ "${1:-}" = "--tui" ]; then
  APP_ID="lamna-tui"
  shift
elif [ "${1:-}" = "--popup" ]; then
  APP_ID="lamna-popup"
  shift
fi

if command -v footclient >/dev/null 2>&1; then
  if ! pgrep -x foot >/dev/null 2>&1; then
    nohup foot --server -c "$FOOT_CONF" </dev/null >/dev/null 2>&1 &
    disown
    sleep 0.15
  fi
  if [ -n "$APP_ID" ]; then
    exec footclient --app-id="$APP_ID" "$@"
  else
    exec footclient "$@"
  fi
else
  if [ -n "$APP_ID" ]; then
    exec kitty --single-instance --class "$APP_ID" --config "$KITTY_CONF" "$@"
  else
    exec kitty --single-instance --config "$KITTY_CONF" "$@"
  fi
fi
