use super::*;
use soroban_sdk::{Env, testutils::Address as _};

fn rate() -> RateModel {
    RateModel { base_bps: 100, slope1_bps: 600, kink_bps: 8_000, slope2_bps: 5_300, reserve_factor_bps: 1_000 }
}

#[test]
fn constructor_wires_config() {
    let env = Env::default();
    let owner = Address::generate(&env);
    let (c, d, o, r) = (
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    );
    let id = env.register(CreditMarket, (&owner, &c, &d, &o, &r, rate()));
    let client = CreditMarketClient::new(&env, &id);
    assert_eq!(client.get_owner(), Some(owner));
    assert_eq!(client.config().collateral, c);
    assert_eq!(client.rates(), (100, 0));
}
