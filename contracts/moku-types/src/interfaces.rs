use soroban_sdk::{Address, Env, Vec, contractclient, contracterror};

use crate::types::{Asset, IssuerInfo, LiquidationPrice, PriceData, RiskParams};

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
    NavDeviant = 10,
}

#[contractclient(name = "OracleClient")]
pub trait OracleInterface {
    fn safe_price(env: Env, asset: Asset) -> Result<PriceData, OracleError>;
    fn liquidation_price(env: Env, asset: Asset) -> Result<LiquidationPrice, OracleError>;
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
    QueueNotApproved = 11,
    RecipientNotMarket = 12,
    QueuePending = 13,
    ClawbackPending = 14,
    MarketHasDebt = 15,
}

#[contractclient(name = "RegistryClient")]
pub trait RegistryInterface {
    fn issuer_info(env: Env, asset: Address) -> IssuerInfo;
    fn risk_params(env: Env, asset: Address) -> RiskParams;
    fn is_liquidator(env: Env, asset: Address, who: Address) -> bool;
    fn bond_covers(env: Env, asset: Address, market: Address) -> bool;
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
    BondEmpty = 8,
    /// Only a borrower surplus is left to pay, and other claims still have debt.
    OtherClaimsFirst = 9,
}

#[contractclient(name = "QueueClient")]
pub trait QueueInterface {
    fn enqueue(
        env: Env,
        market: Address,
        borrower: Address,
        asset: Address,
        amount: i128,
        debt: i128,
    ) -> Result<u64, QueueError>;
    fn pending(env: Env, asset: Address) -> Vec<u64>;
}

#[contractclient(name = "MarketClient")]
pub trait MarketInterface {
    fn clawback_shortfall(env: Env) -> i128;
    fn total_debt(env: Env) -> i128;
}

#[contractclient(name = "MarketCallbackClient")]
pub trait MarketCallbackInterface {
    /// `collateral_left` > 0 means the bond only paid for part of the claim.
    fn on_redemption_settled(env: Env, claim_id: u64, usdc_amount: i128, collateral_left: i128);
}
