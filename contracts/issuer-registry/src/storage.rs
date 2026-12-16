//! Storage layout. Everything per issuer is keyed by the collateral asset
//! (tTBILL SAC address), so one registry can serve many issuers later.

use moku_types::{
    INSTANCE_BUMP, INSTANCE_THRESHOLD, IssuerInfo, PERSISTENT_BUMP, PERSISTENT_THRESHOLD,
    RegistryError, RiskParams,
};
use soroban_sdk::{Address, Env, contracttype, panic_with_error};

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// instance: tUSDC SAC the bond is posted in
    BondToken,
    /// persistent: IssuerInfo
    Issuer(Address),
    /// persistent: i128 bond balance
    Bond(Address),
    /// persistent: RiskParams
    Params(Address),
    /// persistent: true when `who` may bid in auctions for `asset`
    Liquidator(Address, Address),
    /// persistent: the credit-market allowed to draw the bond
    Market(Address),
    /// persistent: the redemption queue allowed to draw the bond (admin-wired)
    Queue(Address),
}

pub fn bump_instance(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_BUMP);
}

fn get_persistent<V: soroban_sdk::TryFromVal<Env, soroban_sdk::Val>>(
    e: &Env,
    key: &DataKey,
) -> Option<V> {
    let value = e.storage().persistent().get::<DataKey, V>(key);
    if value.is_some() {
        e.storage()
            .persistent()
            .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
    }
    value
}

fn set_persistent<V: soroban_sdk::IntoVal<Env, soroban_sdk::Val>>(
    e: &Env,
    key: &DataKey,
    value: &V,
) {
    e.storage().persistent().set(key, value);
    e.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
}

// ---- bond token ----

pub fn bond_token(e: &Env) -> Address {
    e.storage().instance().get(&DataKey::BondToken).unwrap()
}

pub fn set_bond_token(e: &Env, token: &Address) {
    e.storage().instance().set(&DataKey::BondToken, token);
}

// ---- issuer ----

pub fn has_issuer(e: &Env, asset: &Address) -> bool {
    e.storage()
        .persistent()
        .has(&DataKey::Issuer(asset.clone()))
}

/// Issuer info or `NotRegistered`.
pub fn issuer(e: &Env, asset: &Address) -> IssuerInfo {
    get_persistent(e, &DataKey::Issuer(asset.clone()))
        .unwrap_or_else(|| panic_with_error!(e, RegistryError::NotRegistered))
}

pub fn set_issuer(e: &Env, asset: &Address, info: &IssuerInfo) {
    set_persistent(e, &DataKey::Issuer(asset.clone()), info);
}

// ---- bond ----

pub fn bond(e: &Env, asset: &Address) -> i128 {
    get_persistent(e, &DataKey::Bond(asset.clone())).unwrap_or(0)
}

pub fn set_bond(e: &Env, asset: &Address, amount: i128) {
    set_persistent(e, &DataKey::Bond(asset.clone()), &amount);
}

// ---- params ----

pub fn params(e: &Env, asset: &Address) -> RiskParams {
    get_persistent(e, &DataKey::Params(asset.clone()))
        .unwrap_or_else(|| panic_with_error!(e, RegistryError::NotRegistered))
}

pub fn set_params(e: &Env, asset: &Address, params: &RiskParams) {
    set_persistent(e, &DataKey::Params(asset.clone()), params);
}

// ---- liquidators ----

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

// ---- market ----

pub fn market(e: &Env, asset: &Address) -> Option<Address> {
    get_persistent(e, &DataKey::Market(asset.clone()))
}

pub fn set_market(e: &Env, asset: &Address, market: &Address) {
    set_persistent(e, &DataKey::Market(asset.clone()), market);
}

// ---- redemption queue ----

pub fn queue(e: &Env, asset: &Address) -> Option<Address> {
    get_persistent(e, &DataKey::Queue(asset.clone()))
}

pub fn set_queue(e: &Env, asset: &Address, queue: &Address) {
    set_persistent(e, &DataKey::Queue(asset.clone()), queue);
}
