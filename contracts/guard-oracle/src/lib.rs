#![no_std]
//! Moku guard oracle: a manipulation-resistant USD price per asset, or a
//! refusal. Never a bad price.
//!
//! - USDC/USD: median of Reflector (SEP-40), RedStone and Chainlink.
//! - tTBILL: issuer NAV + two mock publishers pushed into this contract,
//!   returned in USDC (`quote`), with market hours: while closed only the
//!   NAV counts, minus a haircut.
//!
//! Guards: per-source staleness, deviation from the median, quorum.
//! Also exposes the SEP-40 read interface so any SEP-40 consumer can use it.

mod config;
mod events;
mod feeds;
mod hours;
mod price;
mod sources;
mod storage;
pub mod types;

use moku_types::{Asset, LiquidationPrice, OracleError, PRICE_DECIMALS, PriceData};
use soroban_sdk::{Address, Env, Symbol, Vec, contract, contractimpl, panic_with_error};
use stellar_access::ownable::{self as ownable, Ownable};
use stellar_macros::only_owner;

use crate::events::{AssetRemoved, AssetSet, HoursSet, PricePushed, PublisherSet};
use crate::types::{AssetCfg, Hours, MarketHours, PriceDetail, SourceKind};

#[contract]
pub struct GuardOracle;

#[contractimpl]
impl GuardOracle {
    pub fn __constructor(e: &Env, owner: Address) {
        ownable::set_owner(e, &owner);
        storage::bump_instance(e);
    }

    /// Adds or replaces an asset. `asset_admin` (the issuer) may later change
    /// its market hours and push publishers.
    #[only_owner]
    pub fn set_asset(e: &Env, asset: Asset, cfg: AssetCfg, asset_admin: Address) {
        storage::bump_instance(e);
        if let Err(err) = config::validate_asset(&asset, &cfg) {
            panic_with_error!(e, err);
        }
        // Clear pushed readings for any Push source removed or changed.
        if let Some(old) = storage::try_cfg(e, &asset) {
            for src in old.sources.iter() {
                if let SourceKind::Push(old_push) = &src.kind {
                    let unchanged = cfg.sources.iter().any(|next| {
                        next.id == src.id
                            && matches!(&next.kind, SourceKind::Push(p) if p == old_push)
                    });
                    if !unchanged {
                        storage::remove_pushed(e, &asset, src.id);
                    }
                }
            }
        }
        storage::set_cfg(e, &asset, &cfg);
        storage::set_asset_admin(e, &asset, &asset_admin);

        let mut assets = storage::assets(e);
        if !assets.contains(&asset) {
            assets.push_back(asset.clone());
            storage::set_assets(e, &assets);
        }
        AssetSet {
            asset,
            cfg,
            asset_admin,
        }
        .publish(e);
    }

    #[only_owner]
    pub fn remove_asset(e: &Env, asset: Asset) {
        storage::bump_instance(e);
        let cfg = storage::cfg(e, &asset); // must exist
        for src in cfg.sources.iter() {
            if matches!(src.kind, SourceKind::Push(_)) {
                storage::remove_pushed(e, &asset, src.id);
            }
        }
        storage::remove_cfg(e, &asset);
        let mut assets = storage::assets(e);
        if let Some(i) = assets.first_index_of(&asset) {
            assets.remove(i);
            storage::set_assets(e, &assets);
        }
        AssetRemoved { asset }.publish(e);
    }

    pub fn set_market_hours(e: &Env, asset: Asset, hours: MarketHours) {
        storage::bump_instance(e);
        storage::asset_admin(e, &asset).require_auth();
        if let Err(err) = config::validate_hours(&hours) {
            panic_with_error!(e, err);
        }
        let mut cfg = storage::cfg(e, &asset);
        if !cfg.sources.iter().any(|s| s.is_nav()) {
            panic_with_error!(e, OracleError::InvalidConfig);
        }
        cfg.hours = Hours::Window(hours.clone());
        storage::set_cfg(e, &asset, &cfg);
        HoursSet { asset, hours }.publish(e);
    }

    /// Holiday / incident switch: closes the market now, so only the NAV
    /// (minus the haircut) prices the asset.
    pub fn set_force_closed(e: &Env, asset: Asset, closed: bool) {
        storage::bump_instance(e);
        storage::asset_admin(e, &asset).require_auth();
        let mut cfg = storage::cfg(e, &asset);
        let Hours::Window(mut hours) = cfg.hours else {
            panic_with_error!(e, OracleError::InvalidConfig);
        };
        hours.force_closed = closed;
        cfg.hours = Hours::Window(hours.clone());
        storage::set_cfg(e, &asset, &cfg);
        HoursSet { asset, hours }.publish(e);
    }

