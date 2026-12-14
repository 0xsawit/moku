#![no_std]
//! Moku credit market: borrow tUSDC against tTBILL collateral, issuer-aware
//!
//! STUB: only an admin is stored for now. The real logic comes in later steps
//! of the build plan.
use soroban_sdk::{Address, Env, contract, contractimpl, contracttype};

#[contracttype]
enum DataKey {
    Admin,
}

#[contract]
pub struct CreditMarket;

#[contractimpl]
impl CreditMarket {
    /// Runs once at deploy time (like a Solidity constructor).
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
    }

    /// Returns the admin address set at deploy time.
    pub fn admin(env: Env) -> Address {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .expect("admin not set")
    }
}

#[cfg(test)]
mod test;
