# Moku contract interface spec

Status: **draft v0.1 (2026-12-15)**, interface only, no implementation. Items marked
**[OPEN]** need a decision from Harun before code is written; items marked
**[VERIFY]** depend on the testnet research (Reflector / RedStone / Chainlink feed
IDs and interfaces, tTBILL issuance).

Sources: build plan (Claude Doc "Rencana build"), PRD EN (Claude Doc "PRD: Moku"),
contract stubs in `contracts/*`.

Toolchain constraints (from PR #1): `soroban-sdk = 28`, OpenZeppelin `stellar-access`,
`stellar-macros`, `stellar-tokens` 0.8. Every contract keeps OZ `Ownable`
(`#[only_owner]`); the owner is the **Moku admin** (deployer), never the issuer.

---

## 0. Overview

```
              publish_nav / publish            ┌──────────────────┐
  Issuer ──────────────────────────────────────▶   guard-oracle   │◀── Reflector (SEP-40)
  (G...)        register, bond, liquidators     │  median + guards │◀── RedStone / Chainlink adapters [VERIFY]
     │  ─────────────────────────────┐          └────────▲─────────┘
     │                               ▼                   │ safe_price()
     │                     ┌──────────────────┐          │
     │  set_authorized /   │  issuer-registry │◀─────────┤ is_liquidator(), risk_params(),
     │  clawback (SAC)     │ bond, allowlist, │          │ bond_ok(), draw_bond()
     │                     │ risk params      │          │
     │                     └──────────────────┘   ┌──────┴───────────┐
     ├───────────────── settle() ───────────────▶ │  credit-market   │◀── supplier, borrower,
     │                     ┌──────────────────┐   │ supply / borrow  │    keeper, liquidator
     │                     │ redemption-queue │◀──│ auction / recon. │
     │                     │  claims, settle  │──▶│ on_redemption_   │
     │                     └──────────────────┘   │   settled()      │
     ▼                                            └──────────────────┘
  tTBILL SAC (AUTH_REQUIRED | AUTH_REVOCABLE | AUTH_CLAWBACK_ENABLED)      tUSDC SAC (mock)
```

One isolated market: **tTBILL collateral in, tUSDC debt out, one issuer.**

### Who calls what

| Actor | Contract calls |
|---|---|
| Moku admin (owner) | `__constructor`, `set_*` wiring, oracle source config, pause |
| Issuer | registry `register_issuer`, `post_bond`, `set_liquidator`, `set_risk_params`; oracle `publish_nav`; queue `settle`; SAC `set_authorized`, `clawback` (outside Moku) |
| Mock publishers | oracle `publish` |
| Supplier | market `supply`, `withdraw_supply` |
| Borrower | market `deposit_collateral`, `borrow`, `repay`, `withdraw_collateral` |
| Anyone / keeper | market `start_auction`, `expire_auction`, `reconcile`, `accrue` |
| Approved liquidator | market `bid` |

---

## 1. Shared conventions

### Units and fixed point

| Quantity | Type | Scale |
|---|---|---|
| Token amounts (tTBILL, tUSDC) | `i128` | 7 decimals (classic assets) |
| Prices (USD per 1 whole token) | `i128` | **14 decimals** (same as Reflector; `decimals() = 14`) |
| Ratios (LTV, threshold, haircut, fees) | `u32` | basis points, 10_000 = 100% |
| Interest index | `i128` | 1e12 ("RAY12"), starts at 1e12 |
| Timestamps | `u64` | seconds, `env.ledger().timestamp()` |

Rounding: always **against the user** (debt rounds up, collateral value / shares
out round down).

### Shared types (crate `moku-types`, proposed new workspace crate)

```rust
// SEP-40 compatible
#[contracttype] pub enum Asset { Stellar(Address), Other(Symbol) }
#[contracttype] pub struct PriceData { pub price: i128, pub timestamp: u64 }

#[contracttype] pub struct RiskParams {
    pub max_ltv_bps: u32,              // 7000
    pub liq_threshold_bps: u32,        // 8000
    pub close_factor_bps: u32,         // 5000
    pub max_bonus_bps: u32,            // 500
    pub auction_window_secs: u64,      // 1800 (demo 120)
    pub redemption_fee_bps: u32,       // 50
    pub borrow_cap: i128,              // 100_000e7 (demo 10_000e7)
    pub min_bond: i128,                // 50_000e7 (demo 5_000e7) [OPEN: PRD says "proposed"]
}
```

### Storage tiers

- **instance**: config and small singletons (addresses, params, totals).
- **persistent**: per-user / per-id records (positions, supplier shares, claims, liquidators).
- **temporary**: not used (nothing may expire silently).

Every persistent write bumps TTL (`extend_ttl`) to ~30 days; instance TTL is bumped on
every call.

### Events

Soroban events with `#[contractevent]` (SDK 28). Topic 0 = event name (`Symbol`),
topic 1 = main address/id when present, data = struct. Listed per contract below.

---

## 2. guard-oracle

Purpose: return a manipulation-resistant USD price per asset, or **refuse**.
Implements the SEP-40 read interface so Blend (stretch) or any SEP-40 consumer can use it.

### Config types

```rust
#[contracttype] pub enum SourceKind {
    Sep40   { contract: Address, asset: Asset },          // Reflector
    RedStone{ contract: Address, feed_id: Symbol },       // [VERIFY] push feed read fn
    Chainlink{ proxy: Address },                          // [VERIFY] latest_round shape
    Push    { publisher: Address, is_nav: bool },         // issuer NAV + mock publishers
}

#[contracttype] pub struct SourceCfg { pub id: u32, pub kind: SourceKind, pub max_age_secs: u64 }

#[contracttype] pub struct AssetCfg {
    pub sources: Vec<SourceCfg>,
    pub quorum: u32,               // 2
    pub max_deviation_bps: u32,    // 200
    pub closed_haircut_bps: u32,   // 200
    pub hours: Option<MarketHours>,// None = always open (XLM, USDC)
    pub fixed_price: Option<i128>, // e.g. tUSDC pinned at 1.0 [OPEN]
}

#[contracttype] pub struct MarketHours {
    pub open_secs_utc: u32,   // seconds after 00:00 UTC, e.g. 13:30 = 48_600
    pub close_secs_utc: u32,  // e.g. 20:00 = 72_000
    pub weekdays_mask: u8,    // bit0 = Monday ... 0b0001_1111 = Mon-Fri
    pub force_closed: bool,   // issuer switch for holidays / incidents
}

#[contracttype] pub struct SourceReading {
    pub id: u32, pub price: Option<i128>, pub timestamp: u64,
    pub status: SourceStatus,               // Used | Stale | Deviant | Missing | Error
}
#[contracttype] pub struct PriceDetail {
    pub price: i128, pub timestamp: u64, pub market_open: bool,
    pub used: u32, pub readings: Vec<SourceReading>,
}
```

Which sources per asset (proposal, matches the PRD mock table):

| Asset | Sources | Quorum |
|---|---|---|
| tTBILL | issuer NAV (Push, nav) + mock publisher A + mock publisher B | 2 of 3 [OPEN] |
| XLM (proof that real adapters work) | Reflector + RedStone + Chainlink | 2 of 3 |
| tUSDC | fixed 1.00 USD | n/a |

### Storage

| Key | Tier | Value |
|---|---|---|
| `Owner` (OZ) | instance | Moku admin |
| `AssetCfg(Asset)` | persistent | `AssetCfg` |
| `AssetAdmin(Asset)` | persistent | `Address` allowed to change hours / NAV publisher (the issuer) |
| `Pushed(Asset, u32 source_id)` | persistent | `PriceData` |
| `Assets` | instance | `Vec<Asset>` |

### Functions

```rust
fn __constructor(e, owner: Address);

// --- admin (only_owner) ---
fn set_asset(e, asset: Asset, cfg: AssetCfg, asset_admin: Address);
fn remove_asset(e, asset: Asset);

// --- asset admin (issuer) ---
fn set_market_hours(e, asset: Asset, hours: MarketHours);       // asset_admin.require_auth()
fn set_force_closed(e, asset: Asset, closed: bool);              // asset_admin.require_auth()
fn set_publisher(e, asset: Asset, source_id: u32, publisher: Address);

// --- publishers ---
fn publish(e, publisher: Address, asset: Asset, source_id: u32, price: i128, timestamp: u64);
//   publisher.require_auth(); timestamp <= now and > last pushed; price > 0
// NAV is just `publish` on the source flagged is_nav (no separate fn needed).

// --- reads used by credit-market ---
fn safe_price(e, asset: Asset) -> Result<PriceData, OracleError>;
fn price_detail(e, asset: Asset) -> PriceDetail;   // never errors; for the Oracle monitor UI
fn is_market_open(e, asset: Asset) -> bool;

// --- SEP-40 surface (thin wrappers) ---
fn base(e) -> Asset;                  // Asset::Other("USD")
fn assets(e) -> Vec<Asset>;
fn decimals(e) -> u32;                // 14
fn resolution(e) -> u32;              // 300
fn lastprice(e, asset: Asset) -> Option<PriceData>;   // = safe_price().ok()
fn price(e, asset: Asset, timestamp: u64) -> Option<PriceData>;  // None (no history kept)
```

### `safe_price` algorithm

1. Load `AssetCfg`; `fixed_price` set → return it.
2. Read every source; mark `Missing` / `Error` (SEP-40 `None`, cross-call failed via `try_*`),
   or `Stale` (`now - ts > max_age_secs`).
3. If market **closed** (`hours` set and outside window, or `force_closed`):
   take the latest NAV reading, require age <= NAV closed max age **[OPEN]**,
   return `nav * (10_000 - closed_haircut_bps) / 10_000`. No quorum needed.
4. If open: median of fresh readings; drop readings with
   `|p - median| * 10_000 / median > max_deviation_bps` (`Deviant`); recompute median
   of the rest.
5. `used < quorum` → `Err(QuorumNotMet)`. Otherwise return median, timestamp = oldest used.

Cross-contract calls use `try_` client variants so one broken feed can't revert the oracle.

### Events

| Event | Topics | Data |
|---|---|---|
| `price_pushed` | asset, source_id | price, timestamp |
| `asset_set` | asset | cfg |
| `hours_set` | asset | MarketHours |

### Errors (`OracleError`, `#[contracterror]`)

| Code | Name |
|---|---|
| 1 | `AssetNotSupported` |
| 2 | `QuorumNotMet` |
| 3 | `NavStale` |
| 4 | `NotPublisher` |
| 5 | `InvalidPrice` |
| 6 | `TimestampInFuture` |
| 7 | `TimestampNotIncreasing` |
| 8 | `UnknownSource` |

---

## 3. issuer-registry

Purpose: what the issuer controls (allowlisted liquidators, risk params, redemption
queue), and the issuer's **USDC bond** that repays debt after a clawback.

### Types

```rust
#[contracttype] pub struct IssuerInfo {
    pub issuer: Address,           // classic issuer account G... (signs)
    pub asset: Address,            // tTBILL SAC address
    pub name: String,
    pub redemption_queue: Address,
    pub active: bool,
}
```

### Storage

| Key | Tier | Value |
|---|---|---|
| `Owner` (OZ) | instance | Moku admin |
| `BondToken` | instance | tUSDC SAC |
| `Issuer(Address asset)` | persistent | `IssuerInfo` |
| `Bond(Address asset)` | persistent | `i128` |
| `Params(Address asset)` | persistent | `RiskParams` |
| `Liquidator(Address asset, Address who)` | persistent | `bool` |
| `Market(Address asset)` | persistent | `Address` credit-market allowed to draw the bond |

Keyed by **collateral asset**, so one registry can serve many issuers later.

### Functions

```rust
fn __constructor(e, owner: Address, bond_token: Address);

// --- admin ---
fn set_market(e, asset: Address, market: Address);          // only_owner
fn set_active(e, asset: Address, active: bool);             // only_owner (kill switch)

// --- issuer ---
fn register_issuer(e, issuer: Address, asset: Address, name: String,
                   redemption_queue: Address, params: RiskParams, bond: i128);
//   issuer.require_auth(); checks issuer == SAC admin of `asset` [VERIFY: read SAC admin()]
//   transfers `bond` tUSDC issuer -> registry; bond >= params.min_bond
fn post_bond(e, asset: Address, amount: i128);              // top up, anyone may pay? [OPEN] proposal: issuer only
fn withdraw_bond(e, asset: Address, amount: i128);          // issuer; only excess above min_bond
fn set_risk_params(e, asset: Address, params: RiskParams);  // issuer; validates ranges
fn set_liquidator(e, asset: Address, who: Address, allowed: bool); // issuer
fn set_redemption_queue(e, asset: Address, queue: Address); // issuer

// --- market-only ---
fn draw_bond(e, asset: Address, amount: i128, to: Address) -> i128;
//   Market(asset).require_auth(); pays min(amount, bond); returns paid amount

// --- views ---
fn issuer_info(e, asset: Address) -> IssuerInfo;
fn risk_params(e, asset: Address) -> RiskParams;
fn is_liquidator(e, asset: Address, who: Address) -> bool;
fn bond_balance(e, asset: Address) -> i128;
fn bond_ok(e, asset: Address) -> bool;                      // active && bond >= min_bond
```

Param validation in `set_risk_params`: `max_ltv < liq_threshold <= 9500`,
`close_factor in 1..=10_000`, `max_bonus <= 2000`, `auction_window >= 60`,
`redemption_fee <= 500`. **[OPEN]** Should the issuer be able to change risk params
at all while loans are open (PRD says issuer sets them)? Proposal: yes, but
`max_ltv` / `liq_threshold` can only be *lowered* by the issuer; raising needs admin.

### Events

| Event | Topics | Data |
|---|---|---|
| `issuer_registered` | asset, issuer | name, bond |
| `bond_posted` | asset | amount, new_balance |
| `bond_withdrawn` | asset | amount, new_balance |
| `bond_drawn` | asset, to | amount, new_balance |
| `liquidator_set` | asset, who | allowed |
| `params_set` | asset | RiskParams |

### Errors (`RegistryError`)

| Code | Name |
|---|---|
| 1 | `AlreadyRegistered` |
| 2 | `NotRegistered` |
| 3 | `NotAssetIssuer` |
| 4 | `BondBelowMinimum` |
| 5 | `InvalidParams` |
| 6 | `NotMarket` |
| 7 | `InsufficientBond` |
| 8 | `IssuerInactive` |

---

## 4. credit-market

Purpose: isolated lending vault. Suppliers lend tUSDC, borrowers lock tTBILL and borrow
tUSDC. Holds the Dutch auction, redemption fallback and circuit breaker.

### Types

```rust
#[contracttype] pub enum PositionStatus {
    Active,
    InAuction,       // auction running
    InRedemption,    // collateral sent to queue, waiting for issuer settle
    Impaired,        // frozen or clawed back; normal actions blocked
    Closed,
}

#[contracttype] pub struct Position {
    pub collateral: i128,        // tTBILL booked for this borrower
    pub debt_shares: i128,       // debt = debt_shares * borrow_index / 1e12
    pub status: PositionStatus,
}

#[contracttype] pub struct Auction {
    pub start: u64,
    pub end: u64,                  // start + auction_window
    pub max_repay: i128,           // close_factor * debt at start
    pub repaid: i128,
}

#[contracttype] pub struct MarketState {
    pub total_supply_shares: i128,
    pub total_debt_shares: i128,
    pub borrow_index: i128,        // 1e12
    pub supply_index: i128,        // 1e12, or derive from cash + debt [see OPEN shares]
    pub cash: i128,                // tUSDC held for lending
    pub reserves: i128,
    pub booked_collateral: i128,   // sum of Position.collateral
    pub last_accrual: u64,
}

#[contracttype] pub struct RateModel {   // kinked utilization curve [OPEN: values]
    pub base_bps: u32, pub slope1_bps: u32, pub kink_bps: u32,
    pub slope2_bps: u32, pub reserve_factor_bps: u32,
}

#[contracttype] pub struct Account {   // view for UI
    pub collateral: i128, pub debt: i128,
    pub collateral_value: i128, pub borrow_limit: i128,
    pub health_factor: i128,          // 1e7 scale, i128::MAX if no debt
    pub liquidation_price: i128,      // 14 decimals
    pub status: PositionStatus,
}
```

### Storage

| Key | Tier | Value |
|---|---|---|
| `Owner` (OZ) | instance | Moku admin |
| `Config` | instance | collateral SAC, debt SAC, oracle, registry, redemption queue, `RateModel` |
| `State` | instance | `MarketState` |
| `Paused` | instance | `bool` |
| `Position(Address)` | persistent | `Position` |
| `SupplyShares(Address)` | persistent | `i128` |
| `Auction(Address borrower)` | persistent | `Auction` |
| `RedemptionClaim(u64 claim_id)` | persistent | `Address` borrower |

Risk params are **not** copied; they are read from `registry.risk_params(collateral)`
on each call (one extra cross-call, keeps the issuer the source of truth).

### Functions

```rust
fn __constructor(e, owner: Address, collateral: Address, debt: Address,
                 oracle: Address, registry: Address, rate: RateModel);

// --- admin ---
fn set_rate_model(e, rate: RateModel);    // only_owner
fn set_paused(e, paused: bool);           // only_owner, blocks supply/borrow only
fn claim_reserves(e, to: Address, amount: i128);

// --- supplier ---
fn supply(e, from: Address, amount: i128) -> i128;           // returns shares
fn withdraw_supply(e, to: Address, shares: i128) -> i128;    // returns tUSDC; limited by cash

// --- borrower ---
fn deposit_collateral(e, from: Address, amount: i128);
fn withdraw_collateral(e, to: Address, amount: i128);        // HF must stay >= 1 after
fn borrow(e, borrower: Address, amount: i128);
fn repay(e, from: Address, on_behalf: Address, amount: i128) -> i128; // returns repaid (capped at debt)

// --- liquidation (anyone triggers, allowlist buys) ---
fn start_auction(e, borrower: Address);        // anyone; requires HF < 1
fn current_bonus_bps(e, borrower: Address) -> u32;
fn bid(e, liquidator: Address, borrower: Address, repay: i128) -> i128; // returns tTBILL out
fn expire_auction(e, borrower: Address) -> u64; // anyone; after end; returns claim_id

// --- redemption callback ---
fn on_redemption_settled(e, claim_id: u64, usdc_amount: i128);   // queue.require_auth()

// --- circuit breaker ---
fn reconcile(e, borrower: Address);           // anyone; see below

// --- keeper / views ---
fn accrue(e);
fn account(e, who: Address) -> Account;
fn state(e) -> MarketState;
fn utilization_bps(e) -> u32;
fn rates(e) -> (u32, u32);                     // (borrow APR bps, supply APR bps)
fn auction(e, borrower: Address) -> Option<Auction>;
```

### Guards applied by every state-changing function

1. `accrue()` first (updates `borrow_index`, `reserves`).
2. **Circuit breaker**: `collateral_sac.authorized(market)` must be `true`; for actions by
   or for a borrower, `collateral_sac.authorized(borrower)` must be `true`
   (`MarketFrozen` / `AccountFrozen`). Exceptions: `repay` is always allowed (paying
   debt is never bad); `reconcile` and `on_redemption_settled` skip it.
3. `registry.bond_ok(collateral)` required for `deposit_collateral` and `borrow`
   (PRD: "no new tTBILL collateral until the issuer tops up").
4. Price via `oracle.safe_price(Stellar(collateral))`; if it errors, `borrow`,
   `withdraw_collateral`, `start_auction`, `bid` revert with `OracleUnavailable`.
   `repay`, `deposit_collateral`, `supply` don't need a price.
5. Status gate: only `Active` positions can borrow / withdraw; `InAuction` can only be
   repaid or bid on; `InRedemption` / `Impaired` only by their own flows.

### Formulas

```
collateral_value = collateral * price / 1e14                    (tUSDC, 7 dp)
borrow_limit     = collateral_value * max_ltv_bps / 10_000
HF               = collateral_value * liq_threshold_bps / 10_000 * 1e7 / debt
liquidation_px   = debt * 1e14 * 10_000 / (collateral * liq_threshold_bps)
bonus_bps(t)     = max_bonus_bps * min(t - start, window) / window     (linear 0 -> 5%)
tTBILL out (bid) = repay * (10_000 + bonus_bps) / 10_000 * 1e14 / price
```

`bid` rules: `liquidator.require_auth()`; `registry.is_liquidator(collateral, liquidator)`
(`NotApprovedLiquidator`); `collateral_sac.authorized(liquidator)` (otherwise the SAC
transfer would fail anyway, checked first for a clean error); `repay <= max_repay - repaid`;
tTBILL out capped at position collateral. Auction closes when `repaid == max_repay`
or HF >= 1 after the bid → status back to `Active`.

`expire_auction`: after `end`, still HF < 1 and `repaid < max_repay`. Moves **all** of the
borrower's collateral to `redemption_queue.enqueue(...)`, freezes the debt amount
(no more interest), status `InRedemption`. **[OPEN]** all collateral vs only the
unfilled part.

`on_redemption_settled(claim_id, usdc)`: repay debt from `usdc`; surplus → borrower;
shortfall → `registry.draw_bond(...)` **[OPEN]**, else socialized as bad debt; status `Closed`.

### `reconcile(borrower)` and clawback attribution  **[OPEN, main decision]**

Collateral of all borrowers sits in **one** market balance, so a clawback from the
market address does not say *whose* tTBILL was taken. Detection is easy
(`sac.balance(market) < booked_collateral`), attribution is not. Options:

- **A. Freeze-first rule (recommended).** `reconcile(borrower)` is valid only when
  `authorized(borrower) == false` and a shortfall exists. Shortfall is attributed to
  that frozen borrower: `taken = min(shortfall, position.collateral)`. No extra issuer
  call; matches demo C (freeze, then clawback, then reconcile).
- **B. Issuer declares.** Issuer calls `registry.declare_clawback(asset, borrower, amount)`
  in the same tx as the SAC clawback; `reconcile` trusts the declaration.
- **C. Per-borrower escrow contract.** Each borrower's collateral in its own sub-account
  contract; clawback targets it directly. Exact, but more contracts and deploy cost.

After attribution (any option): `debt_to_cover = debt`, `paid = registry.draw_bond(collateral,
debt_to_cover, market)`, remaining collateral (if partial clawback) returned to the
borrower when unfrozen **[OPEN]**, `booked_collateral -= taken`, status `Impaired` → `Closed`
when fully covered. If bond can't cover: remaining debt becomes bad debt
(`BadDebt` event) and `bond_ok` turns false, blocking new borrows.

### Cross-contract calls

| From → To | Call | When |
|---|---|---|
| market → oracle | `safe_price(Stellar(tTBILL))` | borrow, withdraw, auction, bid, views |
| market → registry | `risk_params`, `bond_ok`, `is_liquidator`, `draw_bond` | most calls / bid / reconcile |
| market → tTBILL SAC | `authorized`, `balance`, `transfer` | guards, reconcile, move collateral |
| market → tUSDC SAC | `transfer` | supply, withdraw, borrow, repay, bid |
| market → queue | `enqueue` | expire_auction |
| queue → market | `on_redemption_settled` | issuer settle |
| registry → tUSDC SAC | `transfer` | bond in/out |
| oracle → Reflector / RedStone / Chainlink | `lastprice` / [VERIFY] | safe_price |

### Events

| Event | Topics | Data |
|---|---|---|
| `supply` | from | amount, shares |
| `withdraw_supply` | to | amount, shares |
| `collateral_in` | borrower | amount |
| `collateral_out` | borrower | amount |
| `borrow` | borrower | amount, debt_after, hf_after |
| `repay` | borrower, payer | amount, debt_after |
| `auction_started` | borrower, caller | debt, max_repay, end |
| `bid` | borrower, liquidator | repay, collateral_out, bonus_bps |
| `auction_closed` | borrower | repaid_total |
| `sent_to_redemption` | borrower | collateral, debt, claim_id |
| `redemption_settled` | borrower | usdc, surplus, shortfall |
| `clawback_detected` | borrower | taken, debt_covered_by_bond |
| `bad_debt` | borrower | amount |
| `accrued` | | borrow_index, reserves |

### Errors (`MarketError`)

| Code | Name |
|---|---|
| 1 | `Paused` |
| 2 | `InvalidAmount` |
| 3 | `MarketFrozen` (market address deauthorized on tTBILL) |
| 4 | `AccountFrozen` |
| 5 | `BondInsufficient` |
| 6 | `OracleUnavailable` |
| 7 | `ExceedsBorrowLimit` |
| 8 | `BorrowCapReached` |
| 9 | `InsufficientLiquidity` |
| 10 | `HealthFactorTooLow` (withdraw would make HF < 1) |
| 11 | `PositionHealthy` (start_auction on HF >= 1) |
| 12 | `AuctionActive` |
| 13 | `NoAuction` |
| 14 | `AuctionNotEnded` |
| 15 | `NotApprovedLiquidator` |
| 16 | `LiquidatorNotAuthorized` (SAC) |
| 17 | `RepayExceedsCloseFactor` |
| 18 | `WrongStatus` |
| 19 | `NoShortfall` |
| 20 | `BorrowerNotFrozen` (reconcile option A) |
| 21 | `NotQueue` |
| 22 | `UnknownClaim` |

---

## 5. redemption-queue

Purpose: hold collateral that no approved liquidator bought, until the issuer buys it
back in USDC at NAV minus fee.

### Types

```rust
#[contracttype] pub enum ClaimStatus { Pending, Settled }
#[contracttype] pub struct Claim {
    pub id: u64,
    pub market: Address,        // beneficiary contract
    pub borrower: Address,      // for display
    pub asset: Address,         // tTBILL
    pub amount: i128,           // tTBILL
    pub created: u64,
    pub status: ClaimStatus,
    pub paid: i128,             // tUSDC paid at settle
}
```

### Storage

| Key | Tier | Value |
|---|---|---|
| `Owner` (OZ) | instance | Moku admin |
| `Registry`, `Oracle`, `PayToken` | instance | addresses |
| `NextId` | instance | `u64` |
| `Claim(u64)` | persistent | `Claim` |
| `AllowedMarket(Address)` | persistent | `bool` |

### Functions

```rust
fn __constructor(e, owner: Address, registry: Address, oracle: Address, pay_token: Address);
fn set_market(e, market: Address, allowed: bool);     // only_owner

fn enqueue(e, market: Address, borrower: Address, asset: Address, amount: i128) -> u64;
//   market.require_auth() and AllowedMarket; tTBILL already transferred in by market
fn quote(e, claim_id: u64) -> i128;
//   amount * NAV * (10_000 - redemption_fee_bps) / 10_000; NAV from oracle
//   [OPEN] latest NAV reading vs oracle safe_price
fn settle(e, claim_id: u64);
//   issuer (registry.issuer_info(asset).issuer).require_auth()
//   pays quote() tUSDC issuer -> market, tTBILL queue -> issuer,
//   calls market.on_redemption_settled(claim_id, paid)
fn claim(e, claim_id: u64) -> Claim;
fn pending(e, asset: Address) -> Vec<u64>;            // small list, fine for demo
```

**[OPEN]** settle deadline: what if the issuer never settles? Proposal: after
`settle_deadline` (e.g. 3 days, demo 5 min) anyone can call `force_settle`, which
draws `quote()` from the issuer bond. Adds a strong guarantee for suppliers, small code.

### Events

| Event | Topics | Data |
|---|---|---|
| `enqueued` | claim_id, market | borrower, amount |
| `settled` | claim_id | paid, nav |

### Errors (`QueueError`)

| Code | Name |
|---|---|
| 1 | `NotMarket` |
| 2 | `UnknownClaim` |
| 3 | `AlreadySettled` |
| 4 | `NavUnavailable` |
| 5 | `NotIssuer` |

---

## 6. Borrow happy path (Dec 20 milestone)

Setup (once, scripted):

1. Issuer creates tTBILL with `AUTH_REQUIRED | AUTH_REVOCABLE | AUTH_CLAWBACK_ENABLED`, deploys its SAC. Admin mints tUSDC (mock SAC).
2. Admin deploys oracle, registry, queue, market (constructor args wire them together),
   `registry.set_market(tTBILL, market)`, `queue.set_market(market, true)`.
3. Admin `oracle.set_asset(tTBILL, {NAV + 2 mock publishers, quorum 2, ...}, issuer)`;
   `oracle.set_asset(tUSDC, fixed 1.0)`.
4. Issuer `registry.register_issuer(..., bond = 5_000 tUSDC)`.
5. Issuer SAC `set_authorized(market, true)`, `set_authorized(borrower, true)`,
   `set_authorized(queue, true)`; mints tTBILL to borrower.
6. Supplier `market.supply(10_000 tUSDC)`.
7. Issuer and mock publishers `oracle.publish(tTBILL, ...)` (NAV ~= 1.00).

Borrow:

```
Borrower            credit-market              tTBILL SAC      registry        guard-oracle      tUSDC SAC
   │ deposit_collateral(1000)                       │               │                │               │
   │──────────────────▶│ accrue()                    │               │                │               │
   │                   │ authorized(market/borrower)▶│               │                │               │
   │                   │ bond_ok(tTBILL) ───────────────────────────▶│                │               │
   │                   │ transfer(borrower→market) ▶│               │                │               │
   │                   │ emit collateral_in          │               │                │               │
   │ borrow(700)       │                             │               │                │               │
   │──────────────────▶│ accrue(); auth checks ─────▶│               │                │               │
   │                   │ risk_params(tTBILL) ───────────────────────▶│                │               │
   │                   │ safe_price(tTBILL) ────────────────────────────────────────▶│ median/quorum │
   │                   │ check 700 <= 1000*px*70%, cap, cash          │                │               │
   │                   │ mint debt shares                                                              │
   │                   │ transfer(market→borrower, 700) ─────────────────────────────────────────────▶│
   │                   │ emit borrow(hf=1.14)                                                          │
```

Done = both tx hashes on stellar.expert, `account(borrower)` shows debt 700, HF 1.14.

Minimum code needed for the milestone: oracle `set_asset` / `publish` / `safe_price`
(Push sources only), registry `register_issuer` / `risk_params` / `bond_ok`, market
`supply` / `deposit_collateral` / `borrow` / `repay` / `account`. Auction, queue,
reconcile and the Reflector adapter can follow Dec 21-23.

---

## 7. Open decisions (summary)

| # | Topic | Proposal |
|---|---|---|
| 1 | Clawback attribution in `reconcile` | Option A: freeze-first rule |
| 2 | Supplier position | Internal shares (no token). Alternative: OZ `stellar-tokens` fungible "mkUSDC" share token, more judging value, ~half a day more |
| 3 | Interest curve values | PRD says 2% base; app design says 1% / 7.05% at 80% kink / 20% at 100%, reserve 10%. Pick one |
| 4 | NAV age while market closed | 26 h fails every weekend (Fri close → Mon open is ~65 h). Proposal: 96 h when closed, 26 h when open |
| 5 | tTBILL source set and quorum | NAV + 2 mock publishers, quorum 2 of 3 (PRD said 2 of 4, but real feeds don't price tTBILL) |
| 6 | tUSDC price | Fixed 1.00 in oracle |
| 7 | Redemption: all collateral or only unfilled part | All collateral (simpler); surplus returned to borrower |
| 8 | Redemption shortfall | Drawn from issuer bond |
| 9 | Issuer never settles | `force_settle` from bond after deadline |
| 10 | Issuer changing risk params with open loans | Issuer may only lower LTV / threshold |
| 11 | Bond minimum | 50,000 (demo 5,000), still "proposed" in PRD |
| 12 | Shared types crate | New `contracts/moku-types` lib crate (not a contract) |
