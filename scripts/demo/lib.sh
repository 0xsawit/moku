#!/usr/bin/env bash
# Helpers for the demo scenarios. Sourced after scripts/testnet/lib.sh.

DEMO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
FMT=(node "$DEMO_DIR/fmt.mjs")

# NAV after the "price drop" in demos A and B. 0.80 puts a 650 / 1,000 loan
# below HF 1 whether the US market is open (0.985) or closed (NAV - 2%: 0.965).
NAV_LOW=80000000000000

step() { printf '\n\033[36m-- %s\033[0m\n' "$*" >&2; }
say() { printf '   %s\n' "$*" >&2; }
ok() { printf '   \033[32m✓\033[0m %s\n' "$*" >&2; }
fail() {
  printf '   \033[31m✗ %s\033[0m\n' "$*" >&2
  exit 1
}

fmt() { "${FMT[@]}" "$@"; }
field() { fmt field "$1" "$2"; }
num() { tr -d '"\n'; }

# Market error codes shown when a call is refused (contracts/credit-market/src/errors.rs)
err_name() {
  case $1 in
  4) echo AccountFrozen ;;
  15) echo NotApprovedLiquidator ;;
  *) echo "" ;;
  esac
}

balance() { view "$1" balance --id "$2" | num; }
account() { view "$MARKET" account --who "$(addr "moku-$1")"; }
show_account() { say "$1: $(fmt account "$(account "$1")")"; }

# expect_error <code> <what> <source-key> <contract> <fn> [args...]
# The call must be refused with Error(Contract, #code). Only simulated, so
# nothing is sent and there is no tx hash.
expect_error() {
  local code=$1 what=$2 source=$3 id=$4
  shift 4
  local out
  if out=$(stellar contract invoke --source-account "$source" --id "$id" --send=no -- "$@" 2>&1); then
    fail "$what: expected Error(Contract, #$code), but it went through"
  fi
  if grep -q "Error(Contract, #$code)" <<<"$out"; then
    ok "$what refused: Error(Contract, #$code) $(err_name "$code")"
  else
    echo "$out" >&2
    fail "$what: expected Error(Contract, #$code)"
  fi
}

# Issuer NAV and both mock publishers move tTBILL to $1 (14 dp). Timestamps
# must increase per source, so never reuse the last one.
set_nav() {
  local nav=$1 asset="{\"Stellar\":\"$TBILL\"}" ts last
  ts=$(now_ts)
  last=$(view "$ORACLE" pushed_price --asset "$asset" --source_id 1)
  if [ "$last" != "null" ] && [ -n "$last" ]; then
    last=$(field "$last" timestamp)
    if [ "$last" -ge "$ts" ]; then ts=$((last + 1)); fi
  fi
  local src key
  for src in "1 moku-issuer" "2 moku-pub-a" "3 moku-pub-b"; do
    set -- $src
    key=$2
    invoke "$key" "$ORACLE" publish --publisher "$(addr "$key")" --asset "$asset" \
      --source_id "$1" --price "$nav" --timestamp "$ts" >/dev/null
  done
  say "tTBILL price in USDC now $(fmt price "$(field "$(view "$ORACLE" safe_price --asset "$asset")" price)")"
}

# top_up_tbill <name> <whole tokens>: the issuer mints up to that balance.
top_up_tbill() {
  local who have want
  who=$(addr "moku-$1")
  want=$(tok "$2")
  have=$(balance "$TBILL" "$who")
  if [ "$have" -lt "$want" ]; then
    invoke moku-issuer "$TBILL" mint --to "$who" --amount "$((want - have))" >/dev/null
  fi
}

# top_up_usdc <name> <raw amount, 7 dp>: mock tUSDC minted up to that balance.
top_up_usdc() {
  local who have want=$2
  who=$(addr "moku-$1")
  have=$(balance "$TUSDC" "$who")
  if [ "$have" -lt "$want" ]; then
    invoke moku-usdc "$TUSDC" mint --to "$who" --amount "$((want - have))" >/dev/null
  fi
}

# Waits until the wall clock passes unix time $1 (ledger time trails it by a
# few seconds, so callers add a margin).
wait_until() {
  local t=$1 now
  while now=$(date -u +%s) && [ "$now" -lt "$t" ]; do
    printf '\r   waiting %3ds ' $((t - now)) >&2
    sleep 5
  done
  printf '\r%20s\r' '' >&2
}

# Leaves a borrower's position empty so the scenario starts clean, even
# after an interrupted run: unfreeze, repay all debt, close a leftover
# auction, withdraw the collateral.
reset_borrower() {
  local name=$1 key="moku-$1" who pos debt status coll a end
  who=$(addr "$key")
  pos=$(view "$MARKET" position --who "$who")
  status=$(field "$pos" status)
  if [ "$status" = "InRedemption" ]; then
    fail "$name has a pending redemption (claim $(field "$pos" claim_id)); settle it first"
  fi

  if [ "$(field "$pos" frozen)" = "true" ]; then
    invoke moku-issuer "$MARKET" set_position_frozen --borrower "$who" --frozen false >/dev/null
  fi
  debt=$(view "$MARKET" debt_of --who "$who" | num)
  if [ "$debt" -gt 0 ]; then
    top_up_usdc "$name" $((debt + 10000000))
    invoke "$key" "$MARKET" repay --from "$who" --on_behalf "$who" --amount $((debt + 10000000)) >/dev/null
  fi
  if [ "$status" = "InAuction" ]; then
    a=$(view "$MARKET" auction --borrower "$who")
    end=$(field "$a" end)
    wait_until $((end + 10))
    invoke moku-admin "$MARKET" expire_auction --borrower "$who" >/dev/null
  fi
  coll=$(field "$(view "$MARKET" position --who "$who")" collateral)
  if [ "$coll" -gt 0 ]; then
    invoke "$key" "$MARKET" withdraw_collateral --to "$who" --amount "$coll" >/dev/null
  fi
}
