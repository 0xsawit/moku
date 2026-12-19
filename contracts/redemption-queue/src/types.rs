use soroban_sdk::{Address, contracttype};

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ClaimStatus {
    Pending,
    Settled,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Claim {
    pub id: u64,
    pub market: Address,
    pub borrower: Address,
    pub asset: Address,
    pub amount: i128,
    pub created: u64,
    pub status: ClaimStatus,
    pub paid: i128,
    pub forced: bool,
    /// NAV (USD, 14 dp) at enqueue time; fallback for `force_settle` if live NAV is unavailable.
    pub enqueue_nav: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueueConfig {
    pub registry: Address,
    pub oracle: Address,
    pub pay_token: Address,
}
