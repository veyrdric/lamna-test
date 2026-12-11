#!/usr/bin/env bash
CACHE="$HOME/.cache/lamna-weather.json"
if [ -f "$CACHE" ] && [ $(( $(date +%s) - $(stat -c %Y "$CACHE") )) -lt 1800 ]; then
  cat "$CACHE"
  exit 0
fi
RAW="$(curl -fsS --max-time 3 'https://wttr.in/?format=%C|%t' 2>/dev/null || true)"
if [ -n "$RAW" ]; then
  COND="${RAW%%|*}"
  TEMP="${RAW##*|}"
  ICON="󰖐"
  case "${COND,,}" in
    *clear*|*sun*) ICON="󰖙" ;;
    *partly*) ICON="󰖕" ;;
    *rain*|*drizzle*|*shower*) ICON="󰖗" ;;
    *storm*|*thunder*) ICON="󰖓" ;;
    *snow*) ICON="󰖘" ;;
    *fog*|*mist*) ICON="󰖑" ;;
  esac
  OUT="$(printf '{"text":"%s","tooltip":"%s (%s)"}' "$ICON" "$COND" "$TEMP")"
  echo "$OUT" > "$CACHE"
  echo "$OUT"
else
  echo '{"text":"󰖐","tooltip":"Clima"}'
fi
