use soroban_sdk::{Address, Env, Vec, contractclient, contracterror};

use crate::types::{Asset, IssuerInfo, PriceData, RiskParams};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum OracleError {
    AssetNotSupported = 1,
    QuorumNotMet = 2,
    NavStale = 3,
    NotPublisher = 4,
    InvalidPrice = 5,
    TimestampInFuture = 6,
    TimestampNotIncreasing = 7,
    UnknownSource = 8,
    InvalidConfig = 9,
    /// The NAV, used alone, is further than `max_deviation_bps` from the
    /// other sources' latest prices.
    NavDeviant = 10,
}

/// The part of guard-oracle that credit-market and redemption-queue call.
#[contractclient(name = "OracleClient")]
pub trait OracleInterface {
    /// Manipulation-resistant price (14 dp) or an error; never a bad price.
    fn safe_price(env: Env, asset: Asset) -> Result<PriceData, OracleError>;
    /// Latest issuer NAV reading in USD (14 dp), used for redemptions.
    fn nav(env: Env, asset: Asset) -> Result<PriceData, OracleError>;
    fn is_market_open(env: Env, asset: Asset) -> bool;
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum RegistryError {
    AlreadyRegistered = 1,
    NotRegistered = 2,
    NotAssetIssuer = 3,
    BondBelowMinimum = 4,
    InvalidParams = 5,
    NotMarket = 6,
    InsufficientBond = 7,
    IssuerInactive = 8,
    ParamIncreaseNeedsAdmin = 9,
    InvalidAmount = 10,
    /// `register_issuer` named a queue the Moku admin has not wired.
    QueueNotApproved = 11,
    /// `draw_bond` may only pay the asset's credit-market.
    RecipientNotMarket = 12,
    /// `set_redemption_queue` while the current queue still has pending
    /// claims for the asset.
    QueuePending = 13,
}

/// The part of issuer-registry that credit-market and redemption-queue call.
/// All functions are keyed by the collateral asset (tTBILL SAC address).
#[contractclient(name = "RegistryClient")]
pub trait RegistryInterface {
    fn issuer_info(env: Env, asset: Address) -> IssuerInfo;
    fn risk_params(env: Env, asset: Address) -> RiskParams;
    fn is_liquidator(env: Env, asset: Address, who: Address) -> bool;
    fn bond_ok(env: Env, asset: Address) -> bool;
    /// Pays `min(amount, bond)` tUSDC to `to`; returns what was paid.
    /// `caller` must be the asset's market or redemption queue (both wired by
    /// the Moku admin) and must authorize; `to` must be the market.
    fn draw_bond(env: Env, caller: Address, asset: Address, amount: i128, to: Address) -> i128;
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum QueueError {
    NotMarket = 1,
    UnknownClaim = 2,
    AlreadySettled = 3,
    NavUnavailable = 4,
    NotIssuer = 5,
    DeadlineNotReached = 6,
    InvalidAmount = 7,
}

/// The part of redemption-queue that credit-market and issuer-registry call.
#[contractclient(name = "QueueClient")]
pub trait QueueInterface {
    /// Registers a claim for `amount` tTBILL the market already sent to the
    /// queue. `market` must authorize (it is the calling contract) and be
    /// allowed by the queue owner. Returns the claim id (starts at 1).
    fn enqueue(
        env: Env,
        market: Address,
        borrower: Address,
        asset: Address,
        amount: i128,
    ) -> Result<u64, QueueError>;
    /// Pending claim ids for one tTBILL asset, oldest first.
    fn pending(env: Env, asset: Address) -> Vec<u64>;
}

/// The callback redemption-queue makes into credit-market once a claim is
/// paid (by the issuer, or from the bond after the deadline). The queue has
/// already sent `usdc_amount` tUSDC to the market when it calls this.
#[contractclient(name = "MarketCallbackClient")]
pub trait MarketCallbackInterface {
    fn on_redemption_settled(env: Env, claim_id: u64, usdc_amount: i128);
}
