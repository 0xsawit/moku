#![cfg(test)]
use super::*;
use soroban_sdk::{Env, testutils::Address as _};

#[test]
fn sets_owner_and_bond_token() {
    let env = Env::default();
    let owner = Address::generate(&env);
    let bond_token = Address::generate(&env);
    let id = env.register(IssuerRegistry, (&owner, &bond_token));
    let client = IssuerRegistryClient::new(&env, &id);
    assert_eq!(client.get_owner(), Some(owner));
    assert_eq!(client.bond_token(), bond_token);
}
