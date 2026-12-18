//! Everything per issuer is keyed by the collateral asset (tTBILL SAC
//! address), so one registry can serve many issuers.

pub use moku_types::storage::bump_instance;
use moku_types::storage::{get_persistent, set_persistent};
use moku_types::{IssuerInfo, RegistryError, RiskParams};
use soroban_sdk::{Address, Env, contracttype, panic_with_error};

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// tUSDC SAC the bond is posted in.
    BondToken,
    Issuer(Address),
    Bond(Address),
    Params(Address),
    /// (asset, who): present when `who` may bid in auctions for `asset`.
    Liquidator(Address, Address),
    /// The credit-market allowed to draw the bond.
    Market(Address),
    /// The redemption queue allowed to draw the bond (admin-wired).
    Queue(Address),
}

pub fn bond_token(e: &Env) -> Address {
    e.storage().instance().get(&DataKey::BondToken).unwrap()
}

pub fn set_bond_token(e: &Env, token: &Address) {
    e.storage().instance().set(&DataKey::BondToken, token);
}

pub fn has_issuer(e: &Env, asset: &Address) -> bool {
    e.storage()
        .persistent()
        .has(&DataKey::Issuer(asset.clone()))
}

/// Issuer info or `NotRegistered`.
pub fn issuer(e: &Env, asset: &Address) -> IssuerInfo {
    try_issuer(e, asset).unwrap_or_else(|| panic_with_error!(e, RegistryError::NotRegistered))
}

pub fn try_issuer(e: &Env, asset: &Address) -> Option<IssuerInfo> {
    get_persistent(e, &DataKey::Issuer(asset.clone()))
}

pub fn set_issuer(e: &Env, asset: &Address, info: &IssuerInfo) {
    set_persistent(e, &DataKey::Issuer(asset.clone()), info);
}

pub fn bond(e: &Env, asset: &Address) -> i128 {
    get_persistent(e, &DataKey::Bond(asset.clone())).unwrap_or(0)
}

pub fn set_bond(e: &Env, asset: &Address, amount: i128) {
    set_persistent(e, &DataKey::Bond(asset.clone()), &amount);
}

pub fn params(e: &Env, asset: &Address) -> RiskParams {
    get_persistent(e, &DataKey::Params(asset.clone()))
        .unwrap_or_else(|| panic_with_error!(e, RegistryError::NotRegistered))
}

pub fn set_params(e: &Env, asset: &Address, params: &RiskParams) {
    set_persistent(e, &DataKey::Params(asset.clone()), params);
}

pub fn is_liquidator(e: &Env, asset: &Address, who: &Address) -> bool {
    get_persistent(e, &DataKey::Liquidator(asset.clone(), who.clone())).unwrap_or(false)
}

pub fn set_liquidator(e: &Env, asset: &Address, who: &Address, allowed: bool) {
    let key = DataKey::Liquidator(asset.clone(), who.clone());
    if allowed {
        set_persistent(e, &key, &true);
    } else {
        e.storage().persistent().remove(&key);
    }
}

pub fn market(e: &Env, asset: &Address) -> Option<Address> {
    get_persistent(e, &DataKey::Market(asset.clone()))
}

pub fn set_market(e: &Env, asset: &Address, market: &Address) {
    set_persistent(e, &DataKey::Market(asset.clone()), market);
}

pub fn queue(e: &Env, asset: &Address) -> Option<Address> {
    get_persistent(e, &DataKey::Queue(asset.clone()))
}

pub fn set_queue(e: &Env, asset: &Address, queue: &Address) {
    set_persistent(e, &DataKey::Queue(asset.clone()), queue);
}
