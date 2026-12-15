//! Queue types (docs/contracts-spec.md section 5).

use soroban_sdk::{Address, contracttype};

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ClaimStatus {
    Pending,
    Settled,
}

/// tTBILL a market handed over because no approved liquidator bought it.
/// The issuer buys it back in tUSDC at NAV minus the redemption fee.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Claim {
    pub id: u64,
    /// Credit-market that gets the tUSDC (and the settle callback).
    pub market: Address,
    /// Borrower whose collateral this was (for display).
    pub borrower: Address,
    /// tTBILL SAC.
    pub asset: Address,
    /// tTBILL held for this claim, 7 dp.
    pub amount: i128,
    pub created: u64,
    pub status: ClaimStatus,
    /// tUSDC paid at settle, 7 dp.
    pub paid: i128,
    /// True when paid from the issuer bond by `force_settle`.
    pub forced: bool,
    /// Issuer NAV (USD, 14 dp) when the claim was created, 0 if there was
    /// none. `force_settle` falls back to it when the NAV has gone stale,
    /// so an issuer that stops publishing can't block the bond payout.
    pub enqueue_nav: i128,
}

/// Addresses the queue is wired to. Set once in the constructor.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueueConfig {
    pub registry: Address,
    pub oracle: Address,
    /// tUSDC SAC the issuer pays in.
    pub pay_token: Address,
}
