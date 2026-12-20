//! mkUSDC balances / supply live in OZ `stellar-tokens` keys, not here.

pub use moku_types::storage::bump_instance;
use moku_types::storage::{get_persistent, set_persistent};
use soroban_sdk::{Address, Env, contracttype};

use crate::types::{Auction, Config, MarketState, Position, RateModel, Redemption};

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Config,
    Rate,
    State,
    Paused,
    /// When an unreconciled clawback was first reported.
    ShortfallSince,
    Position(Address),
    /// While a borrower's auction runs.
    Auction(Address),
    /// Per claim id, until the queue pays.
    Redemption(u64),
    /// tUSDC owed to a borrower whose surplus transfer failed.
    Unclaimed(Address),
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

pub fn shortfall_since(e: &Env) -> Option<u64> {
    e.storage().instance().get(&DataKey::ShortfallSince)
}

pub fn set_shortfall_since(e: &Env, at: u64) {
    e.storage().instance().set(&DataKey::ShortfallSince, &at);
}

pub fn clear_shortfall_since(e: &Env) {
    e.storage().instance().remove(&DataKey::ShortfallSince);
}

pub fn position(e: &Env, who: &Address) -> Position {
    get_persistent(e, &DataKey::Position(who.clone())).unwrap_or_else(Position::empty)
}

pub fn set_position(e: &Env, who: &Address, p: &Position) {
    set_persistent(e, &DataKey::Position(who.clone()), p);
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
