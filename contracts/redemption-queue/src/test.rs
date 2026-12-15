#![cfg(test)]
use super::*;
use soroban_sdk::{Env, testutils::Address as _};

#[test]
fn sets_owner() {
    let env = Env::default();
    let owner = Address::generate(&env);
    let id = env.register(RedemptionQueue, (&owner,));
    let client = RedemptionQueueClient::new(&env, &id);
    assert_eq!(client.get_owner(), Some(owner));
}
