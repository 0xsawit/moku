pub const TOKEN_DECIMALS: u32 = 7;

/// Prices are USD (or USDC) per whole token with 14 decimals (SEP-40 / Reflector).
pub const PRICE_DECIMALS: u32 = 14;
pub const PRICE_SCALE: i128 = 100_000_000_000_000;

pub const BPS: i128 = 10_000;
pub const BPS_U32: u32 = 10_000;

/// Borrow index scale (1.0 = 1e12).
pub const INDEX_SCALE: i128 = 1_000_000_000_000;

/// Health factor scale (1.0 = 1e7).
pub const HF_SCALE: i128 = 10_000_000;

pub const SECONDS_PER_YEAR: i128 = 31_536_000;

/// Max age of the issuer NAV while the market is closed (Friday close to
/// Monday open is ~65 h).
pub const CLOSED_NAV_MAX_AGE_SECS: u64 = 96 * 3600;

pub const DAY_IN_LEDGERS: u32 = 17_280;

pub const PERSISTENT_BUMP: u32 = 30 * DAY_IN_LEDGERS;
pub const PERSISTENT_THRESHOLD: u32 = PERSISTENT_BUMP - DAY_IN_LEDGERS;

pub const INSTANCE_BUMP: u32 = 30 * DAY_IN_LEDGERS;
pub const INSTANCE_THRESHOLD: u32 = INSTANCE_BUMP - DAY_IN_LEDGERS;
