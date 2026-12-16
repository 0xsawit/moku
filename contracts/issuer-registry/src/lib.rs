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

use moku_types::{IssuerInfo, RegistryError, RiskParams};
use soroban_sdk::{
    Address, Env, String, contract, contractimpl,
    token::{StellarAssetClient, TokenClient},
};
use stellar_access::ownable::{self as ownable, Ownable};
use stellar_macros::only_owner;

use crate::events::{
    ActiveSet, BondDrawn, BondPosted, BondWithdrawn, IssuerRegistered, LiquidatorSet, MarketSet,
    ParamsSet, QueueSet,
};

#[contract]
pub struct IssuerRegistry;

#[contractimpl]
impl IssuerRegistry {
    /// `bond_token` is the tUSDC SAC that issuers post their bond in.
    pub fn __constructor(e: &Env, owner: Address, bond_token: Address) {
        ownable::set_owner(e, &owner);
        storage::set_bond_token(e, &bond_token);
    }

    // ------------------------------------------------------------ admin

    /// Which credit-market may draw this asset's bond.
    #[only_owner]
    pub fn set_market(e: &Env, asset: Address, market: Address) {
        storage::bump_instance(e);
        storage::set_market(e, &asset, &market);
        MarketSet { asset, market }.publish(e);
    }

    /// Which redemption queue serves this asset (and may draw its bond in
    /// `force_settle`). Admin-only, like `set_market`: if the issuer could
    /// pick the queue, it could name its own account and draw the bond to
    /// itself. Works before and after `register_issuer`.
    #[only_owner]
    pub fn set_redemption_queue(e: &Env, asset: Address, queue: Address) {
        storage::bump_instance(e);
        storage::set_queue(e, &asset, &queue);
        if storage::has_issuer(e, &asset) {
            let mut info = storage::issuer(e, &asset);
            info.redemption_queue = queue.clone();
            storage::set_issuer(e, &asset, &info);
        }
        QueueSet { asset, queue }.publish(e);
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

    /// Admin override for risk params: may also raise LTV / threshold or
    /// lower `min_bond` (still within the hard ranges).
    #[only_owner]
    pub fn admin_set_risk_params(
        e: &Env,
        asset: Address,
        params: RiskParams,
    ) -> Result<(), RegistryError> {
        storage::bump_instance(e);
        storage::issuer(e, &asset); // must be registered
        params::validate_ranges(&params)?;
        storage::set_params(e, &asset, &params);
        ParamsSet { asset, params }.publish(e);
        Ok(())
    }

    // ------------------------------------------------------------ issuer

    /// Registers the issuer of `asset` and takes its first bond.
    ///
    /// `issuer` must be the SAC admin of `asset` (by default the classic
    /// issuer account G...). `redemption_queue` must be the queue the Moku
    /// admin wired with `set_redemption_queue`. `bond` tUSDC moves issuer ->
    /// registry and must cover `params.min_bond`.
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
        if StellarAssetClient::new(e, &asset).admin() != issuer {
            return Err(RegistryError::NotAssetIssuer);
        }
        if storage::queue(e, &asset) != Some(redemption_queue.clone()) {
            return Err(RegistryError::QueueNotApproved);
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
        let info = storage::issuer(e, &asset);
        info.issuer.require_auth();

        params::validate_ranges(&params)?;
        params::check_issuer_change(&storage::params(e, &asset), &params)?;
        storage::set_params(e, &asset, &params);
        ParamsSet { asset, params }.publish(e);
        Ok(())
    }

    /// Issuer tops up its bond.
    pub fn post_bond(e: &Env, asset: Address, amount: i128) -> Result<(), RegistryError> {
        storage::bump_instance(e);
        let info = storage::issuer(e, &asset);
        info.issuer.require_auth();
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
        let info = storage::issuer(e, &asset);
        info.issuer.require_auth();
        if amount <= 0 {
            return Err(RegistryError::InvalidAmount);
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
        storage::issuer(e, &asset).issuer.require_auth();
        storage::set_liquidator(e, &asset, &who, allowed);
        LiquidatorSet {
            asset,
            who,
            allowed,
        }
        .publish(e);
    }

    // ------------------------------------------------------------ market / queue

    /// Pays `min(amount, bond)` tUSDC to `to` and returns what was paid.
    ///
    /// Only the asset's credit-market (after a clawback or a redemption
    /// shortfall) or its redemption queue (`force_settle`) may draw, both
    /// wired by the Moku admin, and the caller contract must authorize the
    /// call. The money always goes to the market, which repays the debt.
    pub fn draw_bond(
        e: &Env,
        caller: Address,
        asset: Address,
        amount: i128,
        to: Address,
    ) -> Result<i128, RegistryError> {
        caller.require_auth();
        storage::bump_instance(e);
        storage::issuer(e, &asset); // must be registered
        let market = storage::market(e, &asset);
        let is_market = market == Some(caller.clone());
        let is_queue = storage::queue(e, &asset) == Some(caller);
        if !is_market && !is_queue {
            return Err(RegistryError::NotMarket);
        }
        if market != Some(to.clone()) {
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

    // ------------------------------------------------------------ views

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

    /// True when the issuer is registered, active and its bond covers
    /// `min_bond`. credit-market requires this for new collateral and borrows.
    pub fn bond_ok(e: &Env, asset: Address) -> bool {
        if !storage::has_issuer(e, &asset) {
            return false;
        }
        let info = storage::issuer(e, &asset);
        let params = storage::params(e, &asset);
        info.active && storage::bond(e, &asset) >= params.min_bond
    }
}

/// Exposes get_owner, transfer_ownership, accept_ownership, renounce_ownership.
#[contractimpl(contracttrait)]
impl Ownable for IssuerRegistry {}

#[cfg(test)]
mod test;
