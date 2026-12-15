//! Storage layout.

use moku_types::{
    Asset, INSTANCE_BUMP, INSTANCE_THRESHOLD, OracleError, PERSISTENT_BUMP, PERSISTENT_THRESHOLD,
    PriceData,
};
use soroban_sdk::{Address, Env, Vec, contracttype, panic_with_error};

use crate::types::AssetCfg;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// instance: Vec<Asset> of configured assets (SEP-40 `assets()`)
    Assets,
    /// persistent: AssetCfg
    AssetCfg(Asset),
    /// persistent: Address allowed to change hours / publishers (the issuer)
    AssetAdmin(Asset),
    /// persistent: PriceData last pushed by a Push source
    Pushed(Asset, u32),
}

pub fn bump_instance(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_BUMP);
}

fn bump(e: &Env, key: &DataKey) {
    e.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
}

// ---- assets list ----

pub fn assets(e: &Env) -> Vec<Asset> {
    e.storage()
        .instance()
        .get(&DataKey::Assets)
        .unwrap_or(Vec::new(e))
}

pub fn set_assets(e: &Env, assets: &Vec<Asset>) {
    e.storage().instance().set(&DataKey::Assets, assets);
}

// ---- asset config ----

pub fn try_cfg(e: &Env, asset: &Asset) -> Option<AssetCfg> {
    let key = DataKey::AssetCfg(asset.clone());
    let cfg = e.storage().persistent().get(&key);
    if cfg.is_some() {
        bump(e, &key);
    }
    cfg
}

/// Config or `AssetNotSupported`.
pub fn cfg(e: &Env, asset: &Asset) -> AssetCfg {
    try_cfg(e, asset).unwrap_or_else(|| panic_with_error!(e, OracleError::AssetNotSupported))
}

pub fn set_cfg(e: &Env, asset: &Asset, cfg: &AssetCfg) {
    let key = DataKey::AssetCfg(asset.clone());
    e.storage().persistent().set(&key, cfg);
    bump(e, &key);
}

pub fn remove_cfg(e: &Env, asset: &Asset) {
    e.storage()
        .persistent()
        .remove(&DataKey::AssetCfg(asset.clone()));
    e.storage()
        .persistent()
        .remove(&DataKey::AssetAdmin(asset.clone()));
}

// ---- asset admin ----

pub fn asset_admin(e: &Env, asset: &Asset) -> Address {
    let key = DataKey::AssetAdmin(asset.clone());
    let admin = e
        .storage()
        .persistent()
        .get(&key)
        .unwrap_or_else(|| panic_with_error!(e, OracleError::AssetNotSupported));
    bump(e, &key);
    admin
}

pub fn set_asset_admin(e: &Env, asset: &Asset, admin: &Address) {
    let key = DataKey::AssetAdmin(asset.clone());
    e.storage().persistent().set(&key, admin);
    bump(e, &key);
}

// ---- pushed prices ----

pub fn pushed(e: &Env, asset: &Asset, source_id: u32) -> Option<PriceData> {
    let key = DataKey::Pushed(asset.clone(), source_id);
    let p = e.storage().persistent().get(&key);
    if p.is_some() {
        bump(e, &key);
    }
    p
}

pub fn set_pushed(e: &Env, asset: &Asset, source_id: u32, price: &PriceData) {
    let key = DataKey::Pushed(asset.clone(), source_id);
    e.storage().persistent().set(&key, price);
    bump(e, &key);
}
