pub use moku_types::storage::bump_instance;
use moku_types::storage::{get_persistent, set_persistent};
use moku_types::{Asset, OracleError, PriceData};
use soroban_sdk::{Address, Env, Vec, contracttype, panic_with_error};

use crate::types::AssetCfg;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// Configured assets (SEP-40 `assets()`).
    Assets,
    AssetCfg(Asset),
    /// Allowed to change hours / publishers (the issuer).
    AssetAdmin(Asset),
    /// Last price pushed by a Push source.
    Pushed(Asset, u32),
}

pub fn assets(e: &Env) -> Vec<Asset> {
    e.storage()
        .instance()
        .get(&DataKey::Assets)
        .unwrap_or_else(|| Vec::new(e))
}

pub fn set_assets(e: &Env, assets: &Vec<Asset>) {
    e.storage().instance().set(&DataKey::Assets, assets);
}

pub fn try_cfg(e: &Env, asset: &Asset) -> Option<AssetCfg> {
    get_persistent(e, &DataKey::AssetCfg(asset.clone()))
}

/// Config or `AssetNotSupported`.
pub fn cfg(e: &Env, asset: &Asset) -> AssetCfg {
    try_cfg(e, asset).unwrap_or_else(|| panic_with_error!(e, OracleError::AssetNotSupported))
}

pub fn set_cfg(e: &Env, asset: &Asset, cfg: &AssetCfg) {
    set_persistent(e, &DataKey::AssetCfg(asset.clone()), cfg);
}

pub fn remove_cfg(e: &Env, asset: &Asset) {
    e.storage()
        .persistent()
        .remove(&DataKey::AssetCfg(asset.clone()));
    e.storage()
        .persistent()
        .remove(&DataKey::AssetAdmin(asset.clone()));
}

pub fn asset_admin(e: &Env, asset: &Asset) -> Address {
    get_persistent(e, &DataKey::AssetAdmin(asset.clone()))
        .unwrap_or_else(|| panic_with_error!(e, OracleError::AssetNotSupported))
}

pub fn set_asset_admin(e: &Env, asset: &Asset, admin: &Address) {
    set_persistent(e, &DataKey::AssetAdmin(asset.clone()), admin);
}

pub fn pushed(e: &Env, asset: &Asset, source_id: u32) -> Option<PriceData> {
    get_persistent(e, &DataKey::Pushed(asset.clone(), source_id))
}

pub fn set_pushed(e: &Env, asset: &Asset, source_id: u32, price: &PriceData) {
    set_persistent(e, &DataKey::Pushed(asset.clone(), source_id), price);
}

pub fn remove_pushed(e: &Env, asset: &Asset, source_id: u32) {
    e.storage()
        .persistent()
        .remove(&DataKey::Pushed(asset.clone(), source_id));
}
