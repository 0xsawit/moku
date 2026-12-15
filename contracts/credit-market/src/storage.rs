//! Storage layout. mkUSDC balances / supply live in OZ `stellar-tokens` keys.

use moku_types::{INSTANCE_BUMP, INSTANCE_THRESHOLD, PERSISTENT_BUMP, PERSISTENT_THRESHOLD};
use soroban_sdk::{Address, Env, contracttype};

use crate::types::{Config, MarketState, Position, RateModel};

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
