#![no_std]
//! Moku redemption queue: queued redemptions of tTBILL
//!
//! STUB: only ownership is set up for now, using OpenZeppelin's `Ownable`
//! (two-step ownership transfer, like OZ Ownable2Step in Solidity). The real
//! logic comes in later steps of the build plan.
use soroban_sdk::{Address, Env, contract, contractimpl};
use stellar_access::ownable::{self as ownable, Ownable};

#[contract]
pub struct RedemptionQueue;

#[contractimpl]
impl RedemptionQueue {
    /// Runs once at deploy time (like a Solidity constructor).
    pub fn __constructor(e: &Env, owner: Address) {
        ownable::set_owner(e, &owner);
    }
}

/// Exposes get_owner, transfer_ownership, accept_ownership, renounce_ownership.
/// Owner-only functions can later use `#[stellar_macros::only_owner]`.
#[contractimpl(contracttrait)]
impl Ownable for RedemptionQueue {}

#[cfg(test)]
mod test;
