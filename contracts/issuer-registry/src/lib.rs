#![no_std]
//! Moku issuer registry: what the issuer of an RWA token controls inside Moku.
//!
//! - the issuer's **tUSDC bond**, which repays borrowers' debt after a
//!   clawback or a failed redemption,
//! - the allowlist of **liquidators** that may buy collateral in auctions,
//! - the **risk params** credit-market reads live on every call.
//!
//! Everything is keyed by the collateral asset (tTBILL SAC address).
//! The contract owner (OZ `Ownable`) is the Moku admin, never the issuer.

mod events;
mod params;
mod storage;

use moku_types::{IssuerInfo, MarketClient, QueueClient, RegistryError, RiskParams};
use soroban_sdk::{
    Address, Env, String, contract, contractimpl, panic_with_error,
    token::{StellarAssetClient, TokenClient},
};
use stellar_access::ownable::{self as ownable, Ownable};
use stellar_macros::only_owner;

use crate::events::{
    ActiveSet, BondDrawn, BondPosted, BondWithdrawn, IssuerRegistered, IssuerRotated,
    LiquidatorSet, MarketSet, ParamsSet, QueueSet,
};

#[contract]
pub struct IssuerRegistry;

#[contractimpl]
impl IssuerRegistry {
    /// `bond_token` is the tUSDC SAC that issuers post their bond in.
    pub fn __constructor(e: &Env, owner: Address, bond_token: Address) {
        ownable::set_owner(e, &owner);
        storage::set_bond_token(e, &bond_token);
        storage::bump_instance(e);
    }

    /// Sets the credit-market allowed to draw this asset's bond.
    /// Refused with `QueuePending` while the wired queue has pending claims, and
    /// with `MarketHasDebt` while the old market has open loans.
    #[only_owner]
    pub fn set_market(e: &Env, asset: Address, market: Address) {
        storage::bump_instance(e);
        if let Some(old) = storage::market(e, &asset)
            && old != market
        {
            if storage::queue(e, &asset).is_some_and(|q| Self::has_pending_claims(e, &q, &asset)) {
                panic_with_error!(e, RegistryError::QueuePending);
            }
            if matches!(MarketClient::new(e, &old).try_total_debt(), Ok(Ok(debt)) if debt > 0) {
                panic_with_error!(e, RegistryError::MarketHasDebt);
            }
        }
        storage::set_market(e, &asset, &market);
        MarketSet { asset, market }.publish(e);
    }

    /// Sets the redemption queue for `asset` (also allowed to draw the bond in `force_settle`).
    /// Refused with `QueuePending` while the current queue has pending claims.
    #[only_owner]
    pub fn set_redemption_queue(
        e: &Env,
        asset: Address,
        queue: Address,
    ) -> Result<(), RegistryError> {
        storage::bump_instance(e);
        if let Some(old) = storage::queue(e, &asset)
            && old != queue
            && Self::has_pending_claims(e, &old, &asset)
        {
            return Err(RegistryError::QueuePending);
        }
        storage::set_queue(e, &asset, &queue);
        if let Some(mut info) = storage::try_issuer(e, &asset) {
            info.redemption_queue = queue.clone();
            storage::set_issuer(e, &asset, &info);
        }
        QueueSet { asset, queue }.publish(e);
        Ok(())
    }

    /// Kill switch: an inactive issuer fails `bond_ok`, which blocks new
    /// collateral and new borrows in the market.
    #[only_owner]
    pub fn set_active(e: &Env, asset: Address, active: bool) {
        storage::bump_instance(e);
        let mut info = storage::issuer(e, &asset);
        info.active = active;
        storage::set_issuer(e, &asset, &info);
        ActiveSet { asset, active }.publish(e);
    }

    /// Moves the issuer role to `new_issuer`, which must already be the SAC admin of `asset`.
    #[only_owner]
    pub fn rotate_issuer(
        e: &Env,
        asset: Address,
        new_issuer: Address,
    ) -> Result<(), RegistryError> {
        storage::bump_instance(e);
        let mut info = storage::issuer(e, &asset);
        if StellarAssetClient::new(e, &asset).admin() != new_issuer {
            return Err(RegistryError::NotAssetIssuer);
        }
        let old_issuer = info.issuer;
        info.issuer = new_issuer.clone();
        storage::set_issuer(e, &asset, &info);
        IssuerRotated {
            asset,
            old_issuer,
            new_issuer,
        }
        .publish(e);
        Ok(())
    }

