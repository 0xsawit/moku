#!/usr/bin/env bash
# Pushes the tTBILL NAV (issuer) and the two mock publisher prices.
# Run at least every 26 h, or the tTBILL price goes stale while the market
# is open (96 h while closed). schedule-prices.sh runs it every 6 h.
#
# usage: scripts/testnet/publish-prices.sh [nav]   (default 1.00 USD)

source "$(dirname "$0")/lib.sh"
lock_testnet

NAV=${1:-$PRICE_ONE}
ORACLE=$(dep oracle)
ASSET="{\"Stellar\":\"$(dep ttbill)\"}"
TS=$(now_ts)

log "Publishing tTBILL NAV $NAV (14 dp) at $TS"
invoke moku-issuer "$ORACLE" publish --publisher "$(addr moku-issuer)" --asset "$ASSET" \
  --source_id 1 --price "$NAV" --timestamp "$TS" >/dev/null
invoke moku-pub-a "$ORACLE" publish --publisher "$(addr moku-pub-a)" --asset "$ASSET" \
  --source_id 2 --price "$NAV" --timestamp "$TS" >/dev/null
invoke moku-pub-b "$ORACLE" publish --publisher "$(addr moku-pub-b)" --asset "$ASSET" \
  --source_id 3 --price "$NAV" --timestamp "$TS" >/dev/null

log "tTBILL price in USDC (safe_price)"
view "$ORACLE" safe_price --asset "$ASSET"
