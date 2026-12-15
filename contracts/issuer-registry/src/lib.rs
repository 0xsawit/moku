#![no_std]
//! Moku issuer registry: issuer status and asset policy per RWA issuer
//!
//! STUB: only ownership is set up for now, using OpenZeppelin's `Ownable`
//! (two-step ownership transfer, like OZ Ownable2Step in Solidity). The real
//! logic comes in later steps of the build plan.
use soroban_sdk::{Address, Env, contract, contractimpl};
use stellar_access::ownable::{self as ownable, Ownable};

#[contract]
pub struct IssuerRegistry;

#[contractimpl]
impl IssuerRegistry {
    /// Runs once at deploy time (like a Solidity constructor).
    pub fn __constructor(e: &Env, owner: Address) {
        ownable::set_owner(e, &owner);
    }
}

/// Exposes get_owner, transfer_ownership, accept_ownership, renounce_ownership.
/// Owner-only functions can later use `#[stellar_macros::only_owner]`.
#[contractimpl(contracttrait)]
impl Ownable for IssuerRegistry {}

#[cfg(test)]
mod test;
