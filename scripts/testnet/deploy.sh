#!/usr/bin/env bash
# Deploys Moku to Stellar testnet and seeds it for the first borrow and the
# three demo scenarios (npm run demo):
#
#   1. keys (Friendbot)              5. oracle feeds: USDC median + tTBILL NAV
#   2. tTBILL flags + SACs           6. issuer registers with a 5,000 tUSDC bond
#   3. build + deploy contracts      7. authorize Moku contracts, liquidator and
#   4. wire registry <-> market/queue   borrowers; allowlist the liquidator
#                                    8. bob supplies 10,000 tUSDC, prices pushed
#
# Order follows docs/testnet-setup.md. Writes deployments/testnet.json.
# Re-running creates a fresh set of Moku contracts (keys and assets are reused).
#
# usage: scripts/testnet/deploy.sh

source "$(dirname "$0")/lib.sh"
lock_testnet

# Verified testnet feeds (docs/testnet-setup.md)
REFLECTOR=CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63
REDSTONE=CBIHT4HVRIT5OMVLSXZ44J2ZAXYBDDGOSCN3LTN2DOC6SWHDS5IP6BK3
CHAINLINK=CBUF6IADAWPWIDWRTHJNINKXHG2UTIQ6TU2F2HRAXWAI7OT3KJPKK6O4
CHAINLINK_USDC=01a80ff216000332000000000000000000000000000000000000000000000000

log "1. Keys"
ADMIN=$(ensure_key moku-admin)        # Moku admin, owns every contract
ISSUER=$(ensure_key moku-issuer)      # tTBILL issuer: NAV publisher, SAC admin
USDC_ISSUER=$(ensure_key moku-usdc)   # mock tUSDC issuer
PUB_A=$(ensure_key moku-pub-a)        # mock price publisher A
PUB_B=$(ensure_key moku-pub-b)        # mock price publisher B
ALICE=$(ensure_key moku-alice)        # borrower (first borrow, demo A)
BOB=$(ensure_key moku-bob)            # supplier
CAROL=$(ensure_key moku-carol)        # borrower, demo B (redemption)
DAVE=$(ensure_key moku-dave)          # borrower, demo C (clawback)
LIQ=$(ensure_key moku-liq)            # issuer-approved liquidator
MALLORY=$(ensure_key moku-mallory)    # not approved: her bids are refused
echo "admin $ADMIN, issuer $ISSUER, alice $ALICE, bob $BOB" >&2
echo "carol $CAROL, dave $DAVE, liquidator $LIQ, mallory $MALLORY" >&2

log "2. tTBILL (AUTH_REQUIRED | REVOCABLE | CLAWBACK) and mock tUSDC"
# Flags first: clawback only applies to trustlines created afterwards.
send set-options stellar tx new set-options --source-account moku-issuer \
  --set-required --set-revocable --set-clawback-enabled >/dev/null
deploy_sac() {
  local asset=$1 source=$2
  stellar contract asset deploy --source-account "$source" --asset "$asset" >/dev/null 2>&1 || true
  stellar contract id asset --asset "$asset"
}
TBILL=$(deploy_sac "TBILL:$ISSUER" moku-issuer)
TUSDC=$(deploy_sac "USDC:$USDC_ISSUER" moku-usdc)
echo "tTBILL SAC $TBILL, tUSDC SAC $TUSDC" >&2

# Classic trustlines: tUSDC for issuer (bond, settle), bob (supply), the
# borrowers and the bidders; tTBILL for the borrowers and bidders.
# Ignore "already exists" on re-runs.
trust() { stellar tx new change-trust --source-account "$1" --line "$2" >/dev/null 2>&1 || true; }
trust moku-issuer "USDC:$USDC_ISSUER"
trust moku-bob "USDC:$USDC_ISSUER"
for who in alice carol dave liq mallory; do
  trust "moku-$who" "USDC:$USDC_ISSUER"
  trust "moku-$who" "TBILL:$ISSUER"
done

log "3. Build and deploy contracts"
(cd "$ROOT" && stellar contract build >/dev/null 2>&1)
deploy() {
  local name=$1 wasm=$2
  shift 2
  send "deploy-$name" stellar contract deploy --source-account moku-admin \
    --wasm "$WASM_DIR/$wasm.wasm" --alias "moku-$name" -- "$@"
}
ORACLE=$(deploy oracle guard_oracle --owner "$ADMIN")
REGISTRY=$(deploy registry issuer_registry --owner "$ADMIN" --bond_token "$TUSDC")
QUEUE=$(deploy queue redemption_queue --owner "$ADMIN" --registry "$REGISTRY" \
  --oracle "$ORACLE" --pay_token "$TUSDC")
RATE='{"base_bps":100,"slope1_bps":600,"kink_bps":8000,"slope2_bps":5300,"reserve_factor_bps":1000}'
MARKET=$(deploy market credit_market --owner "$ADMIN" --collateral "$TBILL" --debt "$TUSDC" \
  --oracle "$ORACLE" --registry "$REGISTRY" --rate "$RATE")
echo "oracle $ORACLE, registry $REGISTRY, queue $QUEUE, market $MARKET" >&2

