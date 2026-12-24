# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with
code in this repository.

The Moku web app: a landing page plus the Borrow, Lend, Issuer, Liquidate and
Oracle workspaces. Paths below are relative to `app/`. The root `CLAUDE.md`
covers the contracts and lists which app files copy contract logic.

## Commands

```bash
npx vite            # http://localhost:5173; needs the generated clients
npm run lint
npm run build       # type-checks (tsc -b), then builds
```

- `npm run dev` and `npm start` also run `stellar scaffold watch`, which
  rebuilds and redeploys contracts. For the testnet app run Vite alone.
- A `Cannot find module` error for `credit-market`, `guard-oracle`,
  `issuer-registry`, `redemption-queue` or `app-lib/clients` means the contract
  clients aren't generated or built. The commands are under Checks in the root
  `AGENTS.md`.
- There are no unit tests. Check changes in the browser: `?watch=G…` on any
  workspace shows that account read-only, without a wallet (`README.md` has
  example links).

## Network and contract IDs

The app only works on testnet. `src/config/deployment.ts` imports
`../deployments/testnet.json`, and `src/lib/contracts.ts` builds every client
from those IDs. The RPC URL and passphrase come from the generated clients,
through `@stellar-scaffold/app-lib/env`.

Import app-lib by subpath (`/env`, `/format`, `/wallet`), not from its root,
which pulls the wallet kit into the bundle.

## Data flow

- **Reads:** `reader` → `view()` (`src/lib/call.ts`) → React Query hooks in
  `src/data/` → one `use*` hook per page (such as
  `src/pages/borrow/useBorrower.ts`) that combines them.
- **Writes:** `useTx().run()` builds the call with `clientsFor(address)`, stops
  before the wallet opens if the simulation failed, shows a toast and
  invalidates queries. Query keys are in `src/data/protocol.ts`.
- **Errors:** `src/lib/errors.ts` turns contract error codes into sentences. It
  finds the contract that raised the code from the diagnostic events, because
  the generated clients name it with the called contract's enum.
- **Lists** such as borrowers, liquidators and price history are rebuilt from
  contract events, which the RPC keeps for about a week, plus the demo accounts
  (`src/data/activity.ts`).
- **Amounts** are `bigint` in the contracts' fixed-point units
  (`src/lib/units.ts`). Keep them `bigint` where the result must match the
  contract; use numbers only for display.

## Shell and wallet

`WalletProvider` wraps only the workspace routes (`WorkspaceShell`), so the
landing page never starts the wallet kit. Outside them `useWallet` returns only
its defaults. Before signing, `useTx` calls `ensureWallet()`, which handles a
wallet that is on the wrong network or has stopped answering.

Pages are lazy-loaded through `src/routes.ts`, which also holds the menu and the
preloaders. A new workspace needs an entry there and a route in `src/App.tsx`.

## Faucet

`server/faucet.ts` signs with the issuer keys from the server environment
(`FAUCET_*`, set in `app/.env` for development). It runs on Vercel through
`api/faucet.ts` and in development through a middleware in `vite.config.ts`.

- Never give a secret the `PUBLIC_` prefix: Vite exposes those to the browser.
- Keep the `.js` extension on the import in `api/faucet.ts`; Vercel needs it.

## Styles

The theme is dark only. Colours and tokens are in `src/styles/theme.css`, shared
classes (`.glass`, `.panel`, `.btn`, `.badge`, …) in `src/styles/ui.css`, and
page layout in CSS modules next to each page. Page transitions use React's
`<ViewTransition>` with the classes in `src/styles/motion.css`; new animations
must respect `prefers-reduced-motion`, as the existing ones do.
