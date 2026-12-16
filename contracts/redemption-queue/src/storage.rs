//! Storage layout.

use moku_types::{
    INSTANCE_BUMP, INSTANCE_THRESHOLD, PERSISTENT_BUMP, PERSISTENT_THRESHOLD, QueueError,
};
use soroban_sdk::{Address, Env, Vec, contracttype, panic_with_error};

use crate::types::{Claim, QueueConfig};

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// instance: QueueConfig
    Config,
    /// instance: u64, next claim id (starts at 1)
    NextId,
    /// persistent: Claim
    Claim(u64),
    /// persistent: bool, markets allowed to enqueue
    AllowedMarket(Address),
    /// persistent: Vec<u64> pending claim ids per tTBILL asset
    Pending(Address),
}

pub fn bump_instance(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_BUMP);
}

fn bump(e: &Env, key: &DataKey) {
    e.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
}

pub fn config(e: &Env) -> QueueConfig {
    e.storage().instance().get(&DataKey::Config).unwrap()
}

pub fn set_config(e: &Env, c: &QueueConfig) {
    e.storage().instance().set(&DataKey::Config, c);
}

/// Returns the next claim id and advances the counter.
pub fn next_id(e: &Env) -> u64 {
    let id: u64 = e.storage().instance().get(&DataKey::NextId).unwrap_or(1);
    e.storage().instance().set(&DataKey::NextId, &(id + 1));
    id
}

/// Claim or `UnknownClaim`.
pub fn claim(e: &Env, id: u64) -> Claim {
    let key = DataKey::Claim(id);
    match e.storage().persistent().get(&key) {
        Some(c) => {
            bump(e, &key);
            c
        }
        None => panic_with_error!(e, QueueError::UnknownClaim),
    }
}

pub fn has_claim(e: &Env, id: u64) -> bool {
    e.storage().persistent().has(&DataKey::Claim(id))
}

pub fn set_claim(e: &Env, c: &Claim) {
    let key = DataKey::Claim(c.id);
    e.storage().persistent().set(&key, c);
    bump(e, &key);
}

pub fn is_allowed_market(e: &Env, market: &Address) -> bool {
    e.storage()
        .persistent()
        .get(&DataKey::AllowedMarket(market.clone()))
        .unwrap_or(false)
}

pub fn set_allowed_market(e: &Env, market: &Address, allowed: bool) {
    let key = DataKey::AllowedMarket(market.clone());
    e.storage().persistent().set(&key, &allowed);
    bump(e, &key);
}

pub fn pending(e: &Env, asset: &Address) -> Vec<u64> {
    let key = DataKey::Pending(asset.clone());
    match e.storage().persistent().get(&key) {
        Some(v) => {
            bump(e, &key);
            v
        }
        None => Vec::new(e),
    }
}

pub fn set_pending(e: &Env, asset: &Address, ids: &Vec<u64>) {
    let key = DataKey::Pending(asset.clone());
    e.storage().persistent().set(&key, ids);
    bump(e, &key);
}
