# Moku

[![CI](https://github.com/0xsawit/moku/actions/workflows/ci.yml/badge.svg)](https://github.com/0xsawit/moku/actions/workflows/ci.yml)

Issuer-aware RWA credit on Stellar testnet. Built with [Scaffold Stellar](https://scaffoldstellar.org) for Stellar Hacks: Full Orbit.

**Live app (testnet): [moku-bice.vercel.app](https://moku-bice.vercel.app)**. No wallet needed to look around:
[a borrower's account](https://moku-bice.vercel.app/borrow?watch=GCYONZJCB5CQG2COMYFZROMEPGYIDWEWX74EB4JOTRQFK35GS6U2HJLZ) ·
[the issuer's desk](https://moku-bice.vercel.app/issuer?watch=GBEDFFM4VNCLCIZRIMVI6VDCWRYFX35WF22WCC7DF2236GYSFMBNYXCS) ·
[demo transactions](#latest-run-on-testnet) · [how Moku differs](#moku-vs-caravel-keystone-and-mystic)

Tokenized Treasuries come with an issuer who decides who may hold them, and who can freeze or
claw them back. Moku is a lending market built around that issuer: only liquidators the issuer
approved can buy collateral, collateral nobody buys goes back to the issuer for redemption, and
the issuer posts a bond that repays suppliers after a clawback.

## Moku vs Caravel, Keystone and Mystic

Three other projects that put tokenized funds or Treasuries to work as collateral, compared on
what happens when a loan goes wrong. "Not documented" means we did not find it in the sources
below, not that it is impossible.

| | **Moku** | **Caravel** | **Keystone** | **Mystic** |
| --- | --- | --- | --- | --- |
| What it is | Pooled lending market, open-ended loans, variable rate | Term repo: fixed-term, fixed-rate USDC loans from an order book | Collateral vault for margin calls on an interest rate swap between a fund and its bank (not a lending market) | Isolated lending markets with curated vaults, on the Morpho stack |
| Status | Stellar testnet | Stellar testnet (HackMeridian 2026) | Stellar testnet (HackMeridian 2026) | Live on EVM networks; its site does not list Stellar |
| Who can take the collateral | Liquidators on the issuer's on-chain allowlist, by Dutch auction | Issuer-approved liquidators whitelisted by the Caravel admin, at NAV minus a fixed 1% | The bank, after a missed margin call | Anyone for liquid assets; only whitelisted users for permissioned ones |
| Nobody buys | After the auction window anyone can send it to the issuer's redemption queue; past the deadline the issuer's bond pays, up to its size | The defaulted loan waits for a liquidator; in a long NAV outage the lender can take the collateral | No sale: the locked collateral goes to the bank | For redeemable assets Mystic is the liquidator and redeems with the issuer, up to T+2 |
| Issuer freezes | Per-position freeze: that borrower can't borrow, withdraw or be auctioned, but can still repay | Repay and liquidation of that asset stop; a guardian can pause defaults | Can block withdrawals and default settlement | Not documented |
| Issuer claws back | `reconcile` charges it to the frozen borrower and the issuer's bond repays the debt it backed | Not charged to a specific loan yet; on the roadmap | Not documented | Not documented |
| Issuer's own money at stake | Yes, a tUSDC bond (5,000 on testnet) | No; a shortfall falls on the lender, no insurance fund yet | Not documented | Not documented |
| Price | USDC from 3 live feeds; tTBILL from issuer NAV plus 2 publishers (mocks), with US market hours | Mock SEP-40 NAV feed with staleness and NAV-band checks | Simulated prices | Oracle partners (Stork, eOracle) |

Where the others are ahead: Caravel gives borrowers a fixed rate and term and a margin-call
window to add collateral, and uses Circle's testnet USDC; Mystic is live with real assets. Moku's
tTBILL and tUSDC are mocks, and its bond is finite (see [Known limitations](#known-limitations)).

Sources, read on 2026-12-20: [Caravel README](https://github.com/rcusans-code/Caravel),
[Keystone README](https://github.com/Lagouze/keystone), Mystic's [site](https://mysticfinance.xyz/) and docs on
[liquidations](https://docs.mysticfinance.xyz/core-concepts/liquidations.md),
[permissioning](https://docs.mysticfinance.xyz/overview/custom-permissioning.md) and
[oracles](https://docs.mysticfinance.xyz/overview/oracles.md).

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

Live on Stellar testnet since 2026-12-20 06:23 UTC (`deployments/testnet.json`; tx hashes
are also logged locally in `deployments/testnet-txs.log`):

| Contract | ID |
| --- | --- |
| guard-oracle | [`CBG54BYIRJITIHZA2T2ZIXUOQV7HEYLZ77JPPWEJ4DSUT5D5HJABWC7A`](https://stellar.expert/explorer/testnet/contract/CBG54BYIRJITIHZA2T2ZIXUOQV7HEYLZ77JPPWEJ4DSUT5D5HJABWC7A) |
| issuer-registry | [`CBHRYQDSG74YFEZBQY6F5ZPCX6EQ6HWM62JBUQJAXC4V7IWOOPM3MREM`](https://stellar.expert/explorer/testnet/contract/CBHRYQDSG74YFEZBQY6F5ZPCX6EQ6HWM62JBUQJAXC4V7IWOOPM3MREM) |
| credit-market (mkUSDC) | [`CAP33M7AFHJ6RH6KGLXSVE6Y4JBWXXJBXJM2YE3ZGCKCW46TESNJK2VH`](https://stellar.expert/explorer/testnet/contract/CAP33M7AFHJ6RH6KGLXSVE6Y4JBWXXJBXJM2YE3ZGCKCW46TESNJK2VH) |
| redemption-queue | [`CCI4EWHKMJV6JE3HPXO36RWOO5MYGOPFXLNE4APNQMBO2RYGRG74U45O`](https://stellar.expert/explorer/testnet/contract/CCI4EWHKMJV6JE3HPXO36RWOO5MYGOPFXLNE4APNQMBO2RYGRG74U45O) |
| tTBILL SAC (auth required, revocable, clawback) | [`CDF6CSYSHNXCWNOXK6ZCALPHFK7GYUGCW6D7ROOXRRNDOPTZZAHBODXK`](https://stellar.expert/explorer/testnet/contract/CDF6CSYSHNXCWNOXK6ZCALPHFK7GYUGCW6D7ROOXRRNDOPTZZAHBODXK) |
| tUSDC SAC (**mock**, self-minted) | [`CAQ5TKGL37PH3H7BYWJN3HFDVJT2DICIOKDNB5CIEL4KUMEDQWI2YNPS`](https://stellar.expert/explorer/testnet/contract/CAQ5TKGL37PH3H7BYWJN3HFDVJT2DICIOKDNB5CIEL4KUMEDQWI2YNPS) |

Built from commit `8518c88`: v0.10 in [`docs/contracts-spec.md`](docs/contracts-spec.md),
section 8. The contracts can't be upgraded in place, so a contract change only goes live with
a new `npm run testnet:deploy`, and the app has to be rebuilt for the new IDs.

First end-to-end borrow (2026-12-15, on an earlier deployment from [PR 4](https://github.com/0xsawit/moku/pull/4)): alice locked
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
npm run testnet:prices:schedule -- install   # do that every 6 h (Linux, systemd user timer)
npm run testnet:extend    # cost of prepaying 14 days of storage rent (`-- --send` pays it)
```

The schedule runs on the machine that holds the `moku-*` keys, so no key is stored on GitHub. It
only runs while that machine is on and logged in; a missed run starts when it is back.
`-- status` shows the next run and the last logs, `-- remove` uninstalls it. It removes
itself after 2027-01-31; pass another end date with `-- install YYYY-MM-DD`.

Contract calls pay storage rent for the code and data they touch, normally a few XLM. When
testnet's Soroban state is over its target size, as on 2026-12-22, that becomes thousands of XLM,
more than a transaction can hold, and wallets show "exceeds the maximum uint32 value".
`npm run testnet:extend -- --send` prepays the rent for 14 days (or `-- 30 --send` for 30) from new
Friendbot accounts, so calls are cheap again until then. No `moku-*` key is needed. Entries a call
creates, such as a new borrower's position, still pay the network's price (58 XLM that day).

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
  allowlists the wallet for tTBILL and sends 1,000 tTBILL and 5,000 tUSDC. Use a wallet that
  supports testnet, such as Varial (formerly Freighter); MetaMask only supports Stellar mainnet.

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

### Latest run on testnet

2026-12-20, on the deployment above (`npm run demo`, all three passed in 6m 51s). The US market
was closed, so tTBILL was priced at NAV minus 2%.

| | Step | Transactions |
| --- | --- | --- |
| A | alice deposits 1,000 tTBILL, borrows 650 tUSDC | [`c65aa1f6…`](https://stellar.expert/explorer/testnet/tx/c65aa1f6a04c677e18cba3062973304644508ff888af86408c7dd0db613e4ac8) [`4db02365…`](https://stellar.expert/explorer/testnet/tx/4db02365615aa7af664f09737c8fdb52a152032078dbf8ea6f676ad81de3ee86) |
| A | Issuer and both mock publishers publish 0.80; HF 1.206 to 0.965 | [`6814c4ce…`](https://stellar.expert/explorer/testnet/tx/6814c4ce314cdd66972c242bd0d3164ff097b5c156a3112a26204f6e804c6e96) [`666f874e…`](https://stellar.expert/explorer/testnet/tx/666f874e56a24a7534e8b805156d7710de7d74ecf9482b6d36f70614cab874fe) [`bc411e24…`](https://stellar.expert/explorer/testnet/tx/bc411e2493560598e79bbf1c6c539c36623152395dde1a9385b7a091d7421e71) |
| A | Keeper starts the Dutch auction | [`fe89e8f1…`](https://stellar.expert/explorer/testnet/tx/fe89e8f1d4e006cf9181029676a43b865495069c6ed9793799dabfe2f5af8c99) |
| A | mallory bids: refused, `NotApprovedLiquidator` | simulated, no tx |
| A | Approved liquidator repays 325 tUSDC for 418.01 tTBILL (2.5% bonus); HF back to 1.123 | [`d1d7c463…`](https://stellar.expert/explorer/testnet/tx/d1d7c463c90ea0f67ca13cc4f6ec92d742214d3e577b96c73428415c8e4c4c5f) |
| B | carol deposits 1,000 tTBILL, borrows 650 tUSDC | [`b2189868…`](https://stellar.expert/explorer/testnet/tx/b218986823bed83dc1db8f3263032a41ab88cf518f9468bb1af14bebc009603c) [`52901e56…`](https://stellar.expert/explorer/testnet/tx/52901e56834588db6e9725786aad8a32f4180cb38bfee35cc0881dcc45c2f3ea) |
| B | Keeper starts the auction; nobody bids | [`510482b6…`](https://stellar.expert/explorer/testnet/tx/510482b6f14bba6c3026832dc98a21544145a7f18553c6b5f7706695aa33f16e) |
| B | Auction expires: all collateral goes to the redemption queue | [`306c5cf5…`](https://stellar.expert/explorer/testnet/tx/306c5cf5ac699f97828a967538ba9507741c110908b1b2bf51f08c8d37c12840) |
| B | Issuer settles the claim for 796 tUSDC: debt repaid, carol gets 145.99 tUSDC | [`e7fa8978…`](https://stellar.expert/explorer/testnet/tx/e7fa8978a09be55c725029d1a537b426b0dd0fa824ead17d182019096f8b5638) |
| C | dave deposits 1,000 tTBILL, borrows 650 tUSDC | [`c85d3e51…`](https://stellar.expert/explorer/testnet/tx/c85d3e5197a232c370f7afe99a4cbbb636f3e5f5c9ce02a638611a184a2ed6de) [`d9dc506c…`](https://stellar.expert/explorer/testnet/tx/d9dc506ce8b5c14cf8cd28db0659a79bdd6fc914dfd9b6419eaccba78d8db41a) |
| C | NAV back to 1.00 | [`6213a5dd…`](https://stellar.expert/explorer/testnet/tx/6213a5dd0740923ac044809c5289f52898b2a4ee03f5cd66e0b2dc801aa358c0) [`62b04a10…`](https://stellar.expert/explorer/testnet/tx/62b04a1041f253e3049152e467e73026476c322e267e93c4fd2090521141f697) [`c28d4916…`](https://stellar.expert/explorer/testnet/tx/c28d4916daad8c403d114070df38e6d3675154d2a5e33539da89636a28058c0c) |
| C | Issuer freezes dave | [`b4bebf2c…`](https://stellar.expert/explorer/testnet/tx/b4bebf2cde0cb3449178c7a822bc515d9c959e01b01f2dcd86a84343133828c7) |
| C | dave's next borrow: refused, `AccountFrozen` | simulated, no tx |
| C | Issuer claws back 1,000 tTBILL from the market | [`5fe55e9e…`](https://stellar.expert/explorer/testnet/tx/5fe55e9e1266edb7377d5d2e349b72d7b5686be7d7847b41f189e98e2a7127a4) |
| C | `reconcile`: the issuer bond repays 650 tUSDC; bond 5,000 to 4,349.99 | [`0f70a684…`](https://stellar.expert/explorer/testnet/tx/0f70a68482fbf6119ef386eb3f4863568333f3b43ac55fcb3ee51b18ca7d5ca6) |
| C | Issuer tops the bond back up | [`4c661556…`](https://stellar.expert/explorer/testnet/tx/4c6615562d8a2bac05ae82f9df19b0f23285c16160885aa103f728efdaa7429e) |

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
