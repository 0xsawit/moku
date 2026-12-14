#![no_std]
//! Moku issuer registry: issuer status and asset policy per RWA issuer
//!
//! STUB: only an admin is stored for now. The real logic comes in later steps
//! of the build plan.
use soroban_sdk::{Address, Env, contract, contractimpl, contracttype};

#[contracttype]
enum DataKey {
    Admin,
}

#[contract]
pub struct IssuerRegistry;

#[contractimpl]
impl IssuerRegistry {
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
