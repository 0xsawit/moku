pub use moku_types::storage::bump_instance;
use moku_types::storage::{get_persistent, set_persistent, set_persistent_flag};
use soroban_sdk::{Address, Env, Vec, contracttype};

use crate::types::{Claim, QueueConfig};

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Config,
    /// Next claim id (starts at 1).
    NextId,
    Claim(u64),
    /// Markets allowed to enqueue.
    AllowedMarket(Address),
    /// Pending claim ids per tTBILL asset.
    Pending(Address),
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

pub fn claim(e: &Env, id: u64) -> Option<Claim> {
    get_persistent(e, &DataKey::Claim(id))
}

pub fn set_claim(e: &Env, c: &Claim) {
    set_persistent(e, &DataKey::Claim(c.id), c);
}

pub fn is_allowed_market(e: &Env, market: &Address) -> bool {
    get_persistent(e, &DataKey::AllowedMarket(market.clone())).unwrap_or(false)
}

pub fn set_allowed_market(e: &Env, market: &Address, allowed: bool) {
    set_persistent_flag(e, &DataKey::AllowedMarket(market.clone()), allowed);
}

pub fn pending(e: &Env, asset: &Address) -> Vec<u64> {
    get_persistent(e, &DataKey::Pending(asset.clone())).unwrap_or_else(|| Vec::new(e))
}

pub fn set_pending(e: &Env, asset: &Address, ids: &Vec<u64>) {
    let key = DataKey::Pending(asset.clone());
    if ids.is_empty() {
        e.storage().persistent().remove(&key);
    } else {
        set_persistent(e, &key, ids);
    }
}
