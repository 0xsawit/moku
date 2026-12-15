# Moku

Issuer-aware RWA credit on Stellar testnet. Built with [Scaffold Stellar](https://scaffoldstellar.org) for Stellar Hacks: Full Orbit.

## Layout

| Path | What |
| --- | --- |
| `contracts/guard-oracle` | Price + NAV feed with staleness and deviation guards (stub) |
| `contracts/issuer-registry` | Issuer status and per-asset policy (stub) |
| `contracts/credit-market` | Borrow tUSDC against tTBILL collateral (stub) |
| `contracts/redemption-queue` | Queued tTBILL redemptions (stub) |
| `app/` | React + Vite frontend |
| `app-lib/` | Shared frontend lib; generated contract clients land in `app-lib/clients/` |
| `scaffold.yml` | Which contracts to build, deploy and generate clients for, per network |

## Requirements

- Rust (toolchain pinned in `rust-toolchain.toml`) with the `wasm32v1-none` target
- Stellar CLI 30.x and the scaffold plugin: `cargo install --locked stellar-scaffold-cli`
- Node 22.12+ and npm
- Docker (for the local Stellar network)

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
