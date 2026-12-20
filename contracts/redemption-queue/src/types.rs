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
    /// Collateral nobody has paid for yet.
    pub remaining: i128,
    /// Borrower debt the market still waits for.
    pub debt: i128,
    pub created: u64,
    pub status: ClaimStatus,
    pub paid: i128,
    pub forced: bool,
    /// NAV (or `safe_price` without a valid NAV) at enqueue time, 14 dp; used by
    /// `force_settle` when there is no live NAV.
    pub enqueue_nav: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueueConfig {
    pub registry: Address,
    pub oracle: Address,
    pub pay_token: Address,
}
