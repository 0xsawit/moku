#![cfg(test)]
use super::*;
use soroban_sdk::{Env, testutils::Address as _};

#[test]
fn stores_admin() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let id = env.register(RedemptionQueue, (&admin,));
    let client = RedemptionQueueClient::new(&env, &id);
    assert_eq!(client.admin(), admin);
}
