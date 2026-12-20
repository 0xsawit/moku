use soroban_sdk::{Address, contractevent};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Supply {
    #[topic]
    pub from: Address,
    pub amount: i128,
    pub shares: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawSupply {
    #[topic]
    pub to: Address,
    pub amount: i128,
    pub shares: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollateralIn {
    #[topic]
    pub borrower: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollateralOut {
    #[topic]
    pub borrower: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Borrow {
    #[topic]
    pub borrower: Address,
    pub amount: i128,
    pub debt_after: i128,
    pub hf_after: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Repay {
    #[topic]
    pub borrower: Address,
    #[topic]
    pub payer: Address,
    pub amount: i128,
    pub debt_after: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PositionFrozen {
    #[topic]
    pub borrower: Address,
    pub frozen: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Accrued {
    pub borrow_index: i128,
    pub reserves: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuctionStarted {
    #[topic]
    pub borrower: Address,
    #[topic]
    pub keeper: Address,
    pub debt: i128,
    pub max_repay: i128,
    pub end: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bid {
    #[topic]
    pub borrower: Address,
    #[topic]
    pub liquidator: Address,
    pub repay: i128,
    pub collateral_out: i128,
    pub bonus_bps: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuctionPaused {
    #[topic]
    pub borrower: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuctionResumed {
    #[topic]
    pub borrower: Address,
    pub end: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuctionClosed {
    #[topic]
    pub borrower: Address,
    pub repaid_total: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SentToRedemption {
    #[topic]
    pub borrower: Address,
    pub collateral: i128,
    pub debt: i128,
    pub claim_id: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedemptionSettled {
    #[topic]
    pub borrower: Address,
    pub usdc: i128,
    pub surplus: i128,
    pub shortfall: i128,
    pub collateral_left: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClawbackReported {
    pub shortfall: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClawbackDetected {
    #[topic]
    pub borrower: Address,
    pub taken: i128,
    pub debt_covered_by_bond: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BadDebt {
    #[topic]
    pub borrower: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SurplusClaimed {
    #[topic]
    pub borrower: Address,
    pub amount: i128,
}
