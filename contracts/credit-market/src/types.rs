use soroban_sdk::{Address, contracttype};

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum PositionStatus {
    Active,
    InAuction,
    InRedemption,
    Impaired,
    Closed,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Position {
    pub collateral: i128,
    pub debt_shares: i128,
    pub status: PositionStatus,
    pub frozen: bool,
    /// When the issuer set `frozen`; 0 while not frozen.
    pub frozen_at: u64,
    pub claim_id: u64,
}

impl Position {
    pub fn empty() -> Self {
        Position {
            collateral: 0,
            debt_shares: 0,
            status: PositionStatus::Active,
            frozen: false,
            frozen_at: 0,
            claim_id: 0,
        }
    }
}

/// Dutch auction of an unhealthy position (bonus rises linearly from 0 to `max_bonus_bps`).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Auction {
    pub start: u64,
    pub end: u64,
    pub max_repay: i128,
    pub repaid: i128,
    pub paused: bool,
}

/// Frozen-debt redemption record awaiting settlement from `queue`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Redemption {
    pub claim_id: u64,
    pub borrower: Address,
    pub queue: Address,
    pub collateral: i128,
    pub debt: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateModel {
    pub base_bps: u32,
    pub slope1_bps: u32,
    pub kink_bps: u32,
    pub slope2_bps: u32,
    pub reserve_factor_bps: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    pub collateral: Address,
    pub debt: Address,
    pub oracle: Address,
    pub registry: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketState {
    // Supply shares are the mkUSDC total supply (OZ storage), not kept here.
    pub total_debt_shares: i128,
    pub borrow_index: i128,
    /// tUSDC held by the market (includes `reserves`).
    pub cash: i128,
    pub reserves: i128,
    pub booked_collateral: i128,
    /// Frozen debt of positions awaiting redemption settlement.
    pub in_redemption: i128,
    pub last_accrual: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account {
    pub collateral: i128,
    pub debt: i128,
    pub collateral_value: i128,
    pub borrow_limit: i128,
    pub health_factor: i128,
    pub liquidation_price: i128,
    pub status: PositionStatus,
    pub frozen: bool,
}
