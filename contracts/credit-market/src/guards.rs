//! Circuit breaker: a borrower is frozen when the issuer set the per-position
//! flag, or deauthorized the borrower's own account on the tTBILL SAC. If the
//! issuer deauthorizes the **market** address itself, all tTBILL inside is
//! locked (the SAC refuses to send it), so collateral moves stop with
//! `MarketFrozen`. Repay is never blocked.

use moku_types::{Asset, IssuerInfo, LiquidationPrice, OracleClient, RegistryClient, RiskParams};
use soroban_sdk::{
    Address, Env,
    token::{StellarAssetClient, TokenClient},
};

use crate::errors::MarketError;
use crate::storage;
use crate::types::{Config, MarketState, Position, PositionStatus};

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

/// Checks only market SAC authorization and `p.frozen` (never borrower SAC auth,
/// which a zero-balance borrower could revoke via `ChangeTrust` to block liquidations).
pub fn not_frozen_for_liquidation(e: &Env, cfg: &Config, p: &Position) -> Result<(), MarketError> {
    if !is_authorized(e, &cfg.collateral, &e.current_contract_address()) {
        return Err(MarketError::MarketFrozen);
    }
    if p.frozen {
        return Err(MarketError::AccountFrozen);
    }
    Ok(())
}

/// tTBILL the issuer clawed back from the market that no position has absorbed yet.
pub fn shortfall(e: &Env, cfg: &Config, s: &MarketState) -> i128 {
    let held = TokenClient::new(e, &cfg.collateral).balance(&e.current_contract_address());
    (s.booked_collateral - held).max(0)
}

/// All collateral shares one balance, so until `reconcile` books a clawback,
/// tTBILL leaving the market may belong to another borrower.
pub fn no_shortfall(e: &Env, cfg: &Config, s: &MarketState) -> Result<(), MarketError> {
    if shortfall(e, cfg, s) > 0 {
        return Err(MarketError::ClawbackPending);
    }
    storage::clear_shortfall_since(e);
    Ok(())
}

pub fn active(p: &Position) -> Result<(), MarketError> {
    if p.status == PositionStatus::Active {
        Ok(())
    } else {
        Err(MarketError::WrongStatus)
    }
}

/// Issuer registered, active, and bonded above `min_bond` for this market.
pub fn bond_ok(e: &Env, cfg: &Config) -> Result<(), MarketError> {
    if RegistryClient::new(e, &cfg.registry)
        .bond_covers(&cfg.collateral, &e.current_contract_address())
    {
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

pub fn liquidation_price(e: &Env, cfg: &Config) -> Result<LiquidationPrice, MarketError> {
    match OracleClient::new(e, &cfg.oracle)
        .try_liquidation_price(&Asset::Stellar(cfg.collateral.clone()))
    {
        Ok(Ok(p)) if p.safe > 0 && p.fair > 0 => Ok(p),
        _ => Err(MarketError::OracleUnavailable),
    }
}

/// Fails while nobody could bid on this position.
pub fn bidding_open(
    e: &Env,
    cfg: &Config,
    p: &Position,
    s: &MarketState,
) -> Result<(), MarketError> {
    not_frozen_for_liquidation(e, cfg, p)?;
    no_shortfall(e, cfg, s)?;
    price(e, cfg).map(|_| ())
}
