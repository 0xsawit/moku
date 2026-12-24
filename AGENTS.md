# AGENTS.md

How to run and check Moku (issuer-aware RWA credit on Stellar testnet). Details are in `README.md`.

## Setup

- Rust (version pinned in `rust-toolchain.toml`) with the `wasm32v1-none` target
- Stellar CLI 30.x, Node 22.12+, npm (not pnpm: it breaks Scaffold's client generation)

## One command demo

```bash
npm install
npm run demo        # three scenarios on testnet, ~7 min; `npm run demo -- a|b|c` for one
```

On a machine without the `moku-*` keys it first runs `npm run testnet:deploy` (about 4 minutes)
and writes `deployments/testnet.json`. Every transaction is printed with a stellar.expert link.

## Checks (same as CI)

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
stellar contract build
bash scripts/ci/gen-clients.sh && npm ci
npm run build -w guard-oracle -w issuer-registry -w credit-market -w redemption-queue   # clients
npm run lint --workspace app && npm run build --workspace app
```

## Frontend

```bash
STELLAR_NETWORK=testnet stellar scaffold build
cd app && npx vite     # http://localhost:5173, add ?watch=G... to view an account read-only
```

## Operational notes

- The tTBILL price needs a fresh NAV at least every 26 h while the US market is open:
  `npm run testnet:prices` (needs the `moku-issuer`, `moku-pub-a`, `moku-pub-b` keys).
  `npm run testnet:prices:schedule -- install` does it every 6 h with a systemd user timer.
- If a call fails with "exceeds the maximum uint32 value", testnet's Soroban state is over its target
  size and storage rent is 100x or more its normal price. `npm run testnet:extend` shows what it costs
  to prepay the rent on our contracts for 14 days; add `-- --send` to pay it from new Friendbot accounts
  (no `moku-*` keys). It has to be repeated when the days run out and the price is still high.
- tUSDC and tTBILL, the issuer and the NAV publishers are mocks; the Reflector, RedStone and Chainlink USDC feeds are real.
- Contract IDs: `deployments/testnet.json` (also in README and `scaffold.yml`; keep the three in sync after a redeploy).
