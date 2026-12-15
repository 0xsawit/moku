//! Data types shared between contracts (docs/contracts-spec.md section 1).
//!
//! `#[contracttype]` types are encoded **by name** on chain, so `Asset` and
//! `PriceData` must keep exactly these names and fields to stay SEP-40
//! compatible (Reflector uses the same definitions).

use soroban_sdk::{Address, String, Symbol, contracttype};

/// SEP-40 asset identifier.
/// - `Stellar(C...)`: a Stellar asset, keyed by its SAC address (our tTBILL).
/// - `Other("USDC")`: an off-chain symbol, as used by Reflector's CEX/DEX feed.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Asset {
    Stellar(Address),
    Other(Symbol),
}

/// SEP-40 price point: 14 decimals, timestamp in seconds.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceData {
    pub price: i128,
    pub timestamp: u64,
}

/// Risk parameters of one collateral asset. The issuer sets them in
/// issuer-registry; credit-market reads them live on every call.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RiskParams {
    /// Max loan-to-value when borrowing, e.g. 7000 = 70%.
    pub max_ltv_bps: u32,
    /// Position becomes liquidatable above this LTV, e.g. 8000 = 80%.
    pub liq_threshold_bps: u32,
    /// Share of the debt one auction may repay, e.g. 5000 = 50%.
    pub close_factor_bps: u32,
    /// Dutch auction bonus cap, e.g. 500 = 5%.
    pub max_bonus_bps: u32,
    /// Auction length, e.g. 1800 s (demo 120 s).
    pub auction_window_secs: u64,
    /// Fee the issuer keeps when buying collateral back, e.g. 50 = 0.5%.
    pub redemption_fee_bps: u32,
    /// Issuer must settle a redemption within this time, e.g. 3 days (demo 300 s).
    pub settle_deadline_secs: u64,
    /// Max total debt of the market, 7 decimals.
    pub borrow_cap: i128,
    /// Minimum issuer bond in tUSDC, 7 decimals.
    pub min_bond: i128,
}

/// What issuer-registry knows about the issuer of one collateral asset.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IssuerInfo {
    /// Classic issuer account (G...) or whoever is the SAC admin; signs issuer calls.
    pub issuer: Address,
    /// The collateral token (tTBILL SAC address).
    pub asset: Address,
    pub name: String,
    pub redemption_queue: Address,
    /// Moku admin kill switch.
    pub active: bool,
}
