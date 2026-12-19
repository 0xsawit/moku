//! Circuit breaker: a borrower is frozen when the issuer set the per-position
//! flag, or deauthorized the borrower's own account on the tTBILL SAC. If the
//! issuer deauthorizes the **market** address itself, all tTBILL inside is
//! locked (the SAC refuses to send it), so collateral moves stop with
//! `MarketFrozen`. Repay is never blocked.

use moku_types::{Asset, IssuerInfo, OracleClient, RegistryClient, RiskParams};
use soroban_sdk::{Address, Env, token::StellarAssetClient};

use crate::errors::MarketError;
use crate::types::{Config, Position, PositionStatus};

pub fn is_authorized(e: &Env, token: &Address, who: &Address) -> bool {
    // try_: an account without a trustline errors instead of returning false
    matches!(
        StellarAssetClient::new(e, token).try_authorized(who),
        Ok(Ok(true))
    )
}

pub fn is_frozen(e: &Env, cfg: &Config, who: &Address, p: &Position) -> bool {
    p.frozen || !is_authorized(e, &cfg.collateral, who)
}

/// Clear Moku errors instead of the SAC's generic #11: the market address
/// must be authorized on tTBILL (otherwise every transfer in or out fails),
/// and so must the borrower.
pub fn not_frozen(e: &Env, cfg: &Config, who: &Address, p: &Position) -> Result<(), MarketError> {
    not_frozen_for_liquidation(e, cfg, p)?;
    if !is_authorized(e, &cfg.collateral, who) {
        return Err(MarketError::AccountFrozen);
    }
    Ok(())
}

/// Liquidation circuit breaker: checks only the market's own SAC authorization
/// and the issuer's explicit per-position freeze flag (`p.frozen`).
///
/// Liquidations transfer tTBILL `market -> liquidator/queue` and never touch
/// the borrower's trustline. Checking `is_authorized(borrower)` here would let
/// any borrower with a zero wallet balance delete their own trustline
/// (`ChangeTrust` limit 0) to make `try_authorized` fail and block liquidations
/// indefinitely.
pub fn not_frozen_for_liquidation(e: &Env, cfg: &Config, p: &Position) -> Result<(), MarketError> {
    if !is_authorized(e, &cfg.collateral, &e.current_contract_address()) {
        return Err(MarketError::MarketFrozen);
    }
    if p.frozen {
        return Err(MarketError::AccountFrozen);
    }
    Ok(())
}

pub fn active(p: &Position) -> Result<(), MarketError> {
    if p.status == PositionStatus::Active {
        Ok(())
    } else {
        Err(MarketError::WrongStatus)
    }
}

/// Issuer registered, active and bonded (PRD: no new collateral or borrows
/// until the issuer tops up its bond).
pub fn bond_ok(e: &Env, cfg: &Config) -> Result<(), MarketError> {
    if RegistryClient::new(e, &cfg.registry).bond_ok(&cfg.collateral) {
        Ok(())
    } else {
        Err(MarketError::BondInsufficient)
    }
}

pub fn risk_params(e: &Env, cfg: &Config) -> RiskParams {
    RegistryClient::new(e, &cfg.registry).risk_params(&cfg.collateral)
}

pub fn issuer_info(e: &Env, cfg: &Config) -> IssuerInfo {
    RegistryClient::new(e, &cfg.registry).issuer_info(&cfg.collateral)
}

/// tTBILL price in USDC (14 dp) from guard-oracle, or `OracleUnavailable`.
pub fn price(e: &Env, cfg: &Config) -> Result<i128, MarketError> {
    match OracleClient::new(e, &cfg.oracle).try_safe_price(&Asset::Stellar(cfg.collateral.clone()))
    {
        Ok(Ok(p)) if p.price > 0 => Ok(p.price),
        _ => Err(MarketError::OracleUnavailable),
    }
}
