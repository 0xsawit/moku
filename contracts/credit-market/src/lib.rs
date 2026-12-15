#![no_std]
//! Moku credit market: an isolated lending vault.
//!
//! Suppliers lend tUSDC and receive mkUSDC shares; borrowers lock tTBILL (a
//! permissioned RWA token with freeze / clawback) and borrow tUSDC against it.
//! Risk params come live from issuer-registry, prices from guard-oracle.
//!
//! This PR covers the milestone path: supply / withdraw, collateral,
//! borrow / repay, interest, the per-position freeze. Auctions, the
//! redemption fallback and `reconcile` follow in the liquidation PR.

mod errors;
mod events;
mod interest;
mod storage;
pub mod types;

pub use errors::MarketError;

use soroban_sdk::{Address, Env, contract, contractimpl, panic_with_error};
use stellar_access::ownable::{self as ownable, Ownable};
use stellar_macros::only_owner;

use crate::events::Accrued;
use crate::types::{Config, MarketState, RateModel};

#[contract]
pub struct CreditMarket;

#[contractimpl]
impl CreditMarket {
    /// `collateral` = tTBILL SAC, `debt` = tUSDC SAC.
    pub fn __constructor(
        e: &Env,
        owner: Address,
        collateral: Address,
        debt: Address,
        oracle: Address,
        registry: Address,
        rate: RateModel,
    ) {
        ownable::set_owner(e, &owner);
        if let Err(err) = interest::validate(&rate) {
            panic_with_error!(e, err);
        }
        storage::set_config(e, &Config { collateral, debt, oracle, registry });
        storage::set_rate(e, &rate);
        storage::set_state(
            e,
            &MarketState {
                total_debt_shares: 0,
                borrow_index: moku_types::INDEX_SCALE,
                cash: 0,
                reserves: 0,
                booked_collateral: 0,
                last_accrual: e.ledger().timestamp(),
            },
        );
    }

    // ------------------------------------------------------------ admin

    #[only_owner]
    pub fn set_rate_model(e: &Env, rate: RateModel) {
        if let Err(err) = interest::validate(&rate) {
            panic_with_error!(e, err);
        }
        Self::accrue_now(e); // old rate up to now, new rate from now on
        storage::set_rate(e, &rate);
    }

    /// Blocks new supply and new borrows. Repay, withdrawals and collateral
    /// moves keep working.
    #[only_owner]
    pub fn set_paused(e: &Env, paused: bool) {
        storage::bump_instance(e);
        storage::set_paused(e, paused);
    }

    // ------------------------------------------------------------ keeper / views

    /// Accrues interest up to now. Every state-changing call does this first.
    pub fn accrue(e: &Env) {
        Self::accrue_now(e);
    }

    pub fn config(e: &Env) -> Config {
        storage::config(e)
    }

    pub fn rate_model(e: &Env) -> RateModel {
        storage::rate(e)
    }

    pub fn paused(e: &Env) -> bool {
        storage::paused(e)
    }

    /// Market state with interest accrued up to now (not stored).
    pub fn state(e: &Env) -> MarketState {
        Self::current_state(e)
    }

    pub fn total_debt(e: &Env) -> i128 {
        interest::total_debt(&Self::current_state(e))
    }

    pub fn utilization_bps(e: &Env) -> u32 {
        interest::utilization_bps(&Self::current_state(e))
    }

    /// (borrow APR bps, supply APR bps) at the current utilization.
    pub fn rates(e: &Env) -> (u32, u32) {
        let r = storage::rate(e);
        let u = interest::utilization_bps(&Self::current_state(e));
        (interest::borrow_apr_bps(&r, u), interest::supply_apr_bps(&r, u))
    }
}

// ---------------------------------------------------------------- internal helpers

impl CreditMarket {
    fn current_state(e: &Env) -> MarketState {
        interest::accrued(&storage::state(e), &storage::rate(e), e.ledger().timestamp())
    }

    /// Accrue, store and return the fresh state.
    fn accrue_now(e: &Env) -> MarketState {
        storage::bump_instance(e);
        let before = storage::state(e);
        let s = Self::current_state(e);
        if s != before {
            storage::set_state(e, &s);
            if s.borrow_index != before.borrow_index {
                Accrued { borrow_index: s.borrow_index, reserves: s.reserves }.publish(e);
            }
        }
        s
    }
}

/// Exposes get_owner, transfer_ownership, accept_ownership, renounce_ownership.
#[contractimpl(contracttrait)]
impl Ownable for CreditMarket {}

#[cfg(test)]
mod test;
