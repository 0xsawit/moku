#!/usr/bin/env bash
# The three Moku demo scenarios on Stellar testnet (PRD "Demo scenarios"):
#
#   A. Approved liquidation: NAV drops, HF < 1, a keeper starts the Dutch
#      auction, a non-approved bidder is refused, the approved liquidator
#      wins and HF is back above 1.
#   B. No bidder: the window ends, the collateral goes to the issuer's
#      redemption queue, the issuer settles in tUSDC and the debt is repaid.
#   C. Freeze and clawback: the issuer freezes the borrower (borrow refused),
#      claws back the collateral, reconcile repays the debt from the issuer
#      bond.
#
# Every transaction is printed with its stellar.expert link and logged in
# deployments/testnet-txs.log. If this machine has no keys for
# deployments/testnet.json (a fresh clone), a fresh Moku is deployed first.
#
# usage: npm run demo            all three (~7 min)
#        npm run demo -- a       one scenario (a, b or c)

source "$(dirname "$0")/../testnet/lib.sh"
source "$(dirname "$0")/lib.sh"

set -E # the ERR trap also fires inside functions
trap 'printf "\n\033[31mdemo stopped at %s line %s\033[0m\n" "${BASH_SOURCE[0]##*/}" "$LINENO" >&2' ERR

WHICH=${1:-all}
case $WHICH in all | a | b | c) ;; *)
  echo "usage: npm run demo [-- a|b|c]" >&2
  exit 1
  ;;
esac
lock_testnet
STARTED=$(date -u +%s)

# ------------------------------------------------------------------ deployment

have_deployment() {
  [ -f "$DEPLOYMENTS" ] &&
    stellar keys address moku-admin >/dev/null 2>&1 &&
    [ "$(addr moku-admin)" = "$(dep admin)" ] &&
    [ "$(dep liquidator)" != "undefined" ]
}

if ! have_deployment; then
  log "No local keys for deployments/$STELLAR_NETWORK.json: deploying a fresh Moku first"
  "$ROOT/scripts/testnet/deploy.sh" >/dev/null
fi

MARKET=$(dep market)
ORACLE=$(dep oracle)
REGISTRY=$(dep registry)
QUEUE=$(dep queue)
TBILL=$(dep ttbill)
TUSDC=$(dep tusdc)
KEEPER=$(addr moku-admin) # anyone can be the keeper; the admin key pays the fees

# Borrowers each scenario needs. With all three, the loans are opened in one
# NAV round and carol's auction (B) starts during A, so B's 120 s window runs
# while A waits for its bid.
case $WHICH in
a) BORROWERS="alice" ;;
b) BORROWERS="carol" ;;
c) BORROWERS="dave" ;;
all) BORROWERS="alice carol dave" ;;
esac
NAV_IS_LOW=0
B_AUCTION=""

nav_low() {
  if [ "$NAV_IS_LOW" = 0 ]; then
    set_nav "$NAV_LOW"
    NAV_IS_LOW=1
  fi
}

# open_loan <name>: a clean position with 1,000 tTBILL and 650 tUSDC of debt.
open_loan() {
  local name=$1 who
  who=$(addr "moku-$name")
  reset_borrower "$name"
  top_up_tbill "$name" 1000
  invoke "moku-$name" "$MARKET" deposit_collateral --from "$who" --amount "$(tok 1000)" >/dev/null
  invoke "moku-$name" "$MARKET" borrow --borrower "$who" --amount "$(tok 650)" >/dev/null
  show_account "$name"
}

log "Setup"
detail=$(view "$ORACLE" price_detail --asset '{"Other":"USDC"}')
if [ "$(field "$detail" error)" != "0" ]; then
  fail "USDC/USD has no safe price right now (oracle error $(field "$detail" error)); the testnet feeds may be stale"
