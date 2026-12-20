# Moku contract interface spec

Status: **v0.10 (2026-12-20)**. All four contracts are implemented: guard-oracle,
issuer-registry and the borrow path (PR #4), then redemption-queue, the Dutch auction,
the redemption fallback and `reconcile` (v0.5), then the fixes from the 2026-12-16
audit (v0.6), the 2026-12-19 reviews (v0.7, v0.8, v0.9) and the 2026-12-20 review (v0.10).
The testnet deployment is still v0.6 (commit `cd8ed48`). Where the code differs from this text, see section 8. Decisions Harun made
on 2026-12-15 are marked **Decided**; the rest use the stated defaults (section 7).

Sources: build plan (Claude Doc "Rencana build"), PRD EN (Claude Doc "PRD: Moku"),
contract stubs in `contracts/*`, and the verified testnet research in
`docs/testnet-setup.md` (PR #3): feed contract IDs, decimals, timestamp units and
SAC flag behaviour come from there.

Toolchain constraints (from PR #1): `soroban-sdk = 28`, OpenZeppelin `stellar-access`,
`stellar-macros`, `stellar-tokens` 0.8. Every contract keeps OZ `Ownable`
(`#[only_owner]`); the owner is the **Moku admin** (deployer), never the issuer.

---

## 0. Overview

```
              publish_nav / publish            ┌──────────────────┐
  Issuer ──────────────────────────────────────▶   guard-oracle   │◀── Reflector (SEP-40)  ┐ USDC/USD
  (G...)        register, bond, liquidators     │  median + guards │◀── RedStone, Chainlink ┘ median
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
| Moku admin (owner) | `__constructor`, `set_*` wiring, oracle source config, pause, registry `rotate_issuer` (v0.10) |
| Issuer | registry `register_issuer`, `post_bond`, `set_liquidator`, `set_risk_params`; oracle `publish_nav`; queue `settle`; market `set_position_frozen`, `reconcile` (v0.7); SAC `set_authorized`, `clawback` (outside Moku) |
| Mock publishers | oracle `publish` |
| Supplier | market `supply`, `withdraw_supply` |
| Borrower | market `deposit_collateral`, `borrow`, `repay`, `withdraw_collateral` |
| Anyone / keeper | market `start_auction`, `expire_auction`, `accrue`, `pause_auction`, `resume_auction`, `report_clawback`, `force_reconcile` (v0.10); queue `force_settle` |
| Approved liquidator | market `bid` |

---

## 1. Shared conventions

### Units and fixed point

| Quantity | Type | Scale |
|---|---|---|
| Token amounts (tTBILL, tUSDC) | `i128` | 7 decimals (classic assets) |
| Prices (USD per 1 whole token) | `i128` | **14 decimals** (same as Reflector; `decimals() = 14`). Every source is normalized to this before the median: Reflector 14 dp `i128`, RedStone 8 dp `U256` (x 1e6), Chainlink asked for 14 dp (18 for NAV feeds, then / 1e4) |
| Source timestamps | `u64` | normalized to **seconds**; RedStone `package_timestamp` is in ms (/ 1000) |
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
    pub settle_deadline_secs: u64,     // 259_200 = 3 days (demo 300)
    pub borrow_cap: i128,              // 100_000e7 (demo 10_000e7)
    pub min_bond: i128,                // 50_000e7 (demo 5_000e7) (default; PRD marks it "proposed")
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
    // Reflector v7: lastprice(Asset) -> Option<PriceData>, 14 dp, seconds, 300 s resolution.
    // No twap() in v7; we only use lastprice (TWAP from prices() is a stretch).
    Sep40    { contract: Address, asset: Asset },               // asset = Other("USDC")
    // RedStone multi-feed adapter: read_price_data_for_feed(String) ->
    // { price: U256 (8 dp), package_timestamp: u64 (ms), write_timestamp: u64 (ms) }
    RedStone { adapter: Address, feed_id: String },             // "USDC"
    // Chainlink proxy: latest_round(data_id, decimals) -> Result<Round{answer: I256, round_id, timestamp (s)}, ProxyReadError>
    Chainlink{ proxy: Address, data_id: BytesN<32>, decimals: u32 },
    Push     { publisher: Address, is_nav: bool },              // issuer NAV + mock publishers
}

// max age is per source, because testnet heartbeats differ a lot (see table below)
#[contracttype] pub struct SourceCfg { pub id: u32, pub kind: SourceKind, pub max_age_secs: u64 }

#[contracttype] pub struct AssetCfg {
    pub sources: Vec<SourceCfg>,
    pub quorum: u32,               // 2
    pub max_deviation_bps: u32,    // 200
    pub closed_haircut_bps: u32,   // 200
    pub hours: Option<MarketHours>,// None = always open (USDC)
    pub quote: Option<Asset>,      // tTBILL: Some(USDC) -> price returned in USDC, see below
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

Which sources per asset. No public oracle prices tTBILL (it is our own asset), so the
**median of real feeds applies to USDC/USD**, and tTBILL/USD comes from the issuer NAV
plus two mock publishers that act as independent checks:

| Asset | Sources (testnet IDs in `docs/testnet-setup.md`) | Max age per source | Quorum |
|---|---|---|---|
| USDC/USD (debt asset; tUSDC is priced as USDC) | Reflector CEX/DEX `Other("USDC")`, RedStone adapter `"USDC"`, Chainlink USDC/USD `data_id 01a80ff2…` | Reflector 15 min, RedStone 24 h, Chainlink 24 h (decided) | 2 of 3 |
| tTBILL/USD | issuer NAV (Push, `is_nav`) + mock publisher A + mock publisher B | NAV 26 h open / 96 h closed (decided), mocks same | 2 of 3 |

Why per-source ages: on testnet only Reflector updates every 5 min; RedStone and
Chainlink stablecoin feeds were 1.5 h to 16 h old when checked. One global 15 min limit
would make the USDC quorum fail most of the time.

Collateral price used by credit-market: `tTBILL_in_USDC = tTBILL_usd * 1e14 / USDC_usd`.
`AssetCfg.quote = Some(USDC)` tells `safe_price` to do this division, so the market gets
one number. If the USDC median fails quorum, the tTBILL price fails too.

Optional pitch extra (not needed for the milestone): Chainlink testnet has a real
tokenized-fund NAV feed (USPC NAV, `data_id 016e0640…`, 18 dp min). It could be shown on
the Oracle monitor as "this is the shape of data Moku's NAV path consumes".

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
fn set_publisher(e, asset: Asset, source_id: u32, publisher: Address); // NAV: asset_admin; others: owner

// --- publishers ---
fn publish(e, publisher: Address, asset: Asset, source_id: u32, price: i128, timestamp: u64);
//   publisher.require_auth(); timestamp <= now and > last pushed; price > 0
// NAV is just `publish` on the source flagged is_nav (no separate fn needed).

// --- reads used by credit-market ---
fn safe_price(e, asset: Asset) -> Result<PriceData, OracleError>;
fn liquidation_price(e, asset: Asset) -> Result<LiquidationPrice, OracleError>; // v0.10: { safe, fair }; fair = safe before the closed-market haircut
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

1. Load `AssetCfg`.
2. Read every source with the `try_*` client call; mark `Missing` / `Error` (SEP-40 `None`,
   Chainlink `ProxyReadError`, call trapped), normalize to 14 dp and seconds, then mark
   `Stale` (`now - ts > source.max_age_secs`).
3. If market **closed** (`hours` set and outside window, or `force_closed`):
   take the latest NAV reading, require age <= 96 h (closed NAV max age, decided),
   and (v0.8) within `max_deviation_bps` of at least half of the non-NAV peers that
   reported within the last 96 h (`NavDeviant` otherwise; `QuorumNotMet` when none has, v0.10; skipped for an asset with only a NAV source);
   return `nav * (10_000 - closed_haircut_bps) / 10_000`. No quorum needed.
4. If open: median of fresh readings; drop readings with
   `|p - median| * 10_000 / median > max_deviation_bps` (`Deviant`); recompute median
   of the rest.
5. `used < quorum` → `Err(QuorumNotMet)`. Otherwise median, timestamp = oldest used.
6. If `quote` is set, divide by `safe_price(quote)` (USDC median) as above.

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
| 9 | `InvalidConfig` |
| 10 | `NavDeviant` (v0.7) |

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
fn set_market(e, asset: Address, market: Address);          // only_owner; QueuePending when replacing a market while the queue has pending claims (v0.8), MarketHasDebt while the old market has open loans (v0.10)
fn set_redemption_queue(e, asset: Address, queue: Address) -> Result<(), RegistryError>; // only_owner (v0.6), also before registration; QueuePending while the old queue has pending claims (v0.7)
fn set_active(e, asset: Address, active: bool);             // only_owner (kill switch)
fn rotate_issuer(e, asset: Address, new_issuer: Address) -> Result<(), RegistryError>; // only_owner (v0.10); new_issuer must be the SAC admin (NotAssetIssuer)

// --- issuer ---
fn register_issuer(e, issuer: Address, asset: Address, name: String,
                   redemption_queue: Address, params: RiskParams, bond: i128);
//   issuer.require_auth(); checks issuer == StellarAssetClient(asset).admin()
//   (SAC admin defaults to the classic issuer; if the issuer later hands the admin role
//   to another address with set_admin, the Moku admin calls rotate_issuer, and oracle
//   set_asset with the new asset_admin and NAV publisher)
//   redemption_queue must be the admin-wired queue (QueueNotApproved, v0.6)
//   transfers `bond` tUSDC issuer -> registry; bond >= params.min_bond
fn post_bond(e, asset: Address, amount: i128);              // top up; issuer only (default)
fn withdraw_bond(e, asset: Address, amount: i128);          // issuer; only excess above min_bond; IssuerInactive when inactive, QueuePending while the queue has pending claims (v0.9), ClawbackPending while the market has an unreconciled clawback (v0.10)
fn set_risk_params(e, asset: Address, params: RiskParams);  // issuer; validates ranges; one-way rules below
fn admin_set_risk_params(e, asset: Address, params: RiskParams); // only_owner; may raise LTV/threshold
fn set_liquidator(e, asset: Address, who: Address, allowed: bool); // issuer

// --- market-only ---
fn draw_bond(e, caller: Address, asset: Address, amount: i128, to: Address) -> i128;
//   caller.require_auth() where caller is the admin-wired Market(asset) or Queue(asset)
//   (queue needs it for force_settle); `to` must be Market(asset) (RecipientNotMarket);
//   pays min(amount, bond); returns paid amount

// --- views ---
fn issuer_info(e, asset: Address) -> IssuerInfo;
fn risk_params(e, asset: Address) -> RiskParams;
fn is_liquidator(e, asset: Address, who: Address) -> bool;
fn bond_balance(e, asset: Address) -> i128;
fn bond_ok(e, asset: Address) -> bool;                      // active && bond >= min_bond
fn bond_covers(e, asset: Address, market: Address) -> bool; // bond_ok && market is Market(asset); what credit-market checks (v0.10)
```

Param validation in `set_risk_params`: `max_ltv < liq_threshold <= 9500`,
`close_factor in 1..=10_000`, `max_bonus <= 2000`, `auction_window in 60..=86_400`,
`redemption_fee <= 500`, `settle_deadline in 60..=2_592_000` (30 days), and (v0.10)
`liq_threshold * (10_000 + max_bonus) <= 10_000^2`. One-way rules for the issuer (`ParamIncreaseNeedsAdmin`
otherwise; the other way goes through `admin_set_risk_params`, only_owner):

- Decided 2026-12-15: `max_ltv_bps` and `liq_threshold_bps` may only go **down**,
  `min_bond` may only go **up**.
- Decided 2026-12-16: `max_bonus_bps`, `redemption_fee_bps` and `settle_deadline_secs`
  may only go **down** (running auctions and claims read them live).
- v0.7 (2026-12-19 review): `auction_window_secs` and `borrow_cap` may only go **down**,
  `close_factor_bps` only **up** (otherwise the issuer could slow liquidations down or
  lend more of the suppliers' cash against its token).

### Events

| Event | Topics | Data |
|---|---|---|
| `issuer_registered` | asset, issuer | name, bond |
| `bond_posted` | asset | amount, new_balance |
| `bond_withdrawn` | asset | amount, new_balance |
| `bond_drawn` | asset, to | amount, new_balance |
| `liquidator_set` | asset, who | allowed |
| `params_set` | asset | RiskParams |
| `issuer_rotated` (v0.10) | asset | old_issuer, new_issuer |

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
| 9 | `ParamIncreaseNeedsAdmin` |
| 10 | `InvalidAmount` |
| 11 | `QueueNotApproved` (v0.6) |
| 12 | `RecipientNotMarket` (v0.6) |
| 13 | `QueuePending` (v0.7) |
| 14 | `ClawbackPending` (v0.10) |
| 15 | `MarketHasDebt` (v0.10) |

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
    pub frozen: bool,            // issuer freeze flag (per position, not SAC)
    pub frozen_at: u64,          // when the flag was set, 0 while not frozen (v0.10)
}

#[contracttype] pub struct Auction {
    pub start: u64,
    pub end: u64,                  // start + auction_window
    pub max_repay: i128,           // close_factor * debt at start
    pub repaid: i128,
    pub paused: bool,              // clock stopped while nobody can bid (v0.10)
}

#[contracttype] pub struct MarketState {
    // supply shares = mkUSDC total_supply (OZ fungible storage), not duplicated here
    pub total_debt_shares: i128,
    pub borrow_index: i128,        // 1e12
    pub cash: i128,                // tUSDC held for lending
    pub reserves: i128,
    pub booked_collateral: i128,   // sum of Position.collateral
    pub in_redemption: i128,       // debt frozen while its claim waits in the queue (counts in total_assets, utilization and borrow_cap)
    pub last_accrual: u64,
}

#[contracttype] pub struct RateModel {   // kinked utilization curve (values decided 2026-12-15)
    pub base_bps: u32,           // 100   -> 1% borrow APR at 0% utilization
    pub slope1_bps: u32,         // 600   -> 7% at the kink
    pub kink_bps: u32,           // 8000  -> 80% utilization
    pub slope2_bps: u32,         // 5300  -> 60% at 100% utilization
    pub reserve_factor_bps: u32, // 1000  -> 10% of interest to reserves
}
// borrow_apr(u) = base + slope1 * min(u, kink) / kink
//               + slope2 * max(u - kink, 0) / (10_000 - kink)
// supply_apr(u) = borrow_apr(u) * u / 10_000 * (10_000 - reserve_factor) / 10_000
// per-second accrual: borrow_index *= 1 + borrow_apr / 10_000 / 31_536_000 (linear per accrual)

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
| `ShortfallSince` | instance | `u64`, when `report_clawback` first saw the open clawback (v0.10) |
| `Position(Address)` | persistent | `Position` |
| OZ fungible keys (balances, allowances, total supply, metadata) | persistent / instance | mkUSDC share token, managed by `stellar-tokens` |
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
fn supply(e, from: Address, amount: i128) -> i128;           // mints mkUSDC shares to `from`, returns shares
fn withdraw_supply(e, to: Address, shares: i128) -> i128;    // burns `to`'s mkUSDC, returns tUSDC; limited by cash
fn share_price(e) -> i128;                                   // tUSDC per 1 mkUSDC, 1e12 scale