    /// Replaces the publisher of a Push source. The asset admin (the issuer)
    /// may rotate its own NAV key; the other publishers are there to check
    /// the issuer, so only the owner may replace them.
    pub fn set_publisher(e: &Env, asset: Asset, source_id: u32, publisher: Address) {
        storage::bump_instance(e);
        let mut cfg = storage::cfg(e, &asset);
        let Some((i, mut push)) = config::push_source(&cfg, source_id) else {
            panic_with_error!(e, OracleError::UnknownSource);
        };
        if push.is_nav {
            storage::asset_admin(e, &asset).require_auth();
        } else {
            ownable::enforce_owner_auth(e);
        }
        let changed = push.publisher != publisher;
        push.publisher = publisher.clone();
        let mut src = cfg.sources.get_unchecked(i);
        src.kind = SourceKind::Push(push);
        cfg.sources.set(i, src);
        storage::set_cfg(e, &asset, &cfg);
        if changed {
            storage::remove_pushed(e, &asset, source_id);
        }
        PublisherSet {
            asset,
            source_id,
            publisher,
        }
        .publish(e);
    }

    /// Pushes a price (14 decimals, USD) for a Push source. The issuer NAV is
    /// just `publish` on the source flagged `is_nav`.
    pub fn publish(
        e: &Env,
        publisher: Address,
        asset: Asset,
        source_id: u32,
        price: i128,
        timestamp: u64,
    ) -> Result<(), OracleError> {
        publisher.require_auth();
        storage::bump_instance(e);
        let cfg = storage::try_cfg(e, &asset).ok_or(OracleError::AssetNotSupported)?;

        let (_, push) = config::push_source(&cfg, source_id).ok_or(OracleError::UnknownSource)?;
        if push.publisher != publisher {
            return Err(OracleError::NotPublisher);
        }
        if price <= 0 {
            return Err(OracleError::InvalidPrice);
        }
        if timestamp > e.ledger().timestamp() {
            return Err(OracleError::TimestampInFuture);
        }
        if let Some(last) = storage::pushed(e, &asset, source_id)
            && timestamp <= last.timestamp
        {
            return Err(OracleError::TimestampNotIncreasing);
        }

        storage::set_pushed(e, &asset, source_id, &PriceData { price, timestamp });
        PricePushed {
            asset,
            source_id,
            price,
            timestamp,
        }
        .publish(e);
        Ok(())
    }

    /// Manipulation-resistant price (14 dp), or an error. credit-market calls
    /// this for tTBILL and gets the price in USDC (`Quote::Asset`).
    pub fn safe_price(e: &Env, asset: Asset) -> Result<PriceData, OracleError> {
        price::evaluate(e, &asset).result.map(|p| PriceData {
            price: p.safe,
            timestamp: p.timestamp,
        })
    }

    /// `safe_price` together with the price before the closed-market haircut.
    pub fn liquidation_price(e: &Env, asset: Asset) -> Result<LiquidationPrice, OracleError> {
        price::evaluate(e, &asset).result.map(|p| LiquidationPrice {
            safe: p.safe,
            fair: p.fair,
        })
    }

    /// Latest issuer NAV in USD, at most 96 h old (redemption quotes).
    pub fn nav(e: &Env, asset: Asset) -> Result<PriceData, OracleError> {
        price::nav(e, &asset)
    }

    /// Everything behind a price, for the Oracle monitor. Never fails for a
    /// supported asset: a refused price shows as `price = 0` plus `error`.
    pub fn price_detail(e: &Env, asset: Asset) -> PriceDetail {
        storage::cfg(e, &asset); // must exist; a missing quote asset is reported below
        let eval = price::evaluate(e, &asset);
        let (price, timestamp, error) = match eval.result {
            Ok(p) => (p.safe, p.timestamp, 0),
            Err(err) => (0, 0, err as u32),
        };
        PriceDetail {
            price,
            timestamp,
            market_open: eval.market_open,
            used: eval.used,
            readings: eval.readings,
            error,
        }
    }

    /// SEP-40: prices are in USD (tTBILL is the exception: quoted in USDC,
    /// see `asset_cfg(..).quote`).
    pub fn base(e: &Env) -> Asset {
        Asset::Other(Symbol::new(e, "USD"))
    }

    pub fn decimals(_e: &Env) -> u32 {
        PRICE_DECIMALS
    }

    /// Seconds between Reflector updates; our push sources have no fixed cadence.
    pub fn resolution(_e: &Env) -> u32 {
        300
    }

    /// SEP-40: `safe_price` or `None`.
    pub fn lastprice(e: &Env, asset: Asset) -> Option<PriceData> {
        Self::safe_price(e, asset).ok()
    }

    /// SEP-40 history read. No history is kept, so always `None`.
    pub fn price(_e: &Env, _asset: Asset, _timestamp: u64) -> Option<PriceData> {
        None
    }

    pub fn is_market_open(e: &Env, asset: Asset) -> bool {
        hours::is_open(&storage::cfg(e, &asset).hours, e.ledger().timestamp())
    }

    /// Last value pushed by a Push source, unchecked (for the monitor UI).
    pub fn pushed_price(e: &Env, asset: Asset, source_id: u32) -> Option<PriceData> {
        storage::pushed(e, &asset, source_id)
    }

    pub fn asset_cfg(e: &Env, asset: Asset) -> AssetCfg {
        storage::cfg(e, &asset)
    }

    pub fn asset_admin(e: &Env, asset: Asset) -> Address {
        storage::asset_admin(e, &asset)
    }

    /// SEP-40: every configured asset.
    pub fn assets(e: &Env) -> Vec<Asset> {
        storage::assets(e)
    }
}

#[contractimpl(contracttrait)]
impl Ownable for GuardOracle {}

#[cfg(test)]
mod test;
