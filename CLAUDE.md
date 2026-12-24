# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with
code in this repository.

Setup, the demo, the CI checks and the testnet operational notes are in
AGENTS.md:

@AGENTS.md

This file adds the commands missing there and how the pieces fit together.
`docs/contracts-spec.md` is the full contract spec; `README.md` has the demo
scenarios and known limitations.

## More commands

```bash
cargo test -p credit-market                  # one contract
cargo test -p credit-market first_supply     # tests whose name contains "first_supply"
npm run lint --workspace app
```

The generated clients in `app-lib/clients/` are gitignored, and `app` imports
their compiled `dist/`. Generate and build them (see Checks in AGENTS.md) in a
fresh checkout or worktree, and again after changing a contract's public
interface, so the app is type-checked against the new one.

- There are no frontend unit tests. `e2e/` is left over from the Scaffold
  template: it is not in CI, and its smoke test looks for a `/debug` link and a
  connect button on `/` that this app doesn't have.
- The pre-commit hook runs ESLint and Prettier on staged files in `app/` only
  (`lint-staged` in `app/package.json`). `npm install` at the repo root sets it
  up; it skips itself where `node_modules` is missing. A few older files aren't
  formatted yet, so a small edit to one can bring a larger diff.
- CI doesn't run Prettier. Outside `app/`, format what you touch with
  `npx prettier --write <files>`; `npm run format` also rewrites unrelated
  files.

## Contracts

One isolated market: tTBILL collateral in, tUSDC debt out, one issuer. Four
deployed contracts share the `moku-types` library (units, rounding math, TTL
helpers, and the client traits and error enums they call each other with):

- **credit-market** is the hub and is also the mkUSDC share token. It copies no
  risk params: on each call it reads them, the bond status and the liquidator
  allowlist from **issuer-registry**, and prices from **guard-oracle**.
  `guards.rs` holds the checks, `health.rs` and `interest.rs` the math.
- **redemption-queue** receives collateral nobody bid on. The market looks up
  its address in the registry at `expire_auction`. The queue calls back
  `on_redemption_settled` when the issuer pays (`settle`) or the bond does
  (`force_settle`).
- **issuer-registry** holds the issuer's bond. Only the admin-wired market and
  queue can draw it, and only into the market.

Two roles that are easy to mix up: the **owner** (`#[only_owner]`) is the Moku
admin; the **issuer** is a separate account that may only move risk params in
the safer direction.

Rules to keep when editing:

- Fixed point: tokens 7 decimals, prices 14, ratios in bps, borrow index and
  share price 1e12, health factor 1e7. Always round against the user, with
  `mul_div_floor` / `mul_div_ceil`.
- Market functions that change debt or cash start with `accrue_now`, which
  writes `MarketState` even when nothing accrued. Repayments transfer exactly
  the signed amount and then refund the rest. Both keep a transaction valid when
  interest accrues between simulation and execution; "optimizing" either one
  breaks it on testnet.
- All collateral sits in one market balance, so a clawback doesn't say whose
  tTBILL was taken. Until `reconcile` books it, anything that moves collateral
  out must fail with `ClawbackPending`.
- Repay is never blocked, whether by a pause, a freeze or a missing price.
- Liquidation paths use `not_frozen_for_liquidation`, not `not_frozen`: a
  borrower can remove their own trustline, and that must not block a
  liquidation.
- Read persistent entries through the `moku_types::storage` helpers, which
  extend their TTL.
- `///` comments on contract functions and types end up in the Wasm, so keep
  them short; put rationale in `//`.
- The market and queue tests register the real other contracts natively (hence
  `rlib` next to `cdylib`). Each `test.rs` has a `setup()` that wires
  everything; start new tests from it.

Section 8 of the spec lists where the code differs from the earlier sections and
why, by version. Where they disagree, section 8 is right. Add to it when you
change contract behaviour.

The contracts can't be upgraded in place: a change goes live only through
`npm run testnet:deploy`, which creates new contract IDs.

## Frontend

`app/CLAUDE.md` covers the app's data flow, wallet handling, faucet and styles.

The app repeats some contract logic by hand, and nothing checks that the copies
match. Update them together:

| Contract change                           | Also update                                                                                             |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| Error codes                               | `app/src/lib/errors.ts`, `ORACLE_ERROR` in `app/src/lib/oracle.ts`, `err_name` in `scripts/demo/lib.sh` |
| Health factor, LTV, liquidation price     | `app/src/lib/risk.ts`                                                                                   |
| Interest curve, utilization, total assets | `app/src/lib/rates.ts`, `useMarket` in `app/src/data/protocol.ts`                                       |
| Auction bonus, bid payout                 | `app/src/lib/auction.ts`                                                                                |
| Event names or topics                     | `app/src/data/activity.ts`                                                                              |