fi
say "USDC/USD $(fmt price "$(field "$detail" price)") from $(field "$detail" used) live feeds (Reflector, RedStone, Chainlink)"
say "tTBILL market $(view "$ORACLE" is_market_open --asset "{\"Stellar\":\"$TBILL\"}" | sed 's/true/open: NAV + 2 publishers/;s/false/closed: NAV - 2% haircut/')"
top_up_usdc issuer 20000000000 # 2,000 tUSDC to settle claims and top up the bond
top_up_usdc liq 10000000000    # 1,000 tUSDC to bid with
if [ "$(view "$REGISTRY" bond_ok --asset "$TBILL")" != "true" ]; then
  # an earlier run stopped between reconcile and the bond top-up
  min_bond=$(field "$(view "$REGISTRY" risk_params --asset "$TBILL")" min_bond)
  have=$(view "$REGISTRY" bond_balance --asset "$TBILL" | num)
  invoke moku-issuer "$REGISTRY" post_bond --asset "$TBILL" --amount $((min_bond - have)) >/dev/null
fi
say "issuer bond $(fmt tok "$(view "$REGISTRY" bond_balance --asset "$TBILL")") tUSDC"

step "NAV 1.00; each borrower deposits 1,000 tTBILL and borrows 650 tUSDC"
set_nav "$PRICE_ONE"
for name in $BORROWERS; do open_loan "$name"; done

# ------------------------------------------------------------------ A

scenario_a() {
  log "A. Approved liquidation: Dutch auction, issuer allowlist"
  local who auction max_repay start out acc
  who=$(addr moku-alice)

  step "The issuer publishes a lower NAV, 0.80 (both mock publishers agree)"
  nav_low
  show_account alice
  [ "$(field "$(account alice)" health_factor)" -lt 10000000 ] || fail "HF should be below 1"
  ok "health factor below 1: liquidatable"

  step "A keeper starts the Dutch auction"
  auction=$(invoke moku-admin "$MARKET" start_auction --keeper "$KEEPER" --borrower "$who")
  max_repay=$(field "$auction" max_repay)
  start=$(field "$auction" start)
  say "up to $(fmt tok "$max_repay") tUSDC can be repaid (50% close factor); bonus 0% -> 5% over 120 s"
  if [ "$WHICH" = all ]; then
    B_AUCTION=$(invoke moku-admin "$MARKET" start_auction --keeper "$KEEPER" --borrower "$(addr moku-carol)")
    say "carol (scenario B) is below 1 too; her auction starts now and runs during A"
  fi

  step "mallory, not on the issuer's allowlist, bids"
  expect_error 15 "mallory's bid" moku-mallory "$MARKET" bid --liquidator "$(addr moku-mallory)" \
    --borrower "$who" --repay "$(tok 100)"

  step "The approved liquidator waits ~60 s while the bonus rises"
  wait_until $((start + 60))
  say "current bonus $(fmt bps "$(view "$MARKET" current_bonus_bps --borrower "$who" | num)")"

  step "The approved liquidator repays $(fmt tok "$max_repay") tUSDC and takes tTBILL plus the bonus"
  out=$(invoke moku-liq "$MARKET" bid --liquidator "$(addr moku-liq)" --borrower "$who" --repay "$max_repay" | num)
  say "liquidator received $(fmt tok "$out") tTBILL"
  show_account alice
  acc=$(account alice)
  [ "$(field "$acc" status)" = "Active" ] || fail "auction should be closed"
  [ "$(field "$acc" health_factor)" -ge 10000000 ] || fail "HF should be back above 1"
  ok "auction closed, health factor back above 1, alice keeps the rest of her collateral"

  step "Clean up: alice repays the rest of her debt and withdraws her collateral"
  reset_borrower alice
}

# ------------------------------------------------------------------ B

