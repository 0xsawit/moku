use soroban_sdk::{Env, IntoVal, TryFromVal, Val};

use crate::constants::{INSTANCE_BUMP, INSTANCE_THRESHOLD, PERSISTENT_BUMP, PERSISTENT_THRESHOLD};

pub fn bump_instance(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_BUMP);
}

/// Reads a persistent entry and extends its TTL when it exists.
pub fn get_persistent<K, V>(e: &Env, key: &K) -> Option<V>
where
    K: IntoVal<Env, Val>,
    V: TryFromVal<Env, Val>,
{
    let value = e.storage().persistent().get(key);
    if value.is_some() {
        e.storage()
            .persistent()
            .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
    }
    value
}

/// Writes a persistent entry and extends its TTL.
pub fn set_persistent<K, V>(e: &Env, key: &K, value: &V)
where
    K: IntoVal<Env, Val>,
    V: IntoVal<Env, Val>,
{
    e.storage().persistent().set(key, value);
    e.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_BUMP);
}

/// Stores `true` with extended TTL when enabled, or removes the key when disabled.
pub fn set_persistent_flag<K>(e: &Env, key: &K, enabled: bool)
where
    K: IntoVal<Env, Val>,
{
    if enabled {
        set_persistent(e, key, &true);
    } else {
        e.storage().persistent().remove(key);
    }
}