// --- mkUSDC share token (OZ stellar-tokens FungibleToken, decided 2026-12-15) ---
// The market contract IS the share token (like ERC-4626): name "Moku tUSDC Supply",
// symbol "mkUSDC", 7 decimals. Exposes the standard SEP-41 surface through
// #[contractimpl(contracttrait)] impl FungibleToken: total_supply, balance, transfer,
// transfer_from, approve, allowance, decimals, name, symbol.
// Shares are freely transferable; mint/burn only inside supply/withdraw_supply.
// share_price = (cash + total_debt - reserves) * 1e12 / total_supply  (1e12 when supply is 0)
// First-deposit inflation guard: mint 1_000 dead shares to the contract on the first supply.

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
fn pause_auction(e, borrower: Address);         // anyone, only while nobody can bid (BiddingOpen) (v0.10)
fn resume_auction(e, borrower: Address) -> Auction; // anyone, once bids are possible; full new window (v0.10)

// --- redemption callback ---
fn on_redemption_settled(e, claim_id: u64, usdc_amount: i128, collateral_left: i128);   // queue.require_auth(); collateral_left > 0: partial payment (v0.10)

// --- circuit breaker ---
fn set_position_frozen(e, borrower: Address, frozen: bool);
//   registry.issuer_info(collateral).issuer.require_auth(); emits position_frozen
//   v0.10: freezing ends a running auction; no unfreeze while a clawback is unreconciled
fn reconcile(e, borrower: Address);           // issuer (v0.7); see below
fn report_clawback(e) -> i128;                // anyone (v0.10); starts the force_reconcile deadline
fn force_reconcile(e, borrower: Address) -> i128; // anyone, settle_deadline_secs after the report, only for a
                                              // position the issuer flagged frozen before it (v0.10)
