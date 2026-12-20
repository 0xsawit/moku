# Moku

[![CI](https://github.com/0xsawit/moku/actions/workflows/ci.yml/badge.svg)](https://github.com/0xsawit/moku/actions/workflows/ci.yml)

Issuer-aware RWA credit on Stellar testnet. Built with [Scaffold Stellar](https://scaffoldstellar.org) for Stellar Hacks: Full Orbit.

## Layout

| Path | What |
| --- | --- |
| `contracts/moku-types` | Shared units, fixed-point math, SEP-40 types and cross-contract interfaces (library, not deployed) |
| `contracts/guard-oracle` | USDC/USD median of Reflector + RedStone + Chainlink; tTBILL from issuer NAV + 2 publishers; staleness, deviation, quorum and market-hours guards; SEP-40 read surface |
| `contracts/issuer-registry` | Issuer bond (tUSDC; only the admin-wired market and redemption queue can draw it, and only into the market; the issuer cannot withdraw it while inactive, while the queue has pending claims or while a clawback is unreconciled, and the admin cannot re-wire the market or queue while claims are pending, nor replace a market that has open loans), issuer key rotation by the admin, liquidator allowlist, risk params (the issuer can only move LTV, threshold, bonus, redemption fee, settle deadline, auction window, borrow cap, close factor and bond minimum in the safer direction) |
| `contracts/credit-market` | Supply tUSDC for mkUSDC shares, lock tTBILL, borrow / repay, kinked interest, per-position freeze, Dutch auction for allowlisted liquidators, redemption fallback, clawback `reconcile` (by anyone after a deadline: `force_reconcile`) |
| `contracts/redemption-queue` | Unsold collateral waits here until the issuer buys it back at NAV minus a fee; after the deadline anyone can make the issuer bond pay for as much of it as the bond covers (`force_settle`) |
| `scripts/testnet/` | Deploy + seed testnet, refresh prices, run the first borrow |
| `scripts/demo/` | `npm run demo`: the three demo scenarios on testnet |
| `deployments/` | Testnet contract IDs (`testnet.json`). Tx hashes of each deploy/demo run go to `testnet-txs.log` on the machine that ran it (gitignored) and are printed by `npm run demo` |
| `app/` | React + Vite frontend |
| `app-lib/` | Shared frontend lib; generated contract clients land in `app-lib/clients/` |
| `scaffold.yml` | Which contracts to build, deploy and generate clients for, per network |

## Requirements

- Rust (toolchain pinned in `rust-toolchain.toml`) with the `wasm32v1-none` target
- Stellar CLI 30.x and the scaffold plugin: `cargo install --locked stellar-scaffold-cli`
- Node 22.12+ and npm
- Docker (for the local Stellar network)

## Testnet deployment

Live on Stellar testnet since 2026-12-16 12:54 UTC (`deployments/testnet.json`; tx hashes
are also logged locally in `deployments/testnet-txs.log`):

| Contract | ID |
| --- | --- |
| guard-oracle | [`CADDYBBHY4V6SG6CEEPS5YRTSPGQJIBAE6Z5NNWZINO6V26R5FGUZCVO`](https://stellar.expert/explorer/testnet/contract/CADDYBBHY4V6SG6CEEPS5YRTSPGQJIBAE6Z5NNWZINO6V26R5FGUZCVO) |
| issuer-registry | [`CDWORWFWPB6EYZKRJHWFCYQLKEZRHBGIP7TFCA7NSRJDFZAPRAKS32EU`](https://stellar.expert/explorer/testnet/contract/CDWORWFWPB6EYZKRJHWFCYQLKEZRHBGIP7TFCA7NSRJDFZAPRAKS32EU) |
| credit-market (mkUSDC) | [`CADKYCJ3QZ6SZFSVYL6RVK72CKTVYWWCYSTXYPTRRYC5O4H7NVLKIAWR`](https://stellar.expert/explorer/testnet/contract/CADKYCJ3QZ6SZFSVYL6RVK72CKTVYWWCYSTXYPTRRYC5O4H7NVLKIAWR) |
| redemption-queue | [`CAD5LWJ2XIZS6QDEBXO5M7AHL22PP7GVUPFSLQHIHT32P5ICPOYJHV4P`](https://stellar.expert/explorer/testnet/contract/CAD5LWJ2XIZS6QDEBXO5M7AHL22PP7GVUPFSLQHIHT32P5ICPOYJHV4P) |
| tTBILL SAC (auth required, revocable, clawback) | [`CDF6CSYSHNXCWNOXK6ZCALPHFK7GYUGCW6D7ROOXRRNDOPTZZAHBODXK`](https://stellar.expert/explorer/testnet/contract/CDF6CSYSHNXCWNOXK6ZCALPHFK7GYUGCW6D7ROOXRRNDOPTZZAHBODXK) |
| tUSDC SAC (**mock**, self-minted) | [`CAQ5TKGL37PH3H7BYWJN3HFDVJT2DICIOKDNB5CIEL4KUMEDQWI2YNPS`](https://stellar.expert/explorer/testnet/contract/CAQ5TKGL37PH3H7BYWJN3HFDVJT2DICIOKDNB5CIEL4KUMEDQWI2YNPS) |

**These contracts are older than this repo.** They were built from commit
[`cd8ed48`](https://github.com/0xsawit/moku/commit/cd8ed48) (2026-12-16). The fixes made since
then (v0.7 to v0.10 in [`docs/contracts-spec.md`](docs/contracts-spec.md), section 8) are in
`contracts/` but not live until the next `npm run testnet:deploy`, so this README describes
checks the live contracts don't have yet. The app has to match the contracts it talks to: built
from this commit, it needs that redeploy first.

First end-to-end borrow (2026-12-15, on the previous deployment from [PR 4](https://github.com/0xsawit/moku/pull/4)): alice locked
1,000 tTBILL and borrowed 650 tUSDC
([tx](https://stellar.expert/explorer/testnet/tx/560acbe365a4933755d1b188cef2e53f60be80a6ef50d557a4c0b01db8e2c62a)),
health factor 1.21. USDC/USD came from the median of the real Reflector, RedStone and
Chainlink testnet feeds; tTBILL from the issuer NAV (the US market was closed, so NAV - 2%).

What is mocked: tUSDC is our own asset (we can't mint Circle's testnet USDC), and the two
tTBILL price publishers next to the issuer NAV are keys we control.

### Run it yourself

Needs the Stellar CLI 30.x, Rust and Node. Creates `moku-*` keys funded by Friendbot.

```bash
npm run demo              # the three demo scenarios below (deploys first on a fresh clone)
npm run demo -- b         # just one scenario: a, b or c
npm run testnet:deploy    # deploy + seed everything, writes deployments/testnet.json
npm run testnet:borrow    # alice deposits 1,000 tTBILL and borrows 650 tUSDC
npm run testnet:prices    # re-publish the tTBILL NAV (needed at least every 26 h)
```

The demo needs keys that can sign for the issuer, the publishers and the borrowers, so on
a machine without the `moku-*` keys it first runs `testnet:deploy` (about 4 minutes)
and uses that fresh deployment.

## Frontend

`app/` is the Moku web app: a landing page plus the Borrow, Lend, Issuer, Liquidate and
Oracle workspaces, all reading and writing the testnet contracts above.

```bash
npm install
STELLAR_NETWORK=testnet stellar scaffold build   # testnet clients into app-lib/clients
cd app && npx vite                               # http://localhost:5173
```

(`npm start` also runs `stellar scaffold watch`, which rebuilds and redeploys contracts.
For the testnet app, generate the clients once and run Vite alone.)

- **Look without a wallet:** add `?watch=G…` to any page to see that account read-only,
  e.g. `/borrow?watch=GCYONZJCB5CQG2COMYFZROMEPGYIDWEWX74EB4JOTRQFK35GS6U2HJLZ` (alice) or
  `/issuer?watch=GBEDFFM4VNCLCIZRIMVI6VDCWRYFX35WF22WCC7DF2236GYSFMBNYXCS` (the issuer).
- **Try it with a fresh wallet:** Borrow and Lend show a "Get test tokens" card: test XLM
  from Friendbot, the tTBILL and USDC trustlines (signed in your wallet), then the faucet
  allowlists the wallet for tTBILL and sends 1,000 tTBILL and 5,000 tUSDC.

### Faucet

`app/api/faucet.ts` (logic in `app/server/faucet.ts`) signs with the tTBILL and tUSDC
issuer keys. It reads them from the server environment; they never reach the browser.

| Variable | Value |
| --- | --- |
| `FAUCET_TBILL_ISSUER_SECRET` | secret of `moku-issuer` (`stellar keys secret moku-issuer`) |
| `FAUCET_USDC_ISSUER_SECRET` | secret of `moku-usdc` (`stellar keys secret moku-usdc`) |
| `FAUCET_RPC_URL` | optional, defaults to `https://soroban-testnet.stellar.org` |

For local dev, put them in `app/.env` (gitignored); `vite` serves the same handler at
`/api/faucet`. Without them the endpoint answers 501 and the card says so.

### Deploy to Vercel

The generated clients aren't committed, so build where they exist and upload the output.
Run from `app/` (the Vercel project root):

```bash
vercel link
stellar keys secret moku-issuer | vercel env add FAUCET_TBILL_ISSUER_SECRET production
stellar keys secret moku-usdc | vercel env add FAUCET_USDC_ISSUER_SECRET production
vercel pull --yes --environment=production
vercel build --prod && vercel deploy --prebuilt --prod
```

`app/vercel.json` sends every path except `/api/*` to `index.html`, so links like
`/borrow` load the app.

## Demo scenarios

`npm run demo` runs all three on testnet in about 7 minutes and prints every transaction
with its stellar.expert link. Each borrower (alice, carol, dave) deposits 1,000 tTBILL and
borrows 650 tUSDC first. Carol's auction (B) starts together with alice's (A), so B's 120 s
window runs while A waits for its bid.

| | Scenario | What happens on chain | Proves |
| --- | --- | --- | --- |
| A | Approved liquidation | The issuer and both mock publishers publish 0.80 (HF < 1; while the US market is open, the issuer NAV alone would be dropped as an outlier, while it is closed the NAV alone counts, minus 2%). A keeper starts the Dutch auction. mallory, not on the issuer's allowlist, bids and is refused (`NotApprovedLiquidator`). After ~60 s (bonus ~2.5%) the approved liquidator repays 50% of the debt and takes tTBILL + bonus; HF is back above 1 | oracle, health factor, Dutch auction, allowlist |
| B | No bidder, redemption fallback | Same drop, nobody bids. After the 120 s window `expire_auction` sends all collateral to the redemption queue and freezes the debt. The issuer settles at NAV minus 0.5%; the debt is repaid and carol gets the surplus | no stuck collateral, no bad debt from thin markets |
| C | Freeze and clawback | The issuer freezes dave's position (his next borrow fails with `AccountFrozen`), claws back his 1,000 tTBILL from the market and calls `reconcile` on him: the issuer bond repays the debt, the bond drops by that amount and `bond_ok` turns false until the issuer tops up | issuer powers respected, suppliers lose nothing |

The demo resets its borrowers first and leaves the market ready for the next run
(bond topped up, NAV back to 1.00), so the demo can run several times in a row.

## Known limitations

- **Clawback attribution is freeze-first.** All collateral sits in one market balance, so
  the issuer calls `reconcile` on the frozen borrower whose tTBILL it took. Until then no
  collateral leaves the market, nobody is unfrozen and the issuer can't withdraw bond. Anyone
  can start a deadline with `report_clawback`; after `settle_deadline_secs` anyone can call
  `force_reconcile` on a borrower the issuer froze before the report. A clawback without any
  freeze still waits for the issuer, and blocks withdrawals and auctions meanwhile. The bond
  repays the part of the debt the taken collateral backed (`debt * taken / collateral`); the
  rest stays with the remaining collateral.
- **The bond is finite.** It covers clawbacks and redemption shortfalls up to its size
  (5,000 tUSDC on testnet, against a 10,000 tUSDC borrow cap); beyond that suppliers
  absorb the bad debt. `force_settle` redeems only the collateral the bond pays for, and pays
  the debt of every pending claim before any borrower's surplus. The rest of the claim stays
  open until the issuer settles it or tops up the bond; that debt still counts in the share
  price, so suppliers who leave early don't share a loss if the issuer never pays. Debt an
  auction leaves with no collateral behind (a price gap) is written off as bad debt, not paid
  from the bond; protocol reserves absorb it first, then suppliers.
- **Auctions need a keeper during an outage.** While nobody can bid (no safe price, market
  frozen, unreconciled clawback), anyone can stop the clock with `pause_auction` and later
  restart the full window with `resume_auction`. If nobody pauses, the window runs out.
- **The issuer is trusted for some things.** Above all, that every tTBILL is backed: it can
  issue tTBILL to itself, deposit it and borrow up to the borrow cap (10,000 tUSDC on testnet),
  and the bond (5,000 tUSDC) covers only part of that. It also publishes the NAV, which alone
  prices tTBILL while the market is closed (or force-closed) and for redemptions, but only if
  at least one independent publisher reported in the last 96 h and the NAV agrees within
  `max_deviation_bps` (2%) with at least half of those that did; only the Moku admin can
  replace those publishers. The issuer may only move risk parameters in the
  safer direction (see the Layout table; the auction window is 60 s to 1 day); the other
  way needs the Moku admin. Liquidations and bids only happen while the health factor is below 1.

## Commands

```bash
npm install                 # JS deps
cargo test                  # contract unit tests
stellar contract build      # build all contracts to Wasm
stellar scaffold build      # start local network, deploy, generate TS clients
npm start                   # watch contracts + run the Vite dev server (local network)
```

## Continuous integration

`.github/workflows/ci.yml` runs on every push to `main` and every pull request, with no secrets and no testnet calls:

- **Contracts:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test`
- **App:** `stellar contract build`, TypeScript clients generated from that Wasm (`scripts/ci/gen-clients.sh`, pointed at the testnet IDs in `deployments/testnet.json`), ESLint, `npm run build`

The testnet demo (`npm run demo`) is not part of CI: it needs funded keys and depends on testnet being up.

## Version notes

- `soroban-sdk` is pinned to **28.0.0**, which also lets us use OpenZeppelin `stellar-*` 0.8.0 (workspace deps `stellar-access`, `stellar-macros`, `stellar-tokens`). `stellar-scaffold` 0.0.34 builds with an embedded stellar-cli 28.1, and soroban-sdk 30 refuses to build under CLI < 30. OpenZeppelin `stellar-*` 0.8.0 also needs soroban-sdk ^28.
- The package manager is **npm**. With pnpm, scaffold's client codegen runs `pnpm install` inside `target/`, which pnpm treats as part of the root workspace, so the generated clients fail to build.
