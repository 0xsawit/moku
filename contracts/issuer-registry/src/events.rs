use moku_types::RiskParams;
use soroban_sdk::{Address, String, contractevent};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IssuerRegistered {
    #[topic]
    pub asset: Address,
    #[topic]
    pub issuer: Address,
    pub name: String,
    pub bond: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IssuerRotated {
    #[topic]
    pub asset: Address,
    pub old_issuer: Address,
    pub new_issuer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BondPosted {
    #[topic]
    pub asset: Address,
    pub amount: i128,
    pub new_balance: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BondWithdrawn {
    #[topic]
    pub asset: Address,
    pub amount: i128,
    pub new_balance: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BondDrawn {
    #[topic]
    pub asset: Address,
    #[topic]
    pub to: Address,
    pub amount: i128,
    pub new_balance: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidatorSet {
    #[topic]
    pub asset: Address,
    #[topic]
    pub who: Address,
    pub allowed: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParamsSet {
    #[topic]
    pub asset: Address,
    pub params: RiskParams,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketSet {
    #[topic]
    pub asset: Address,
    pub market: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActiveSet {
    #[topic]
    pub asset: Address,
    pub active: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueueSet {
    #[topic]
    pub asset: Address,
    pub queue: Address,
}
