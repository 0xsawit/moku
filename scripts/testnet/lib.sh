#!/usr/bin/env bash
# Shared helpers for the testnet scripts. Sourced, not run.
#
# Every key and contract alias is prefixed with "moku-" and lives in the
# Stellar CLI config (~/.config/stellar), so the scripts can be re-run.

set -euo pipefail

export STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DEPLOYMENTS="$ROOT/deployments/$STELLAR_NETWORK.json"
TX_LOG="$ROOT/deployments/$STELLAR_NETWORK-txs.log"
WASM_DIR="$ROOT/target/wasm32v1-none/release"

# 7-decimal amounts: tok 1000 -> 10000000000
tok() { echo "$(($1 * 10000000))"; }

# Prices are 14 decimals: 1.00 -> 100000000000000
PRICE_ONE=100000000000000

log() { printf '\n\033[1m== %s\033[0m\n' "$*" >&2; }

# Creates and funds a key once (Friendbot on testnet).
ensure_key() {
  local name=$1
  if ! stellar keys address "$name" >/dev/null 2>&1; then
    stellar keys generate "$name" --fund >/dev/null
  fi
  stellar keys address "$name"
}

addr() { stellar keys address "$1"; }

# Runs a command that sends a transaction, records its tx hash.
# usage: send <label> stellar ...
send() {
  local label=$1
  shift
  local out err
  err=$(mktemp)
  if ! out=$("$@" 2>"$err"); then
    cat "$err" >&2
    rm -f "$err"
    return 1
  fi
  local hash
  hash=$(grep -oE 'tx/[0-9a-f]{64}' "$err" | tail -1 | cut -d/ -f2 || true)
  if [ -z "$hash" ]; then
    hash=$(grep -oE '[0-9a-f]{64}' "$err" | tail -1 || true)
  fi
  rm -f "$err"
  mkdir -p "$(dirname "$TX_LOG")"
  echo "$(date -u +%FT%TZ) $label ${hash:-?}" >>"$TX_LOG"
  [ -n "$hash" ] && echo "   $label: https://stellar.expert/explorer/$STELLAR_NETWORK/tx/$hash" >&2
  [ -n "$out" ] && echo "$out"
  return 0
}

# invoke <source-key> <contract> <fn> [args...]
invoke() {
  local source=$1 id=$2 fn=$3
  shift 3
  send "$fn" stellar contract invoke --source-account "$source" --id "$id" -- "$fn" "$@"
}

# read-only call, no transaction
view() {
  local id=$1 fn=$2
  shift 2
  stellar contract invoke --source-account moku-admin --id "$id" --send=no -- "$fn" "$@" 2>/dev/null
}

# Value from deployments/<network>.json, e.g. dep market
dep() {
  node -e "console.log(require('$DEPLOYMENTS')['$1'])"
}

# Ledger time can trail the wall clock by a few seconds; publish slightly in the past.
now_ts() { echo "$(($(date -u +%s) - 30))"; }

# One testnet run at a time: the scheduled price refresh must not reset the NAV
# or use the same keys in the middle of a demo. Waits up to 20 min for the
# other run. Held until the script exits; scripts it calls inherit it.
lock_testnet() {
  if [ -n "${MOKU_LOCK_HELD:-}" ] || ! command -v flock >/dev/null; then return 0; fi
  exec 9>"$ROOT/deployments/.$STELLAR_NETWORK.local.lock"
  if ! flock -w 1200 9; then
    echo "another Moku testnet script is still running" >&2
    return 1
  fi
  export MOKU_LOCK_HELD=1
}
