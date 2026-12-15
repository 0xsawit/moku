//! Cross-contract interfaces (like Solidity `interface IGuardOracle { ... }`).
//!
//! `#[contractclient]` turns each trait into a client struct
//! (`OracleClient`, `RegistryClient`) that other contracts use to call the
//! deployed contract by address. The contract crates implement functions with
//! the same names and argument types, so the two stay in sync through this
//! file. Every client also has `try_*` variants that return a `Result`
//! instead of trapping, used where one failing call must not revert the caller.

use soroban_sdk::{Address, Env, contractclient, contracterror};

use crate::types::{Asset, IssuerInfo, PriceData, RiskParams};

// ---------------------------------------------------------------- oracle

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

// ---------------------------------------------------------------- registry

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
    /// `caller` must be the asset's market or redemption queue and must authorize.
    fn draw_bond(env: Env, caller: Address, asset: Address, amount: i128, to: Address) -> i128;
}