    /// Admin override for risk params (within hard ranges).
    #[only_owner]
    pub fn admin_set_risk_params(
        e: &Env,
        asset: Address,
        params: RiskParams,
    ) -> Result<(), RegistryError> {
        storage::bump_instance(e);
        storage::issuer(e, &asset);
        params::validate_ranges(&params)?;
        storage::set_params(e, &asset, &params);
        ParamsSet { asset, params }.publish(e);
        Ok(())
    }

    /// Registers the SAC admin of `asset` as issuer and locks the initial tUSDC bond.
    pub fn register_issuer(
        e: &Env,
        issuer: Address,
        asset: Address,
        name: String,
        redemption_queue: Address,
        params: RiskParams,
        bond: i128,
    ) -> Result<(), RegistryError> {
        issuer.require_auth();
        storage::bump_instance(e);

        if storage::has_issuer(e, &asset) {
            return Err(RegistryError::AlreadyRegistered);
        }
        if storage::queue(e, &asset).as_ref() != Some(&redemption_queue) {
            return Err(RegistryError::QueueNotApproved);
        }
        if StellarAssetClient::new(e, &asset).admin() != issuer {
            return Err(RegistryError::NotAssetIssuer);
        }
        params::validate_ranges(&params)?;
        if bond < params.min_bond {
            return Err(RegistryError::BondBelowMinimum);
        }

        if bond > 0 {
            TokenClient::new(e, &storage::bond_token(e)).transfer(
                &issuer,
                e.current_contract_address(),
                &bond,
            );
        }

        let info = IssuerInfo {
            issuer: issuer.clone(),
            asset: asset.clone(),
            name: name.clone(),
            redemption_queue,
            active: true,
        };
        storage::set_issuer(e, &asset, &info);
        storage::set_bond(e, &asset, bond);
        storage::set_params(e, &asset, &params);

        IssuerRegistered {
            asset: asset.clone(),
            issuer,
            name,
            bond,
        }
        .publish(e);
        ParamsSet { asset, params }.publish(e);
        Ok(())
    }

    /// Issuer updates its risk params. It may only make the market safer
    /// (lower LTV / threshold, higher `min_bond`); see `params.rs`.
    pub fn set_risk_params(
        e: &Env,
        asset: Address,
        params: RiskParams,
    ) -> Result<(), RegistryError> {
        storage::bump_instance(e);
        Self::require_issuer(e, &asset);

        params::validate_ranges(&params)?;
        params::check_issuer_change(&storage::params(e, &asset), &params)?;
        storage::set_params(e, &asset, &params);
        ParamsSet { asset, params }.publish(e);
        Ok(())
    }

    /// Issuer tops up its bond.
    pub fn post_bond(e: &Env, asset: Address, amount: i128) -> Result<(), RegistryError> {
        storage::bump_instance(e);
        let info = Self::require_issuer(e, &asset);
        if amount <= 0 {
            return Err(RegistryError::InvalidAmount);
        }

        TokenClient::new(e, &storage::bond_token(e)).transfer(
            &info.issuer,
            e.current_contract_address(),
            &amount,
        );
        let new_balance = storage::bond(e, &asset) + amount;
        storage::set_bond(e, &asset, new_balance);
        BondPosted {
            asset,
            amount,
            new_balance,
        }
        .publish(e);
        Ok(())
    }

    /// Issuer takes back bond above `min_bond`.
    pub fn withdraw_bond(e: &Env, asset: Address, amount: i128) -> Result<(), RegistryError> {
        storage::bump_instance(e);
        let info = Self::require_issuer(e, &asset);
        if !info.active {
            return Err(RegistryError::IssuerInactive);
        }
        if amount <= 0 {
            return Err(RegistryError::InvalidAmount);
        }
        if storage::queue(e, &asset).is_some_and(|q| Self::has_pending_claims(e, &q, &asset)) {
            return Err(RegistryError::QueuePending);
        }
        if storage::market(e, &asset).is_some_and(|m| Self::has_pending_clawback(e, &m)) {
            return Err(RegistryError::ClawbackPending);
        }

        let new_balance = storage::bond(e, &asset) - amount;
        if new_balance < storage::params(e, &asset).min_bond {
            return Err(RegistryError::BondBelowMinimum);
        }
        storage::set_bond(e, &asset, new_balance);
        TokenClient::new(e, &storage::bond_token(e)).transfer(
            &e.current_contract_address(),
            &info.issuer,
            &amount,
        );
        BondWithdrawn {
            asset,
            amount,
            new_balance,
        }
        .publish(e);
        Ok(())
    }

