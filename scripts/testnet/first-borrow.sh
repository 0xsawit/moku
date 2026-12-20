#!/usr/bin/env bash
# The Dec 20 milestone: alice locks 1,000 tTBILL and borrows tUSDC on testnet.
#
# usage: scripts/testnet/first-borrow.sh [borrow_amount]   (default 650 tUSDC)
#
# 650 fits whether the US market is open (limit ~700 at 70% LTV) or closed
# (NAV - 2% haircut: limit ~686).

source "$(dirname "$0")/lib.sh"
lock_testnet

AMOUNT=${1:-650}
MARKET=$(dep market)
ORACLE=$(dep oracle)
ALICE=$(addr moku-alice)

log "Oracle: USDC/USD median and tTBILL in USDC"
view "$ORACLE" price_detail --asset '{"Other":"USDC"}'
view "$ORACLE" price_detail --asset "{\"Stellar\":\"$(dep ttbill)\"}"

log "Alice deposits 1,000 tTBILL as collateral"
invoke moku-alice "$MARKET" deposit_collateral --from "$ALICE" --amount "$(tok 1000)" >/dev/null

log "Alice borrows $AMOUNT tUSDC"
invoke moku-alice "$MARKET" borrow --borrower "$ALICE" --amount "$(tok "$AMOUNT")" >/dev/null

log "account(alice)"
view "$MARKET" account --who "$ALICE"
log "tUSDC balance of alice"
view "$(dep tusdc)" balance --id "$ALICE"
log "market rates (borrow APR bps, supply APR bps)"
view "$MARKET" rates
