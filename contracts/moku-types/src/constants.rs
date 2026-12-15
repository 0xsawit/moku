//! Fixed-point scales and storage TTLs (see docs/contracts-spec.md section 1).

/// Token amounts (tTBILL, tUSDC) use 7 decimals, like every classic asset.
pub const TOKEN_DECIMALS: u32 = 7;

/// Prices are USD (or USDC) per 1 whole token with 14 decimals, same as Reflector.
pub const PRICE_DECIMALS: u32 = 14;
pub const PRICE_SCALE: i128 = 100_000_000_000_000; // 1e14

/// Ratios are basis points: 10_000 = 100%.
pub const BPS: i128 = 10_000;
pub const BPS_U32: u32 = 10_000;

/// Interest index scale ("RAY12"). The borrow index starts at 1e12.
pub const INDEX_SCALE: i128 = 1_000_000_000_000; // 1e12

/// Health factor scale: 1e7 = 1.0.
pub const HF_SCALE: i128 = 10_000_000; // 1e7

pub const SECONDS_PER_YEAR: i128 = 31_536_000;

/// While the market is closed, the issuer NAV may be up to 96 h old
/// (decided 2026-12-15: Friday close to Monday open is ~65 h).
pub const CLOSED_NAV_MAX_AGE_SECS: u64 = 96 * 3600;

// ---- storage TTLs (in ledgers, ~5 s each) ----

pub const DAY_IN_LEDGERS: u32 = 17_280;

/// Persistent entries (positions, configs) are kept alive for ~30 days and
/// bumped again once less than ~29 days remain.
pub const PERSISTENT_BUMP: u32 = 30 * DAY_IN_LEDGERS;
pub const PERSISTENT_THRESHOLD: u32 = PERSISTENT_BUMP - DAY_IN_LEDGERS;

/// Instance storage (config, totals) is bumped on every call.
pub const INSTANCE_BUMP: u32 = 30 * DAY_IN_LEDGERS;
pub const INSTANCE_THRESHOLD: u32 = INSTANCE_BUMP - DAY_IN_LEDGERS;
