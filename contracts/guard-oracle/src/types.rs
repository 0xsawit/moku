//! Configuration and read-out types (docs/contracts-spec.md section 2).
//!
//! Soroban enums can only carry tuple variants, so each source kind has its
//! own small struct (`SourceKind::Push(PushSource { .. })`).

use moku_types::Asset;
use soroban_sdk::{Address, BytesN, String, Vec, contracttype};

/// Any SEP-40 oracle, e.g. Reflector: `lastprice(asset) -> Option<PriceData>`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Sep40Source {
    pub contract: Address,
    /// Asset as the feed names it, e.g. `Other("USDC")` on Reflector CEX/DEX.
    pub asset: Asset,
    /// The feed's `decimals()` (14 on Reflector testnet). Stored so we don't
    /// pay for an extra call on every read.
    pub decimals: u32,
}

/// RedStone multi-feed adapter: `read_price_data_for_feed(feed_id)`,
/// 8 decimals, timestamps in milliseconds.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedStoneSource {
    pub adapter: Address,
    pub feed_id: String,
}

/// Chainlink data feeds proxy: `latest_round(data_id, decimals)`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChainlinkSource {
    pub proxy: Address,
    pub data_id: BytesN<32>,
    /// Output decimals we ask the proxy for (NAV feeds need >= 18).
    pub decimals: u32,
}

/// A price pushed into this contract with `publish` (issuer NAV or a mock
/// publisher).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PushSource {
    pub publisher: Address,
    /// The issuer NAV. Used alone (with a haircut) while the market is closed.
    pub is_nav: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SourceKind {
    Sep40(Sep40Source),
    RedStone(RedStoneSource),
    Chainlink(ChainlinkSource),
    Push(PushSource),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceCfg {
    pub id: u32,
    pub kind: SourceKind,
    /// Per-source staleness limit (decided 2026-12-15): testnet heartbeats
    /// differ a lot (Reflector 5 min, RedStone / Chainlink hours).
    pub max_age_secs: u64,
}

/// Trading window of an asset, in UTC.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketHours {
    /// Seconds after 00:00 UTC, e.g. 13:30 = 48_600.
    pub open_secs_utc: u32,
    /// e.g. 20:00 = 72_000.
    pub close_secs_utc: u32,
    /// bit0 = Monday ... bit6 = Sunday; 0b0001_1111 = Mon-Fri.
    pub weekdays_mask: u32,
    /// Issuer switch for holidays or incidents.
    pub force_closed: bool,
}

/// When the asset trades. (An enum rather than `Option<MarketHours>`:
/// soroban-sdk 28 can't convert `Option<custom type>` struct fields in tests.)
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Hours {
    /// Always open (USDC).
    AlwaysOpen,
    Window(MarketHours),
}

/// What the price is expressed in.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Quote {
    /// Plain USD, like every source.
    Usd,
    /// Divide by this asset's USD price, e.g. tTBILL in USDC:
    /// `price_usd * 1e14 / usdc_usd`.
    Asset(Asset),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetCfg {
    pub sources: Vec<SourceCfg>,
    /// Minimum number of fresh, non-deviant sources while the market is open.
    pub quorum: u32,
    /// Readings further than this from the median are dropped, e.g. 200 = 2%.
    pub max_deviation_bps: u32,
    /// Haircut on the NAV while the market is closed, e.g. 200 = 2%.
    pub closed_haircut_bps: u32,
    pub hours: Hours,
    /// tTBILL uses `Quote::Asset(Other("USDC"))` so credit-market gets the
    /// collateral price in its debt asset directly.
    pub quote: Quote,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SourceStatus {
    Used,
    Stale,
    Deviant,
    Missing,
    /// The feed call failed or returned something unusable.
    Failed,
    /// Fresh but not needed: market closed, only the NAV counts.
    Ignored,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceReading {
    pub id: u32,
    /// Normalized to 14 decimals; `None` when the source had nothing.
    pub price: Option<i128>,
    /// Seconds.
    pub timestamp: u64,
    pub status: SourceStatus,
}

/// Everything the Oracle monitor screen needs, in one read that never fails
/// for a supported asset.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceDetail {
    /// 0 when `safe_price` would fail; see `error`.
    pub price: i128,
    pub timestamp: u64,
    pub market_open: bool,
    pub used: u32,
    pub readings: Vec<SourceReading>,
    /// `OracleError` code `safe_price` would return, 0 when it succeeds.
    pub error: u32,
}
