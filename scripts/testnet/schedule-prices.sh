#!/usr/bin/env bash
# Runs publish-prices.sh every 6 h on this machine with a systemd user timer,
# so the tTBILL price stays fresh (limit: 26 h while the US market is open).
# The signing keys stay in ~/.config/stellar; nothing is stored on GitHub.
#
# A run missed while the machine was off or asleep starts once it is back and
# the user is logged in. A failed run is retried every 5 min, up to 5 times.
# The timer removes itself after the end date (default 2027-01-31).
# Run install again after moving the checkout or changing the Node version.
#
# usage: scripts/testnet/schedule-prices.sh install [YYYY-MM-DD] | status | remove

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
UNITS="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
NAME=moku-prices

remove_units() {
  systemctl --user disable --now "$NAME.timer"
  rm -f "$UNITS/$NAME.service" "$UNITS/$NAME.timer"
  systemctl --user daemon-reload
}

case ${1:-} in
install)
  UNTIL=$(date -d "${2:-2027-01-31}" +%F)
  STELLAR_DIR=$(dirname "$(command -v stellar)")
  NODE_DIR=$(dirname "$(command -v node)")
  mkdir -p "$UNITS"
  cat >"$UNITS/$NAME.service" <<EOF
[Unit]
Description=Moku: refresh the tTBILL price on Stellar testnet
StartLimitIntervalSec=1h
StartLimitBurst=6

[Service]
Type=oneshot
Environment="PATH=$STELLAR_DIR:$NODE_DIR:/usr/local/bin:/usr/bin:/bin"
ExecStart=/usr/bin/env bash "$ROOT/scripts/testnet/schedule-prices.sh" run $UNTIL
TimeoutStartSec=30min
Restart=on-failure
RestartSec=5min
EOF
  cat >"$UNITS/$NAME.timer" <<EOF
[Unit]
Description=Moku: refresh the tTBILL price every 6 h

[Timer]
OnCalendar=*-*-* 00/6:15:00
Persistent=true

[Install]
WantedBy=timers.target
EOF
  systemctl --user daemon-reload
  systemctl --user enable --now "$NAME.timer"
  systemctl --user list-timers "$NAME.timer" --no-pager
  ;;
run) # called by the service
  if [[ $(date +%F) > $2 ]]; then
    echo "end date $2 has passed, removing the timer"
    remove_units
  else
    exec "$ROOT/scripts/testnet/publish-prices.sh"
  fi
  ;;
status)
  systemctl --user list-timers "$NAME.timer" --no-pager
  journalctl --user -u "$NAME.service" -n 20 --no-pager
  ;;
remove) remove_units ;;
*)
  echo "usage: $0 install [YYYY-MM-DD] | status | remove" >&2
  exit 1
  ;;
esac
