# Moku

Issuer-aware RWA credit on Stellar testnet. Built with [Scaffold Stellar](https://scaffoldstellar.org) for Stellar Hacks: Full Orbit.

## Layout

| Path | What |
| --- | --- |
| `contracts/moku-types` | Shared units, fixed-point math, SEP-40 types and cross-contract interfaces (library, not deployed) |
| `contracts/guard-oracle` | USDC/USD median of Reflector + RedStone + Chainlink; tTBILL from issuer NAV + 2 publishers; staleness, deviation, quorum and market-hours guards; SEP-40 read surface |
| `contracts/issuer-registry` | Issuer bond (tUSDC), liquidator allowlist, risk params (issuer can only make them safer) |
| `contracts/credit-market` | Supply tUSDC for mkUSDC shares, lock tTBILL, borrow / repay, kinked interest, per-position freeze |
| `contracts/redemption-queue` | Queued tTBILL redemptions (stub, next PR) |
| `scripts/testnet/` | Deploy + seed testnet, refresh prices, run the first borrow |
| `deployments/` | Testnet contract IDs and tx hashes |
| `app/` | React + Vite frontend |
| `app-lib/` | Shared frontend lib; generated contract clients land in `app-lib/clients/` |
| `scaffold.yml` | Which contracts to build, deploy and generate clients for, per network |

## Requirements

- Rust (toolchain pinned in `rust-toolchain.toml`) with the `wasm32v1-none` target
- Stellar CLI 30.x and the scaffold plugin: `cargo install --locked stellar-scaffold-cli`
- Node 22.12+ and npm
- Docker (for the local Stellar network)

## Testnet deployment

Live on Stellar testnet (`deployments/testnet.json`, tx hashes in `deployments/testnet-txs.log`):

| Contract | ID |
| --- | --- |
| guard-oracle | [`CCVSYSGN2CS4AHJ3ZEG67G2WFJSI5PDDEOZUBCWODY63FLCH77FSNZHB`](https://stellar.expert/explorer/testnet/contract/CCVSYSGN2CS4AHJ3ZEG67G2WFJSI5PDDEOZUBCWODY63FLCH77FSNZHB) |
| issuer-registry | [`CBB2FAZ4L2C2UPPSPJ6BG5VKLHBEO5BCUXFGWL743JGRK6GCFGG5II6K`](https://stellar.expert/explorer/testnet/contract/CBB2FAZ4L2C2UPPSPJ6BG5VKLHBEO5BCUXFGWL743JGRK6GCFGG5II6K) |
| credit-market (mkUSDC) | [`CDLWLGZUKFNDCUB5UX5MZP6M6S7TTRJCLYFA2TBOQRTSYLLRHSCJUOPV`](https://stellar.expert/explorer/testnet/contract/CDLWLGZUKFNDCUB5UX5MZP6M6S7TTRJCLYFA2TBOQRTSYLLRHSCJUOPV) |
| redemption-queue (stub) | [`CBE4FII3U64BJFBUXXXM7KZ6ZN4GPRT76BVDQFYAR462TW46W4WGHLEX`](https://stellar.expert/explorer/testnet/contract/CBE4FII3U64BJFBUXXXM7KZ6ZN4GPRT76BVDQFYAR462TW46W4WGHLEX) |
| tTBILL SAC (auth required, revocable, clawback) | [`CCFCOWKL6NHRTE4DJ2GPADUNRK2VDEGVH3TAMN5TU24EOGGN5KYU7JST`](https://stellar.expert/explorer/testnet/contract/CCFCOWKL6NHRTE4DJ2GPADUNRK2VDEGVH3TAMN5TU24EOGGN5KYU7JST) |
| tUSDC SAC (**mock**, self-minted) | [`CBQWV3ZHCMVROIIHLIWKBUPTGNDIVTSQ2MGH4TQXYSQRXU4ZZB63EWO5`](https://stellar.expert/explorer/testnet/contract/CBQWV3ZHCMVROIIHLIWKBUPTGNDIVTSQ2MGH4TQXYSQRXU4ZZB63EWO5) |

First end-to-end borrow (2026-12-15): alice locked 1,000 tTBILL and borrowed 650 tUSDC
([tx](https://stellar.expert/explorer/testnet/tx/560acbe365a4933755d1b188cef2e53f60be80a6ef50d557a4c0b01db8e2c62a)),
health factor 1.21. USDC/USD came from the median of the real Reflector, RedStone and
Chainlink testnet feeds; tTBILL from the issuer NAV (the US market was closed, so NAV - 2%).

What is mocked: tUSDC is our own asset (we can't mint Circle's testnet USDC), and the two
tTBILL price publishers next to the issuer NAV are keys we control.

### Run it yourself

Needs the Stellar CLI 30.x, Rust and Node. Creates `moku-*` keys funded by Friendbot.

```bash
npm run testnet:deploy    # deploy + seed everything, writes deployments/testnet.json
npm run testnet:borrow    # alice deposits 1,000 tTBILL and borrows 650 tUSDC
npm run testnet:prices    # re-publish the tTBILL NAV (needed at least every 26 h)
```

## Commands

```bash
npm install                 # JS deps
cargo test                  # contract unit tests
stellar contract build      # build all contracts to Wasm
stellar scaffold build      # start local network, deploy, generate TS clients
npm start                   # watch contracts + run the Vite dev server
```

## Version notes

- `soroban-sdk` is pinned to **28.0.0**, which also lets us use OpenZeppelin `stellar-*` 0.8.0 (workspace deps `stellar-access`, `stellar-macros`, `stellar-tokens`). `stellar-scaffold` 0.0.34 builds with an embedded stellar-cli 28.1, and soroban-sdk 30 refuses to build under CLI < 30. OpenZeppelin `stellar-*` 0.8.0 also needs soroban-sdk ^28.
- The package manager is **npm**. With pnpm, scaffold's client codegen runs `pnpm install` inside `target/`, which pnpm treats as part of the root workspace, so the generated clients fail to build.
