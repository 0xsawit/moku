#![no_std]
//! Moku guard oracle: a manipulation-resistant USD price per asset, or a
//! refusal. Never a bad price.
//!
//! - USDC/USD: median of Reflector (SEP-40), RedStone and Chainlink.
//! - tTBILL: issuer NAV + two mock publishers pushed into this contract,
//!   returned in USDC (`quote`), with market hours: while closed only the
//!   NAV counts, minus a haircut.
//!
//! Guards: per-source staleness, deviation from the median, quorum.
//! Also exposes the SEP-40 read interface so any SEP-40 consumer can use it.

mod config;
mod events;
mod storage;
pub mod types;

use moku_types::Asset;
use soroban_sdk::{Address, Env, Vec, contract, contractimpl, panic_with_error};
use stellar_access::ownable::{self as ownable, Ownable};
use stellar_macros::only_owner;

use crate::events::{AssetRemoved, AssetSet};
use crate::types::AssetCfg;

#[contract]
pub struct GuardOracle;

#[contractimpl]
impl GuardOracle {
    pub fn __constructor(e: &Env, owner: Address) {
        ownable::set_owner(e, &owner);
    }

    // ------------------------------------------------------------ admin

    /// Adds or replaces an asset. `asset_admin` (the issuer) may later change
    /// its market hours and push publishers.
    #[only_owner]
    pub fn set_asset(e: &Env, asset: Asset, cfg: AssetCfg, asset_admin: Address) {
        storage::bump_instance(e);
        if let Err(err) = config::validate_asset(&asset, &cfg) {
            panic_with_error!(e, err);
        }
        storage::set_cfg(e, &asset, &cfg);
        storage::set_asset_admin(e, &asset, &asset_admin);

        let mut assets = storage::assets(e);
        if !assets.contains(&asset) {
            assets.push_back(asset.clone());
            storage::set_assets(e, &assets);
        }
        AssetSet { asset, cfg, asset_admin }.publish(e);
    }

    #[only_owner]
    pub fn remove_asset(e: &Env, asset: Asset) {
        storage::bump_instance(e);
        storage::cfg(e, &asset); // must exist
        storage::remove_cfg(e, &asset);
        let mut assets = storage::assets(e);
        if let Some(i) = assets.first_index_of(&asset) {
            assets.remove(i);
            storage::set_assets(e, &assets);
        }
        AssetRemoved { asset }.publish(e);
    }

    // ------------------------------------------------------------ views

    pub fn asset_cfg(e: &Env, asset: Asset) -> AssetCfg {
        storage::cfg(e, &asset)
    }

    pub fn asset_admin(e: &Env, asset: Asset) -> Address {
        storage::asset_admin(e, &asset)
    }

    /// SEP-40: every configured asset.
    pub fn assets(e: &Env) -> Vec<Asset> {
        storage::assets(e)
    }
}

/// Exposes get_owner, transfer_ownership, accept_ownership, renounce_ownership.
#[contractimpl(contracttrait)]
impl Ownable for GuardOracle {}

#[cfg(test)]
mod test;
