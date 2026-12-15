//! Events. Topic 0 is the snake_case struct name.

use soroban_sdk::{Address, contractevent};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Enqueued {
    #[topic]
    pub claim_id: u64,
    #[topic]
    pub market: Address,
    pub borrower: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Settled {
    #[topic]
    pub claim_id: u64,
    pub paid: i128,
    /// NAV (USD, 14 dp) the payout was computed from.
    pub nav: i128,
    pub forced: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketAllowed {
    #[topic]
    pub market: Address,
    pub allowed: bool,
}
