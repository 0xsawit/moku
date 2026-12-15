//! Events. Topic 0 is the snake_case struct name.

use moku_types::Asset;
use soroban_sdk::{Address, contractevent};

use crate::types::{AssetCfg, MarketHours};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PricePushed {
    #[topic]
    pub asset: Asset,
    #[topic]
    pub source_id: u32,
    pub price: i128,
    pub timestamp: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetSet {
    #[topic]
    pub asset: Asset,
    pub cfg: AssetCfg,
    pub asset_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetRemoved {
    #[topic]
    pub asset: Asset,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HoursSet {
    #[topic]
    pub asset: Asset,
    pub hours: MarketHours,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublisherSet {
    #[topic]
    pub asset: Asset,
    #[topic]
    pub source_id: u32,
    pub publisher: Address,
}
