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
mod storage;

use moku_types::{IssuerInfo, RiskParams};
use soroban_sdk::{Address, Env, contract, contractimpl};
use stellar_access::ownable::{self as ownable, Ownable};
use stellar_macros::only_owner;

use crate::events::{ActiveSet, MarketSet};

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
