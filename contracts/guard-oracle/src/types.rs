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

/// Soroban enums only carry tuple variants, hence one struct per kind.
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
    /// Per source, since heartbeats differ a lot (Reflector 5 min,
    /// RedStone / Chainlink hours).
    pub max_age_secs: u64,
}

impl SourceCfg {
    pub fn is_nav(&self) -> bool {
        matches!(self.kind, SourceKind::Push(ref p) if p.is_nav)
    }
}

/// Trading window of an asset, in UTC.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketHours {
    /// Seconds after 00:00 UTC.
    pub open_secs_utc: u32,
    pub close_secs_utc: u32,
    /// bit0 = Monday ... bit6 = Sunday; 0b0001_1111 = Mon-Fri.
    pub weekdays_mask: u32,
    pub force_closed: bool,
}

// Enum rather than `Option<MarketHours>`: soroban-sdk 28 testutils cannot
// convert `Option<custom type>` struct fields.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Hours {
    AlwaysOpen,
    Window(MarketHours),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Quote {
    Usd,
    /// Divide by this asset's USD price (`price_usd * 1e14 / quote_usd`).
    Asset(Asset),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetCfg {
    pub sources: Vec<SourceCfg>,
    pub quorum: u32,
    pub max_deviation_bps: u32,
    pub closed_haircut_bps: u32,
    pub hours: Hours,
    pub quote: Quote,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SourceStatus {
    Used,
    Stale,
    Deviant,
    Missing,
    Failed,
    Ignored,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceReading {
    pub id: u32,
    pub price: Option<i128>,
    pub timestamp: u64,
    pub status: SourceStatus,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceDetail {
    pub price: i128,
    pub timestamp: u64,
    pub market_open: bool,
    pub used: u32,
    pub readings: Vec<SourceReading>,
    /// `OracleError` code when `safe_price` fails; 0 on success.
    pub error: u32,
}