log "4. Wire registry <-> market and queue"
# Only the admin wires which market and queue may draw the issuer bond.
invoke moku-admin "$REGISTRY" set_market --asset "$TBILL" --market "$MARKET" >/dev/null
invoke moku-admin "$REGISTRY" set_redemption_queue --asset "$TBILL" --queue "$QUEUE" >/dev/null
invoke moku-admin "$QUEUE" set_market --market "$MARKET" --allowed true >/dev/null

log "5. Oracle feeds"
USDC_CFG=$(cat <<JSON
{"sources":[
  {"id":1,"kind":{"Sep40":{"contract":"$REFLECTOR","asset":{"Other":"USDC"},"decimals":14}},"max_age_secs":900},
  {"id":2,"kind":{"RedStone":{"adapter":"$REDSTONE","feed_id":"USDC"}},"max_age_secs":86400},
  {"id":3,"kind":{"Chainlink":{"proxy":"$CHAINLINK","data_id":"$CHAINLINK_USDC","decimals":8}},"max_age_secs":86400}],
 "quorum":2,"max_deviation_bps":200,"closed_haircut_bps":0,"hours":"AlwaysOpen","quote":"Usd"}
JSON
)
invoke moku-admin "$ORACLE" set_asset --asset '{"Other":"USDC"}' --cfg "$USDC_CFG" --asset_admin "$ADMIN" >/dev/null

# tTBILL: issuer NAV + 2 mock publishers, 26 h max age, NYSE hours
# (Mon-Fri 13:30-20:00 UTC); outside them only the NAV counts, minus 2%.
TBILL_CFG=$(cat <<JSON
{"sources":[
  {"id":1,"kind":{"Push":{"publisher":"$ISSUER","is_nav":true}},"max_age_secs":93600},
  {"id":2,"kind":{"Push":{"publisher":"$PUB_A","is_nav":false}},"max_age_secs":93600},
  {"id":3,"kind":{"Push":{"publisher":"$PUB_B","is_nav":false}},"max_age_secs":93600}],
 "quorum":2,"max_deviation_bps":200,"closed_haircut_bps":200,
 "hours":{"Window":{"open_secs_utc":48600,"close_secs_utc":72000,"weekdays_mask":31,"force_closed":false}},
 "quote":{"Asset":{"Other":"USDC"}}}
JSON
)
invoke moku-admin "$ORACLE" set_asset --asset "{\"Stellar\":\"$TBILL\"}" --cfg "$TBILL_CFG" --asset_admin "$ISSUER" >/dev/null

log "6. Issuer registers with a 5,000 tUSDC bond"
invoke moku-usdc "$TUSDC" mint --to "$ISSUER" --amount "$(tok 5000)" >/dev/null
PARAMS=$(cat <<JSON
{"max_ltv_bps":7000,"liq_threshold_bps":8000,"close_factor_bps":5000,"max_bonus_bps":500,
 "auction_window_secs":120,"redemption_fee_bps":50,"settle_deadline_secs":300,
 "borrow_cap":"$(tok 10000)","min_bond":"$(tok 5000)"}
JSON
)
invoke moku-issuer "$REGISTRY" register_issuer --issuer "$ISSUER" --asset "$TBILL" \
  --name "Moku Test T-Bill Fund" --redemption_queue "$QUEUE" --params "$PARAMS" \
  --bond "$(tok 5000)" >/dev/null

log "7. Issuer authorizes Moku contracts, liquidator and borrowers; allowlists the liquidator"
invoke moku-issuer "$TBILL" set_authorized --id "$MARKET" --authorize true >/dev/null
invoke moku-issuer "$TBILL" set_authorized --id "$QUEUE" --authorize true >/dev/null
for who in "$ALICE" "$CAROL" "$DAVE" "$LIQ" "$MALLORY"; do
  invoke moku-issuer "$TBILL" set_authorized --id "$who" --authorize true >/dev/null
done
invoke moku-issuer "$REGISTRY" set_liquidator --asset "$TBILL" --who "$LIQ" --allowed true >/dev/null
invoke moku-issuer "$TBILL" mint --to "$ALICE" --amount "$(tok 1000)" >/dev/null

log "8. Bob supplies 10,000 tUSDC; prices pushed"
invoke moku-usdc "$TUSDC" mint --to "$BOB" --amount "$(tok 10000)" >/dev/null
invoke moku-bob "$MARKET" supply --from "$BOB" --amount "$(tok 10000)" >/dev/null

mkdir -p "$(dirname "$DEPLOYMENTS")"
cat >"$DEPLOYMENTS" <<JSON
{
  "network": "$STELLAR_NETWORK",
  "deployed_at": "$(date -u +%FT%TZ)",
  "oracle": "$ORACLE",
  "registry": "$REGISTRY",
  "queue": "$QUEUE",
  "market": "$MARKET",
  "ttbill": "$TBILL",
  "tusdc": "$TUSDC",
  "usdc_issuer": "$USDC_ISSUER",
  "admin": "$ADMIN",
  "issuer": "$ISSUER",
  "publisher_a": "$PUB_A",
  "publisher_b": "$PUB_B",
  "alice": "$ALICE",
  "bob": "$BOB",
  "carol": "$CAROL",
  "dave": "$DAVE",
  "liquidator": "$LIQ",
  "mallory": "$MALLORY"
}
JSON

"$(dirname "$0")/publish-prices.sh"

log "Done. Contract IDs in deployments/$STELLAR_NETWORK.json"
cat "$DEPLOYMENTS"
