//! Market types (docs/contracts-spec.md section 4).

use soroban_sdk::{Address, contracttype};

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum PositionStatus {
    Active,
    /// Auction running (liquidation PR).
    InAuction,
    /// Collateral sent to the redemption queue, waiting for the issuer.
    InRedemption,
    /// Frozen or clawed back; normal actions blocked.
    Impaired,
    Closed,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Position {
    /// tTBILL booked for this borrower (7 dp).
    pub collateral: i128,
    /// debt = debt_shares * borrow_index / 1e12
    pub debt_shares: i128,
    pub status: PositionStatus,
    /// Issuer freeze flag, per position (not a SAC freeze of the market).
    pub frozen: bool,
    /// Redemption claim while `InRedemption` (and after it settles); 0 = none.
    pub claim_id: u64,
}

impl Position {
    pub fn empty() -> Self {
        Position {
            collateral: 0,
            debt_shares: 0,
            status: PositionStatus::Active,
            frozen: false,
            claim_id: 0,
        }
    }
}

/// Dutch auction of an unhealthy position. The liquidation bonus grows
/// linearly from 0 at `start` to `max_bonus_bps` at `end`; bids are still
/// accepted after `end` (at the max bonus) until someone calls
/// `expire_auction`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Auction {
    pub start: u64,
    /// start + auction_window_secs
    pub end: u64,
    /// close_factor * debt when the auction started.
    pub max_repay: i128,
    /// tUSDC repaid by bids so far.
    pub repaid: i128,
}

/// A position whose collateral went to the redemption queue. Its debt is
/// frozen (no more interest) until the queue pays.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Redemption {
    pub claim_id: u64,
    pub borrower: Address,
    /// Queue that holds the collateral; only it may call back.
    pub queue: Address,
    /// tTBILL sent to the queue.
    pub collateral: i128,
    /// Debt at the time of the expiry, frozen.
    pub debt: i128,
}

/// Kinked utilization curve (values decided 2026-12-15):
/// 1% at 0%, 7% at the 80% kink, 60% at 100%, 10% of interest to reserves.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateModel {
    pub base_bps: u32,
    pub slope1_bps: u32,
    pub kink_bps: u32,
    pub slope2_bps: u32,
    pub reserve_factor_bps: u32,
}

/// Addresses the market is wired to. Set once in the constructor.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    /// tTBILL SAC
    pub collateral: Address,
    /// tUSDC SAC
    pub debt: Address,
    pub oracle: Address,
    pub registry: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketState {
    // Supply shares are the mkUSDC total supply (OZ storage), not kept here.
    pub total_debt_shares: i128,
    /// 1e12 at start, grows with interest.
    pub borrow_index: i128,
    /// tUSDC the market holds (includes reserves).
    pub cash: i128,
    /// Protocol share of interest, part of `cash`, not owed to suppliers.
    pub reserves: i128,
    /// Sum of all positions' collateral.
    pub booked_collateral: i128,
    /// Frozen debt of positions waiting for the redemption queue. Still owed
    /// to suppliers, but earns no interest.
    pub in_redemption: i128,
    pub last_accrual: u64,
}

/// One borrower's position as the UI shows it.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account {
    pub collateral: i128,
    /// Including interest up to now.
    pub debt: i128,
    /// tUSDC value of the collateral at the oracle price.
    pub collateral_value: i128,
    /// Max debt at `max_ltv_bps`.
    pub borrow_limit: i128,
    /// 1e7 = 1.0; `i128::MAX` without debt.
    pub health_factor: i128,
    /// tTBILL price (14 dp, in USDC) at which HF hits 1; 0 without debt.
    pub liquidation_price: i128,
    pub status: PositionStatus,
    pub frozen: bool,
}
