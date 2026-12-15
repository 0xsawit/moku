#![no_std]
//! Moku credit market: borrow tUSDC against tTBILL collateral, issuer-aware
//!
//! STUB: only ownership is set up for now, using OpenZeppelin's `Ownable`
//! (two-step ownership transfer, like OZ Ownable2Step in Solidity). The real
//! logic comes in later steps of the build plan.
use soroban_sdk::{Address, Env, contract, contractimpl};
use stellar_access::ownable::{self as ownable, Ownable};

#[contract]
pub struct CreditMarket;

#[contractimpl]
impl CreditMarket {
    /// Runs once at deploy time (like a Solidity constructor).
    pub fn __constructor(e: &Env, owner: Address) {
        ownable::set_owner(e, &owner);
    }
}

/// Exposes get_owner, transfer_ownership, accept_ownership, renounce_ownership.
/// Owner-only functions can later use `#[stellar_macros::only_owner]`.
#[contractimpl(contracttrait)]
impl Ownable for CreditMarket {}

#[cfg(test)]
mod test;
