//! Storage layout. mkUSDC balances / supply live in OZ `stellar-tokens` keys.

use moku_types::{INSTANCE_BUMP, INSTANCE_THRESHOLD, PERSISTENT_BUMP, PERSISTENT_THRESHOLD};
use soroban_sdk::{Address, Env, contracttype};

use crate::types::{Auction, Config, MarketState, Position, RateModel, Redemption};

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// instance: Config
    Config,
    /// instance: RateModel
    Rate,
    /// instance: MarketState
    State,
    /// instance: bool
    Paused,
    /// persistent: Position
    Position(Address),
    /// persistent: Auction, while a borrower's auction runs
    Auction(Address),
    /// persistent: Redemption, per claim id until the queue pays
    Redemption(u64),
    /// persistent: i128 tUSDC owed to a borrower whose surplus transfer failed
    Unclaimed(Address),
}

pub fn bump_instance(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_BUMP);
}

pub fn config(e: &Env) -> Config {
    e.storage().instance().get(&DataKey::Config).unwrap()
}

pub fn set_config(e: &Env, c: &Config) {
    e.storage().instance().set(&DataKey::Config, c);
}

pub fn rate(e: &Env) -> RateModel {
    e.storage().instance().get(&DataKey::Rate).unwrap()
}

pub fn set_rate(e: &Env, r: &RateModel) {
    e.storage().instance().set(&DataKey::Rate, r);
}

pub fn state(e: &Env) -> MarketState {
    e.storage().instance().get(&DataKey::State).unwrap()
}

pub fn set_state(e: &Env, s: &MarketState) {
    e.storage().instance().set(&DataKey::State, s);
}

pub fn paused(e: &Env) -> bool {
    e.storage()
        .instance()
        .get(&DataKey::Paused)
        .unwrap_or(false)
}

pub fn set_paused(e: &Env, paused: bool) {
    e.storage().instance().set(&DataKey::Paused, &paused);
}

pub fn position(e: &Env, who: &Address) -> Position {
    let key = DataKey::Position(who.clone());
    match e.storage().persistent().get(&key) {
        Some(p) => {
            e.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
            p
        }
        None => Position::empty(),
    }
}

pub fn set_position(e: &Env, who: &Address, p: &Position) {
    let key = DataKey::Position(who.clone());
    e.storage().persistent().set(&key, p);
    e.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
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

pub fn auction(e: &Env, borrower: &Address) -> Option<Auction> {
    get_persistent(e, &DataKey::Auction(borrower.clone()))
}

pub fn set_auction(e: &Env, borrower: &Address, a: &Auction) {
    set_persistent(e, &DataKey::Auction(borrower.clone()), a);
}

pub fn remove_auction(e: &Env, borrower: &Address) {
    e.storage()
        .persistent()
        .remove(&DataKey::Auction(borrower.clone()));
}

pub fn redemption(e: &Env, claim_id: u64) -> Option<Redemption> {
    get_persistent(e, &DataKey::Redemption(claim_id))
}

pub fn set_redemption(e: &Env, r: &Redemption) {
    set_persistent(e, &DataKey::Redemption(r.claim_id), r);
}

pub fn remove_redemption(e: &Env, claim_id: u64) {
    e.storage()
        .persistent()
        .remove(&DataKey::Redemption(claim_id));
}

pub fn unclaimed(e: &Env, who: &Address) -> i128 {
    get_persistent(e, &DataKey::Unclaimed(who.clone())).unwrap_or(0)
}

pub fn set_unclaimed(e: &Env, who: &Address, amount: i128) {
    let key = DataKey::Unclaimed(who.clone());
    if amount == 0 {
        e.storage().persistent().remove(&key);
    } else {
        set_persistent(e, &key, &amount);
    }
}
