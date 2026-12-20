//! `#[contracttype]` types are encoded **by name** on chain, so `Asset` and
//! `PriceData` must keep exactly these names and fields to stay SEP-40
//! compatible (Reflector uses the same definitions).

use soroban_sdk::{Address, String, Symbol, contracttype};

/// SEP-40 asset identifier (`Stellar(sac)` or `Other(symbol)`).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Asset {
    Stellar(Address),
    Other(Symbol),
}

/// SEP-40 price point (14 decimals, timestamp in seconds).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceData {
    pub price: i128,
    pub timestamp: u64,
}

/// Prices of one liquidation, from the same reading (14 decimals).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidationPrice {
    /// `safe_price`, with the closed-market haircut; for health checks.
    pub safe: i128,
    /// Without the haircut; for the collateral a liquidator gets.
    pub fair: i128,
}

/// Per-asset risk parameters stored in issuer-registry and read live by credit-market.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RiskParams {
    pub max_ltv_bps: u32,
    pub liq_threshold_bps: u32,
    pub close_factor_bps: u32,
    pub max_bonus_bps: u32,
    pub auction_window_secs: u64,
    pub redemption_fee_bps: u32,
    pub settle_deadline_secs: u64,
    pub borrow_cap: i128,
    pub min_bond: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IssuerInfo {
    pub issuer: Address,
    pub asset: Address,
    pub name: String,
    pub redemption_queue: Address,
    pub active: bool,
}