    /// Issuer adds or removes a liquidator allowed to bid in auctions.
    pub fn set_liquidator(e: &Env, asset: Address, who: Address, allowed: bool) {
        storage::bump_instance(e);
        Self::require_issuer(e, &asset);
        storage::set_liquidator(e, &asset, &who, allowed);
        LiquidatorSet {
            asset,
            who,
            allowed,
        }
        .publish(e);
    }

    /// Pays `min(amount, bond)` tUSDC to the asset's market (authorized by market or queue).
    pub fn draw_bond(
        e: &Env,
        caller: Address,
        asset: Address,
        amount: i128,
        to: Address,
    ) -> Result<i128, RegistryError> {
        caller.require_auth();
        storage::bump_instance(e);
        storage::issuer(e, &asset);
        let market = storage::market(e, &asset);
        if market.as_ref() != Some(&caller) && storage::queue(e, &asset).as_ref() != Some(&caller) {
            return Err(RegistryError::NotMarket);
        }
        if market.as_ref() != Some(&to) {
            return Err(RegistryError::RecipientNotMarket);
        }
        if amount < 0 {
            return Err(RegistryError::InvalidAmount);
        }

        let bond = storage::bond(e, &asset);
        let paid = amount.min(bond);
        if paid == 0 {
            return Ok(0);
        }
        let new_balance = bond - paid;
        storage::set_bond(e, &asset, new_balance);
        TokenClient::new(e, &storage::bond_token(e)).transfer(
            &e.current_contract_address(),
            &to,
            &paid,
        );
        BondDrawn {
            asset,
            to,
            amount: paid,
            new_balance,
        }
        .publish(e);
        Ok(paid)
    }

    pub fn bond_token(e: &Env) -> Address {
        storage::bond_token(e)
    }

    pub fn issuer_info(e: &Env, asset: Address) -> IssuerInfo {
        storage::issuer(e, &asset)
    }

    pub fn risk_params(e: &Env, asset: Address) -> RiskParams {
        storage::params(e, &asset)
    }

    pub fn is_liquidator(e: &Env, asset: Address, who: Address) -> bool {
        storage::is_liquidator(e, &asset, &who)
    }

    pub fn bond_balance(e: &Env, asset: Address) -> i128 {
        storage::bond(e, &asset)
    }

    pub fn market(e: &Env, asset: Address) -> Option<Address> {
        storage::market(e, &asset)
    }

    pub fn redemption_queue(e: &Env, asset: Address) -> Option<Address> {
        storage::queue(e, &asset)
    }

    /// True when the issuer is registered, active and its bond covers `min_bond`.
    pub fn bond_ok(e: &Env, asset: Address) -> bool {
        storage::try_issuer(e, &asset).is_some_and(|info| {
            info.active && storage::bond(e, &asset) >= storage::params(e, &asset).min_bond
        })
    }

    /// `bond_ok` for the one market that may draw the bond. credit-market
    /// requires this for new collateral and borrows.
    pub fn bond_covers(e: &Env, asset: Address, market: Address) -> bool {
        storage::market(e, &asset) == Some(market) && Self::bond_ok(e, asset)
    }
}

impl IssuerRegistry {
    fn require_issuer(e: &Env, asset: &Address) -> IssuerInfo {
        let info = storage::issuer(e, asset);
        info.issuer.require_auth();
        info
    }

    /// An address that can't answer (not a queue contract, e.g. a wrong
    /// wiring the admin is fixing) has no claims.
    fn has_pending_claims(e: &Env, queue: &Address, asset: &Address) -> bool {
        matches!(QueueClient::new(e, queue).try_pending(asset), Ok(Ok(ids)) if !ids.is_empty())
    }

    /// A market that can't answer counts as pending, so the bond stays.
    fn has_pending_clawback(e: &Env, market: &Address) -> bool {
        !matches!(
            MarketClient::new(e, market).try_clawback_shortfall(),
            Ok(Ok(0))
        )
    }
}

#[contractimpl(contracttrait)]
impl Ownable for IssuerRegistry {}

#[cfg(test)]
mod test;
