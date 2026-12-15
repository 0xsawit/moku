//! Clients for the external testnet feeds (verified in docs/testnet-setup.md).
//!
//! Only the functions we call are declared. Struct and field names must match
//! the feed contracts exactly, because Soroban encodes them by name.

use moku_types::{Asset, PriceData};
use soroban_sdk::{BytesN, Env, I256, String, U256, contractclient, contracterror, contracttype};

use crate::sources::{Raw, rescale};
use crate::types::{ChainlinkSource, RedStoneSource, Sep40Source};

// ---------------------------------------------------------------- SEP-40 (Reflector)

#[contractclient(name = "Sep40Client")]
#[allow(dead_code)] // only the generated client is used
pub trait Sep40Feed {
    fn lastprice(env: Env, asset: Asset) -> Option<PriceData>;
}

pub fn read_sep40(e: &Env, src: &Sep40Source) -> Raw {
    match Sep40Client::new(e, &src.contract).try_lastprice(&src.asset) {
        Ok(Ok(Some(p))) => match rescale(p.price, src.decimals) {
            Some(price) => Raw::Price(price, p.timestamp),
            None => Raw::Failed,
        },
        Ok(Ok(None)) => Raw::Missing,
        _ => Raw::Failed,
    }
}

// ---------------------------------------------------------------- RedStone

/// RedStone adapters report 8 decimals.
const REDSTONE_DECIMALS: u32 = 8;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedStonePriceData {
    /// milliseconds
    pub package_timestamp: u64,
    /// 8 decimals
    pub price: U256,
    /// milliseconds
    pub write_timestamp: u64,
}

#[contractclient(name = "RedStoneClient")]
#[allow(dead_code)] // only the generated client is used
pub trait RedStoneFeed {
    fn read_price_data_for_feed(env: Env, feed_id: String) -> RedStonePriceData;
}

pub fn read_redstone(e: &Env, src: &RedStoneSource) -> Raw {
    let Ok(Ok(data)) =
        RedStoneClient::new(e, &src.adapter).try_read_price_data_for_feed(&src.feed_id)
    else {
        return Raw::Failed;
    };
    let price = data
        .price
        .to_u128()
        .and_then(|p| i128::try_from(p).ok())
        .and_then(|p| rescale(p, REDSTONE_DECIMALS));
    match price {
        Some(p) => Raw::Price(p, data.package_timestamp / 1000),
        None => Raw::Failed,
    }
}

// ---------------------------------------------------------------- Chainlink

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Round {
    pub answer: I256,
    pub round_id: u64,
    /// seconds
    pub timestamp: u64,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ProxyReadError {
    NoDataPresent = 50,
    InvalidDecimals = 51,
    RoundsToZero = 52,
}

#[contractclient(name = "ChainlinkClient")]
#[allow(dead_code)] // only the generated client is used
pub trait ChainlinkFeed {
    fn latest_round(env: Env, data_id: BytesN<32>, decimals: u32) -> Result<Round, ProxyReadError>;
}

pub fn read_chainlink(e: &Env, src: &ChainlinkSource) -> Raw {
    match ChainlinkClient::new(e, &src.proxy).try_latest_round(&src.data_id, &src.decimals) {
        Ok(Ok(round)) => match round
            .answer
            .to_i128()
            .and_then(|a| rescale(a, src.decimals))
        {
            Some(price) => Raw::Price(price, round.timestamp),
            None => Raw::Failed,
        },
        Err(Ok(ProxyReadError::NoDataPresent)) => Raw::Missing,
        _ => Raw::Failed,
    }
}