fn clawback_shortfall(e) -> i128;             // booked_collateral - SAC balance, at least 0 (v0.10)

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
2. **Circuit breaker**: a borrower counts as frozen when `position.frozen == true`
   (issuer flag inside the market, see `set_position_frozen`) **or**
   `collateral_sac.authorized(borrower) == false` (SAC freeze of the borrower's own
   account). Frozen borrowers can't borrow or withdraw (`AccountFrozen`). Auctions (`start_auction`, `bid`, `expire_auction`) check only `position.frozen` and the market's own authorization, not the borrower's SAC authorization (v0.8: a borrower could otherwise remove their trustline and block liquidation).
   `collateral_sac.authorized(market) == false` means the issuer froze the whole market
   at SAC level, which locks **all** tTBILL inside (the market can't send it), so every
   collateral-moving call reverts `MarketFrozen`. This is an emergency switch only; the
   normal tool is the per-position flag. Exceptions: `repay` is always allowed (paying
   debt is never bad); `reconcile` and `on_redemption_settled` skip the checks.
   Also verified on testnet: transfers into an unauthorized contract fail with SAC
   error `#11`, so `deposit_collateral` checks `authorized(market)` and
   `authorized(borrower)` first and returns a clear Moku error instead.
   While `clawback_shortfall() > 0`, `withdraw_collateral`, `start_auction`, `bid` and
   `expire_auction` revert with `ClawbackPending` (v0.10): the tTBILL left in the market may
   belong to someone else.
3. `registry.bond_covers(collateral, market)` required for `deposit_collateral` and `borrow`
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
tTBILL out (bid) = repay * (10_000 + bonus_bps) / 10_000 * 1e14 / fair_price     (v0.10: no closed-market haircut)
```

`bid` rules: `liquidator.require_auth()`; `registry.is_liquidator(collateral, liquidator)`
(`NotApprovedLiquidator`); `collateral_sac.authorized(liquidator)` (otherwise the SAC
transfer would fail anyway, checked first for a clean error); `repay <= max_repay - repaid`;
tTBILL out capped at position collateral. Auction closes when `repaid == max_repay`
or HF >= 1 after the bid → status back to `Active`.

`expire_auction`: after `end`, still HF < 1 and `repaid < max_repay`. Moves **all** of the
borrower's collateral to `redemption_queue.enqueue(...)`, freezes the debt amount
(no more interest), status `InRedemption`. Default: all collateral, not only the unfilled part;
any surplus after settle goes back to the borrower.

`on_redemption_settled(claim_id, usdc)`: repay debt from `usdc`; surplus → borrower;
shortfall → `registry.draw_bond(...)` (decided), and only what the bond can't cover is bad debt; status `Closed`.
v0.10: with `collateral_left > 0` only `usdc` is booked and the rest of the debt stays `InRedemption`;
the surplus of a frozen borrower waits in `unclaimed` until the unfreeze.

### `reconcile(borrower)` and clawback attribution  (decided 2026-12-15: option A)

Collateral of all borrowers sits in **one** market balance, so a clawback from the
market address does not say *whose* tTBILL was taken. Detection is easy
(`sac.balance(market) < booked_collateral`), attribution is not. Options:

- **A. Freeze-first rule (chosen by Harun, 2026-12-15).** `reconcile(borrower)` is valid only when the
  borrower is frozen (`position.frozen` or SAC `authorized(borrower) == false`) and a
  shortfall exists. (Clawback from the market works even while frozen, verified on
  testnet, so the issuer flow is: freeze position, clawback from market, reconcile; since
  v0.7 only the issuer may call `reconcile`; v0.10 adds `force_reconcile` for anyone after a
  deadline.) Shortfall is attributed to
  that frozen borrower: `taken = min(shortfall, position.collateral)`. No extra issuer
  call; matches demo C (freeze, then clawback, then reconcile).
- **B. Issuer declares.** Issuer calls `registry.declare_clawback(asset, borrower, amount)`
  in the same tx as the SAC clawback; `reconcile` trusts the declaration.
- **C. Per-borrower escrow contract.** Each borrower's collateral in its own sub-account
  contract; clawback targets it directly. Exact, but more contracts and deploy cost.

After attribution (any option): `debt_to_cover = debt`, `paid = registry.draw_bond(market, collateral,
debt_to_cover, market)`, remaining collateral (if partial clawback) returned to the
borrower when unfrozen (default), `booked_collateral -= taken`, status `Impaired` → `Closed`
when fully covered. If bond can't cover: remaining debt becomes bad debt
(`BadDebt` event) and `bond_ok` turns false, blocking new borrows.

### Cross-contract calls

| From → To | Call | When |
|---|---|---|
| market → oracle | `safe_price(Stellar(tTBILL))`; `liquidation_price` in bid | borrow, withdraw, auction, bid, views |
| market → registry | `risk_params`, `bond_covers`, `is_liquidator`, `draw_bond` | most calls / bid / reconcile |
| market → tTBILL SAC | `authorized`, `balance`, `transfer` | guards, reconcile, move collateral |
| market → tUSDC SAC | `transfer` | supply, withdraw, borrow, repay, bid |
| market → queue | `enqueue` | expire_auction |
| queue → market | `on_redemption_settled` | issuer settle, force_settle |
| registry → market | `total_debt`, `clawback_shortfall` | set_market, withdraw_bond (v0.10) |
| registry → tUSDC SAC | `transfer` | bond in/out |
| oracle → Reflector / RedStone / Chainlink | `try_lastprice` / `try_read_price_data_for_feed` / `try_latest_round` | safe_price (USDC) |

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
| `auction_paused` (v0.10) | borrower | |
| `auction_resumed` (v0.10) | borrower | end |
| `redemption_settled` | borrower | usdc, surplus, shortfall, collateral_left |
| `clawback_reported` (v0.10) | | shortfall |
| `position_frozen` | borrower | frozen |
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
| 25 | `ClaimIdTaken` (v0.7) |
| 26 | `ClawbackPending` (v0.10) |
| 27 | `DeadlineNotReached` (v0.10) |
| 28 | `AuctionPaused` (v0.10) |
| 29 | `BiddingOpen` (v0.10) |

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
    pub remaining: i128,        // tTBILL nobody has paid for yet (v0.10)
    pub debt: i128,             // borrower debt the market still waits for (v0.10)
    pub created: u64,
    pub status: ClaimStatus,
    pub paid: i128,             // tUSDC paid so far
    pub forced: bool,           // true when paid from the bond via force_settle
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
| `PendingDebt(Address asset)` | persistent | `i128`, sum of `Claim.debt` over pending claims (v0.10) |

### Functions

```rust
fn __constructor(e, owner: Address, registry: Address, oracle: Address, pay_token: Address);
fn set_market(e, market: Address, allowed: bool);     // only_owner

fn enqueue(e, market: Address, borrower: Address, asset: Address, amount: i128, debt: i128) -> u64;
//   market.require_auth() and AllowedMarket; tTBILL already transferred in by market
fn quote(e, claim_id: u64) -> i128;
//   remaining * NAV * (10_000 - redemption_fee_bps) / 10_000; NAV from oracle
//   uses the latest issuer NAV reading in USD (redemption is at NAV, no closed-market haircut)
fn settle(e, claim_id: u64);
//   issuer (registry.issuer_info(asset).issuer).require_auth()
//   pays quote() tUSDC issuer -> market, burns the remaining tTBILL,
//   calls market.on_redemption_settled(claim_id, paid, 0)
fn force_settle(e, claim_id: u64);
//   anyone; requires now >= claim.created + settle_deadline_secs and status Pending
//   due = quote(), but only min(quote, claim.debt) while other pending claims have debt (v0.10)
//   paid = registry.draw_bond(queue, asset, due, market)  (may be < due if bond is short)
//   burns ceil(remaining * paid / quote) tTBILL (v0.10); calls
//   market.on_redemption_settled(claim_id, paid, remaining); forced = true
//   Settled once nothing remains, otherwise still Pending for settle / force_settle
fn claim(e, claim_id: u64) -> Claim;
fn pending(e, asset: Address) -> Vec<u64>;            // small list, fine for demo
```

Decided 2026-12-15: if the issuer doesn't settle before `settle_deadline_secs`
(3 days, demo 5 min), anyone calls `force_settle` and the issuer bond pays. Suppliers
never wait on the issuer forever.

### Events

| Event | Topics | Data |
|---|---|---|
| `enqueued` | claim_id, market | borrower, amount |
| `settled` | claim_id | paid, nav, forced, remaining |

### Errors (`QueueError`)

| Code | Name |
|---|---|
| 1 | `NotMarket` |
| 2 | `UnknownClaim` |
| 3 | `AlreadySettled` |
| 4 | `NavUnavailable` |
| 5 | `NotIssuer` |
| 6 | `DeadlineNotReached` |
| 7 | `InvalidAmount` |
| 8 | `BondEmpty` (v0.10) |
| 9 | `OtherClaimsFirst` (v0.10) |

---

## 6. Borrow happy path (Dec 20 milestone)

Setup (once, scripted):

1. Issuer creates tTBILL with `AUTH_REQUIRED | AUTH_REVOCABLE | AUTH_CLAWBACK_ENABLED`, deploys its SAC. Admin mints tUSDC (mock SAC).
2. Admin deploys oracle, registry, queue, market (constructor args wire them together),
   `registry.set_market(tTBILL, market)`, `queue.set_market(market, true)`.
3. Admin `oracle.set_asset(USDC, {Reflector, RedStone, Chainlink, quorum 2})`;
   `oracle.set_asset(tTBILL, {NAV + 2 mock publishers, quorum 2, quote: USDC}, issuer)`.
4. Issuer `registry.register_issuer(..., bond = 5_000 tUSDC)`.
5. Issuer SAC `set_authorized(market, true)`, `set_authorized(queue, true)`, and for
   every allowlisted liquidator; borrower opens a trustline and is authorized; issuer
   pays tTBILL to the borrower. (Order and CLI commands: `docs/testnet-setup.md` §2.)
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
(Push sources + Reflector for USDC; RedStone and Chainlink adapters can follow), registry `register_issuer` / `risk_params` / `bond_ok`, market
`supply` / `deposit_collateral` / `borrow` / `repay` / `account`. Auction, queue,
reconcile and the RedStone / Chainlink adapters can follow Dec 21-23.

---

## 7. Decisions (summary)

Rows without **Decided** are defaults; change them in review if needed.

| # | Topic | Choice |
|---|---|---|
| 1 | Clawback attribution in `reconcile` | **Decided:** option A, freeze-first rule |
| 2 | Supplier position | **Decided:** OZ `stellar-tokens` fungible share token "mkUSDC"; credit-market is the token (needs `stellar-tokens` in its Cargo.toml) |
| 3 | Interest curve values | **Decided:** 1% at 0%, 7% at 80% kink, 60% at 100%, reserve 10% (app design's 100% point of 20% must change to 60%) |
| 4 | NAV age while market closed | **Decided:** 96 h closed, 26 h open (26 h alone fails every weekend; Fri close to Mon open is ~65 h) |
| 5 | tTBILL source set and quorum | NAV + 2 mock publishers, quorum 2 of 3 (PRD said 2 of 4, but no public feed prices tTBILL) |
| 6 | USDC feed max age | **Decided:** per source: Reflector 15 min, RedStone and Chainlink 24 h (PRD's single 15 min would fail quorum on testnet) |
| 7 | Redemption: all collateral or only unfilled part | All collateral (simpler); surplus returned to borrower |
| 8 | Redemption shortfall | **Decided:** drawn from issuer bond |
| 9 | Issuer never settles | **Decided:** `force_settle` from bond after deadline |
| 10 | Issuer changing risk params with open loans | **Decided:** issuer may only move parameters in the safer direction (lower LTV, threshold, bonus, redemption fee, settle deadline, auction window, borrow cap; raise min_bond and close factor); the other way needs admin, see section 3 (registry) and section 8 |
| 11 | Bond minimum | 50,000 (demo 5,000), still marked "proposed" in the PRD |
| 12 | Shared types crate | New `contracts/moku-types` lib crate (not a contract) |

---

## 8. Implementation notes (v0.4, PR #4)

Differences between the code and the sections above, and why.

| Where | Spec said | Code does | Why |
|---|---|---|---|
| oracle `AssetCfg.hours` / `quote` | `Option<MarketHours>` / `Option<Asset>` | enums `Hours::{AlwaysOpen, Window(MarketHours)}` and `Quote::{Usd, Asset(Asset)}` | soroban-sdk 28 testutils can't convert `Option<custom type>` struct fields |
| oracle `SourceKind` | struct-like variants | tuple variants over small structs (`Sep40(Sep40Source)`, ...) | `#[contracttype]` enums only allow tuple variants |
| oracle `Sep40Source` | `{contract, asset}` | adds `decimals` | any SEP-40 feed can be normalized without an extra `decimals()` call per read |
| oracle `MarketHours.weekdays_mask` | `u8` | `u32` | `u8` is not a Soroban value type |
| oracle `SourceStatus` | `Error` | `Failed`, plus `Ignored` (fresh but unused while the market is closed) | `Error` clashes with the generated error type |
| oracle `PriceDetail` | no error field | `error: u32` (OracleError code, 0 = ok) | the monitor UI can show why a price was refused |
| oracle | | `nav(asset)`: latest NAV in USD, max 96 h old | redemption quotes are at NAV, no haircut |
| oracle `set_asset` | | rejects: quorum > sources, duplicate source ids, more than one NAV source, trading hours without a NAV source | the closed-market path needs exactly one NAV |
| registry `set_risk_params` | issuer may only lower LTV / threshold | also: issuer may only **raise** `min_bond` | **Decided by Harun 2026-12-15**: otherwise the issuer could lower `min_bond` and withdraw the bond |
| errors | | oracle `InvalidConfig` (9), registry `InvalidAmount` (10), market `NoDebt` (23), `InvalidRateModel` (24) | |
| market | | views `debt_of(who)` (no price needed), `position(who)`, `config()`, `rate_model()`, `total_debt()`; `Account.frozen` | UI and scripts |
| market `withdraw_supply` limit | "limited by cash" | limited by `cash - reserves` | reserves belong to the protocol |
| market `supply` dead shares | "mint 1_000 dead shares to the contract" | the first supplier receives `amount - 1_000` shares, the market holds 1_000 | same effect, no unbacked shares |

### v0.5: queue, auction, redemption fallback, reconcile

| Where | Spec said | Code does | Why |
|---|---|---|---|
| queue `settle` / `force_settle` | tTBILL queue -> issuer | the queue **burns** the redeemed tTBILL | on a classic asset, paying the issuer account is a burn anyway; burning also works when the SAC admin is a contract (and in tests) |
| queue `Claim` | | adds `enqueue_nav` (NAV when the claim opened, 0 if none) | `force_settle` falls back to it when the NAV went stale, so an issuer that stops publishing can't block the bond payout |
| queue | | `is_market`, `config` views; `QueueError::InvalidAmount` (7); `QueueError` lives in `moku-types` | the market and scripts use them |
| market `start_auction` | `(borrower)` | `(keeper, borrower)`, keeper signs; returns the `Auction` | the `auction_started` event names the caller |
| market `current_bonus_bps` | `u32` | `Result<u32, MarketError>` (`NoAuction`) | |
| market `bid` | | allowed after `end` (at the max bonus) until someone calls `expire_auction`; if repay + bonus needs more collateral than the position has, the liquidator gets all of it and pays proportionally less | more chances to liquidate; no overpaying |
| market `expire_auction` | | returns claim id `0` and just closes the auction when HF is back >= 1 (or no collateral is left); refused for frozen borrowers | |
| market queue address | `Config` holds the queue | read live from `registry.issuer_info(collateral).redemption_queue` and recorded per claim (`Redemption` record); only that queue may call `on_redemption_settled` | one source of truth (the issuer's registry entry) |
| market frozen debt | "freezes the debt amount" | debt leaves the interest-bearing shares into `MarketState.in_redemption`, which still counts in `total_assets` and in utilization | share price doesn't dip while the issuer settles |
| market surplus | transferred to the borrower | `try_transfer`; if it fails (no trustline, deauthorized) it waits in `unclaimed(who)` for `claim_surplus` | one borrower can't block the issuer's settle |
| market `reconcile` | status `Impaired` -> `Closed` | returns tTBILL taken; `Closed` when no collateral is left, otherwise back to `Active` with proportional debt cleared (updated in v0.7; the freeze flag keeps the rest locked until unfrozen); `Impaired` is not used as a resting state | everything resolves in one call |
| market views | | `auction`, `redemption(claim_id)`, `unclaimed(who)`; `Position.claim_id` | UI and demo |
| market `repay` / `bid` | transfer `min(amount, debt)` | transfer exactly `amount` (what the payer signed), then refund what was not used | interest accrues between simulation and execution, so `min(amount, debt)` changed the transfer and the signed auth no longer matched (found on testnet) |
| market accrual | | every accruing call writes `MarketState`, even when nothing accrued | otherwise the footprint depends on the second the call was simulated in, and the tx fails on chain when interest does accrue (found on testnet) |

### v0.6: fixes from the 2026-12-16 audit

| Where | Before | Now | Why |
|---|---|---|---|
| registry `set_redemption_queue` | issuer | only_owner, also before `register_issuer`; stored as `Queue(asset)` and mirrored into `IssuerInfo.redemption_queue` | the issuer could name its own account as the queue and draw the bond to itself (A1) |
| registry `register_issuer` | any queue | must name the admin-wired queue (`QueueNotApproved`, 11) | same hole at registration |
| registry `draw_bond` | caller = market or `IssuerInfo.redemption_queue`, any `to` | caller = admin-wired market or queue, `to` must be the market (`RecipientNotMarket`, 12) | both callers always pay the market |
| registry | | view `redemption_queue(asset)` | scripts and UI |
| registry `set_risk_params` | only LTV, threshold, min_bond were one-way | also bonus, redemption fee and settle deadline may only go down | a higher bonus or fee hit running auctions and claims; a longer deadline blocked `force_settle` (A3) |
| market `bid` | any running auction | refused with `PositionHealthy` when HF >= 1 at bid time | a borrower who repaid, or whose price recovered, still paid the bonus (A2) |
| market `expire_auction` | only after `end` | also before `end` once the position is healthy again (returns 0) | so a cured borrower isn't stuck `InAuction` |

Testnet setup (scripts/testnet/deploy.sh): tTBILL uses NYSE hours (Mon-Fri 13:30-20:00 UTC),
so outside them the collateral is priced at NAV - 2% and the borrow limit for 1,000 tTBILL
is about 686 tUSDC instead of 700. The first-borrow script borrows 650 so it works either way.

### v0.7: fixes from the 2026-12-19 review

| Where | Before | Now | Why |
|---|---|---|---|
| oracle deviation check and median | `\|p - median\| * 10_000` and `(a + b) / 2` | overflow-free: a reading too far off to measure counts as `Deviant`; even median is `lo + (hi - lo) / 2` | one absurd price overflowed and failed the whole `safe_price`, stopping borrows and liquidations |
| oracle `price_detail` | panicked on any `AssetNotSupported` | panics only when the asset itself is unknown; a missing quote asset shows as `error` | the monitor view promises not to fail for a supported asset |
| oracle closed market and `nav()` | the NAV alone, any value | the NAV must stay within `max_deviation_bps` of the median of the other sources' latest readings, fresh or stale (`NavDeviant`, 10) | with `set_force_closed` or outside trading hours, and for redemption quotes, the issuer's NAV alone set the price |
| oracle `set_publisher` | asset admin, any Push source | asset admin only for the NAV source; the other publishers need the owner | the issuer could replace the publishers that are there to check its NAV |
| registry risk params | `auction_window_secs` and `settle_deadline_secs` had no upper bound; the issuer could freely change `auction_window_secs`, `close_factor_bps`, `borrow_cap` | windows capped at 1 day and 30 days; the issuer may only shorten the window, lower the cap and raise the close factor | `now + window` overflowed (`start_auction`, `force_settle` always failed), a very long window meant auctions never ended, and a higher cap or smaller close factor made the market riskier without the admin |
| queue `force_settle` | burned the claim's tTBILL first | tries the burn and pays from the bond even when the SAC refuses it | the issuer could freeze or claw back the queue's tTBILL so `force_settle` always failed and the bond never paid |
| market `utilization_bps` | cast to `u32`, then capped at 10_000 | capped, then cast | a ratio above `u32::MAX` bps wrapped to a small number and charged a near-base rate |
| market `reconcile` | the bond repaid the borrower's whole debt, however little was taken | clears `debt * taken / collateral` (shares rounded down); the rest of the debt stays with the remaining collateral | a 1-stroop clawback wiped the whole debt, and with a short bond suppliers absorbed bad debt while the borrower kept nearly all the collateral |
| market `reconcile` caller | anyone | the issuer (`require_auth`) | with two frozen borrowers, any caller chose which one absorbed a clawback; the issuer already has to freeze someone before `reconcile` works, so it gives nothing up |
| market `expire_auction` with no collateral left | closed the auction and left the debt (it "can be repaid") | also before `end`: writes the debt off as bad debt (`BadDebt`), suppliers absorb it; no bond draw (a price gap is not the issuer's fault) | the leftover debt kept accruing interest and counting in `total_assets`, so `share_price` overstated what suppliers own and early withdrawers were paid out of later ones |
| registry `set_redemption_queue`; market `expire_auction` | the queue could move while it had pending claims | refused with `QueuePending` (13) while the current queue reports pending claims for the asset (an address that can't answer counts as idle); the market also refuses a claim id it already holds a record for (`ClaimIdTaken`, 25) | the market keys redemptions by claim id and every queue counts from 1, so the new queue's claim overwrote the old one's record: that claim could never settle and its debt stayed in `in_redemption` |

### v0.8: fixes from the second 2026-12-19 review

| Where | Before | Now | Why |
|---|---|---|---|
| market `start_auction`, `bid`, `expire_auction` | checked `is_authorized(borrower)` via `guards::not_frozen` | checks only `is_authorized(market)` and `pos.frozen` (`not_frozen_for_liquidation`) | a borrower with 0 wallet balance could delete their own tTBILL trustline (`ChangeTrust` limit 0) and make their loan unliquidatable forever; liquidations never touch the borrower's trustline |
| market bad debt (`record_bad_debt`) | `s.reserves` unchanged when bad debt was written off | `s.reserves` absorbs bad debt first (`s.reserves -= amount.min(s.reserves)`) | uncollected interest reserves could exceed `cash + debt`, pushing `total_assets` negative and bricking `supply`/`withdraw_supply` or letting `claim_reserves` drain supplier cash |
| market `bid` when collateral runs out | left remaining debt until `expire_auction` (and missed the `a.repaid >= a.max_repay` close path) | writes off remaining unbacked debt immediately via `record_bad_debt` and closes the auction | closes the bypass around v0.7's bad-debt fix when a bid empties collateral and hits `max_repay` at once |
| queue `is_allowed_market` / `set_allowed_market` | direct persistent `.get()`, wrote `false` on disable | uses `get_persistent` (extends TTL on reads) and removes the key on `false` | `AllowedMarket` entries never bumped TTL and would expire after 30 days, breaking `enqueue` |
| oracle `closed_nav` / `nav` peer check | averaged all non-NAV peers regardless of age or outliers | requires NAV agreement within `max_deviation_bps` with at least half of non-NAV peers reported within 96 h; deduplicated via `validate_nav`; exact cross-multiplication in `deviates` | with 2 non-NAV publishers, one absurd or ancient stale reading poisoned the average and DoS'd closed-market pricing and redemptions |
| oracle quote conversion, haircut, future drift, pushed cleanup | `closed_haircut_bps <= 10_000`; unchecked quote multiply; `age` saturated far-future timestamps to 0; `Pushed` keys lingered | rejects `closed_haircut_bps >= 10_000` and non-positive prices; checked quote multiply (`InvalidPrice` instead of panic); rejects external timestamps > 5 min in the future; clears `Pushed` on `remove_asset`, changed `set_asset` sources and `set_publisher` rotation | preserves `price_detail`'s never-fail guarantee and prevents stale/compromised pushed readings from persisting |
| registry `set_market` | allowed moving the market while the queue had pending claims | refuses with `QueuePending` when replacing a market while the wired queue has pending claims | moving the market broke `force_settle` (`RecipientNotMarket`) on the old market's pending claims |
| market edge cases & constructors | `expire_auction` and `account` required oracle even at `debt == 0` / `collateral == 0`; dust repays could burn 0 shares; `max_repay` could be 0; `reconcile` didn't emit `AuctionClosed`; constructors didn't bump instance TTL; `rates()` counted `in_redemption` as earning | skips oracle for `debt == 0` in `expire_auction` and `collateral == 0` in `account`; rejects 0-share repays; `max_repay.max(1)`; emits `AuctionClosed` in `reconcile`; weights supply APR by `total_debt / total_assets`; bumps instance TTL in all 4 constructors; fixes two-step `liquidation_price` rounding | eliminates oracle/dust/TTL edge cases; verified by new deterministic fuzz tests on `health` and `guard-oracle` |

### v0.9: fixes and simplifications from the third 2026-12-19 review

| Where | Before | Now | Why |
|---|---|---|---|
| registry `withdraw_bond`, `register_issuer`, `draw_bond` | `withdraw_bond` allowed draining excess bond while inactive or while claims were pending; `register_issuer` called `asset.admin()` before checking `Queue(asset)`; `draw_bond` always read `Queue(asset)` | `withdraw_bond` refuses with `IssuerInactive` (8) when `!active` and `QueuePending` (13) while the wired queue has pending claims; `register_issuer` verifies admin-wired `Queue(asset)` first; `draw_bond` short-circuits the `Queue` read when `caller == market` | prevents an inactive or defaulting issuer from pulling excess bond before `force_settle`; avoids external calls to unapproved asset addresses; saves 1 persistent read per market bond draw |
| market `borrow`, `bid`, `expire_auction`, `claim_reserves`, `total_assets` | `borrow_cap` ignored `in_redemption` and used unchecked `+`; `bid` on remaining dust collateral failed `InvalidAmount` when `borrow_index > 1e12`; `expire_auction` refused closing recovered/zero-debt auctions when frozen; `claim_reserves` raised `InvalidAmount` when `amount > cash` | counts `in_redemption` toward `borrow_cap` with `saturating_add`; handles full-collateral buyouts in `bid` directly via `collect_repay` and exact `debt - repay` bad-debt accounting; lets `expire_auction` close recovered/emptied auctions even while frozen; raises `InsufficientLiquidity` (9) when `claim_reserves` exceeds idle cash; clamps `total_assets >= 0` | closes `borrow_cap` bypass via queued redemptions, unblocks dust-collateral auction buyouts so market price gaps don't fall onto the issuer bond, and aligns error codes with UI messages |
| oracle `closed_nav` & `config`; queue `quote_at` & `Pending` | `closed_nav` haircut could overflow `i128` on extreme NAV; `config` accepted `weekdays_mask == 0`, `max_age_secs == 0`, and `decimals > 38`; queue `quote_at` panicked on `amount * nav` overflow (blocking `force_settle` fallback to `enqueue_nav`); empty `Pending` vec stayed stored | overflow-free haircut math in `closed_nav`; rejects zero weekday mask, zero max age, and `decimals > 38` as `InvalidConfig`; checked `try_quote_at` in queue (`NavUnavailable` on overflow, automatic fallback to `enqueue_nav` in `force_settle`); removes `Pending(asset)` key when empty | preserves `price_detail` never-fail guarantee and ensures a poisoned live NAV can never DoS `force_settle` bond recovery |
| contracts comments & ABI docstrings | verbose multi-paragraph `///` docstrings bloated `contractspecv0` Wasm metadata; dated audit/decision notes lived inline | concise `///` specs on ABI items, internal rationale in `//` comments, shared `set_persistent_flag` helper | cleaner source and smaller compiled `.wasm` binaries with identical XDR ABI |

### v0.10: fixes from the 2026-12-20 review

| Where | Before | Now | Why |
|---|---|---|---|
| queue `enqueue` | `enqueue_nav` was 0 without a valid NAV | falls back to `safe_price` | `force_settle` failed with `NavUnavailable` for as long as the issuer kept its NAV stale or off, so the bond never paid |
| queue `force_settle`, market `on_redemption_settled` | burned the whole claim and closed it, whatever the bond paid | burns `ceil(remaining * paid / quote)`; the rest of the claim and its debt stay pending; `BondEmpty` (8) when the bond pays nothing | suppliers wrote off debt while collateral worth more was destroyed, and defaulting cost the issuer less than settling |
| queue `force_settle` | drew the full quote, surplus included | while other pending claims have debt, draws at most the claim's own debt (`OtherClaimsFirst`, 9, when none is left) | the bond paid one borrower's surplus and then ran out before another claim's debt |
| market `withdraw_collateral`, `start_auction`, `bid`, `expire_auction` | checked only the position's booked collateral | `ClawbackPending` (26) while the market holds less tTBILL than it booked | after a clawback, an unfrozen borrower could withdraw someone else's tTBILL |
| market `report_clawback`, `force_reconcile` | only the issuer could reconcile, with no deadline | anyone reports; after `settle_deadline_secs` anyone can reconcile a position flagged frozen before the report; no unfreeze while the clawback is open | an issuer that clawed back and went silent kept its bond, and the debt stayed in `share_price` |
| market redemption surplus, `claim_surplus` | paid to frozen borrowers | held in `unclaimed` until the unfreeze | a frozen position is meant to take nothing out |
| market auctions | the clock ran while bids were blocked | a freeze ends the auction; `pause_auction` / `resume_auction` for outages, with a full new window | all collateral could go to the queue without liquidators having a chance to bid |
| market `bid`, oracle `liquidation_price` | paid out at `safe_price`, after the closed-market haircut | pays out at the price without the haircut; the haircut only counts for health and borrow limits | liquidators got about 2% on top of the bonus while the market was closed |
| registry `withdraw_bond` | checked only for pending claims | also `ClawbackPending` (14) while the market has an unreconciled clawback | the issuer could claw back, shrink the bond and only then reconcile |
| registry `set_market`, `bond_covers` | only refused pending claims; `bond_ok` was keyed by asset | `MarketHasDebt` (15) while the old market has open loans; a market that isn't wired can't take collateral or lend | the old market's loans lost the bond while it kept lending |
| registry `rotate_issuer` | the issuer address could never change | the admin moves it to the current SAC admin | a leaked issuer key kept control of the bond, the allowlist and freezes |
| registry risk params | threshold and bonus checked separately | also `liq_threshold * (10_000 + max_bonus) <= 10_000^2` | a 95% threshold with a 20% bonus made every liquidation create bad debt |
| oracle closed market and `nav()` | a NAV with no recent peer was accepted | `QuorumNotMet` when the asset has other sources and none reported within 96 h | the issuer's NAV alone set prices and redemption quotes |