scenario_b() {
  log "B. No bidder: redemption queue, the issuer settles"
  local who end claim quote before after acc
  who=$(addr moku-carol)

  if [ -z "$B_AUCTION" ]; then
    step "NAV falls to 0.80; a keeper starts carol's auction"
    nav_low
    B_AUCTION=$(invoke moku-admin "$MARKET" start_auction --keeper "$KEEPER" --borrower "$who")
  else
    step "carol's auction has been open since A"
  fi
  end=$(field "$B_AUCTION" end)
  show_account carol

  step "No approved liquidator bids; the 120 s window runs out"
  wait_until $((end + 10))

  step "A keeper expires the auction: all collateral goes to the issuer's redemption queue"
  claim=$(invoke moku-admin "$MARKET" expire_auction --borrower "$who" | num)
  [ "$claim" -gt 0 ] || fail "expected a redemption claim"
  show_account carol
  quote=$(view "$QUEUE" quote --claim_id "$claim" | num)
  say "claim #$claim: 1,000 tTBILL; the issuer owes $(fmt tok "$quote") tUSDC (NAV 0.80 minus 0.5% fee)"
  say "carol's debt is frozen (no interest) until the issuer pays"

  step "The issuer settles the claim in tUSDC"
  before=$(balance "$TUSDC" "$who")
  invoke moku-issuer "$QUEUE" settle --claim_id "$claim" >/dev/null
  after=$(balance "$TUSDC" "$who")
  show_account carol
  acc=$(account carol)
  [ "$(field "$acc" status)" = "Closed" ] && [ "$(field "$acc" debt)" = "0" ] || fail "position should be closed"
  ok "debt repaid from the issuer's tUSDC; carol got the surplus $(fmt tok $((after - before))) tUSDC; the tTBILL is redeemed"
}

# ------------------------------------------------------------------ C

scenario_c() {
  log "C. Freeze and clawback: reconcile, the issuer bond repays"
  local who bond_before bond_after debt taken paid acc
  who=$(addr moku-dave)

  if [ "$NAV_IS_LOW" = 1 ]; then
    step "The issuer publishes NAV 1.00 again"
    set_nav "$PRICE_ONE"
    NAV_IS_LOW=0
  fi
  show_account dave

  step "The issuer freezes dave's position"
  invoke moku-issuer "$MARKET" set_position_frozen --borrower "$who" --frozen true >/dev/null
  expect_error 4 "dave's next borrow" moku-dave "$MARKET" borrow --borrower "$who" --amount "$(tok 10)"

  step "The issuer claws back dave's 1,000 tTBILL from the market contract"
  invoke moku-issuer "$TBILL" clawback --from "$MARKET" --amount "$(tok 1000)" >/dev/null
  say "market holds $(fmt tok "$(balance "$TBILL" "$MARKET")") tTBILL, books $(fmt tok "$(field "$(view "$MARKET" state)" booked_collateral)")"

  step "The issuer calls reconcile on dave: the shortfall is his, the bond repays"
  bond_before=$(view "$REGISTRY" bond_balance --asset "$TBILL" | num)
  debt=$(view "$MARKET" debt_of --who "$who" | num)
  taken=$(invoke moku-issuer "$MARKET" reconcile --borrower "$who" | num)
  bond_after=$(view "$REGISTRY" bond_balance --asset "$TBILL" | num)
  paid=$((bond_before - bond_after))
  show_account dave
  acc=$(account dave)
  [ "$(field "$acc" status)" = "Closed" ] && [ "$(field "$acc" debt)" = "0" ] || fail "position should be closed"
  [ "$paid" -ge "$debt" ] || fail "the bond should have paid the debt"
  ok "clawback of $(fmt tok "$taken") tTBILL detected; the issuer bond paid $(fmt tok "$paid") tUSDC of debt"
  say "bond $(fmt tok "$bond_before") -> $(fmt tok "$bond_after") tUSDC; bond_ok = $(view "$REGISTRY" bond_ok --asset "$TBILL") (new collateral blocked until the issuer tops up)"

  step "Ready for the next run: the issuer tops the bond back up and unfreezes dave"
  invoke moku-issuer "$REGISTRY" post_bond --asset "$TBILL" --amount "$paid" >/dev/null
  invoke moku-issuer "$MARKET" set_position_frozen --borrower "$who" --frozen false >/dev/null
  say "bond_ok = $(view "$REGISTRY" bond_ok --asset "$TBILL")"
}

# ------------------------------------------------------------------ run

case $WHICH in
a) scenario_a ;;
b) scenario_b ;;
c) scenario_c ;;
all)
  scenario_a
  scenario_b
  scenario_c
  ;;
esac

if [ "$NAV_IS_LOW" = 1 ]; then
  set_nav "$PRICE_ONE" >/dev/null 2>&1 || true # leave tTBILL at NAV 1.00
fi
ELAPSED=$(($(date -u +%s) - STARTED))
log "Done: scenario(s) $WHICH passed in $((ELAPSED / 60))m $((ELAPSED % 60))s. Tx log: deployments/$STELLAR_NETWORK-txs.log"
