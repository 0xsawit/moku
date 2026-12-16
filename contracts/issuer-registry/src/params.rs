//! Risk parameter validation.

use moku_types::{RegistryError, RiskParams};

/// Hard ranges every parameter set must respect, whoever sets it.
pub fn validate_ranges(p: &RiskParams) -> Result<(), RegistryError> {
    let ok = p.max_ltv_bps > 0
        && p.max_ltv_bps < p.liq_threshold_bps
        && p.liq_threshold_bps <= 9_500
        && p.close_factor_bps >= 1
        && p.close_factor_bps <= 10_000
        && p.max_bonus_bps <= 2_000
        && p.auction_window_secs >= 60
        && p.redemption_fee_bps <= 500
        && p.settle_deadline_secs >= 60
        && p.borrow_cap >= 0
        && p.min_bond >= 0;
    if ok {
        Ok(())
    } else {
        Err(RegistryError::InvalidParams)
    }
}

/// Extra rule when the **issuer** changes params on a live market: it may
/// only move them in the direction that protects suppliers and borrowers.
/// - `max_ltv_bps` and `liq_threshold_bps` may only go down (decided 2026-12-15),
/// - `min_bond` may only go up (decided 2026-12-15; otherwise the issuer could
///   lower it and then withdraw the bond that protects suppliers),
/// - `max_bonus_bps`, `redemption_fee_bps` and `settle_deadline_secs` may only
///   go down (decided 2026-12-16): these are read live, so a higher bonus or
///   fee would apply to running auctions and claims, and a longer deadline
///   would keep `force_settle` from ever paying.
///
/// The other way needs the Moku admin (`admin_set_risk_params`).
pub fn check_issuer_change(old: &RiskParams, new: &RiskParams) -> Result<(), RegistryError> {
    if new.max_ltv_bps > old.max_ltv_bps
        || new.liq_threshold_bps > old.liq_threshold_bps
        || new.min_bond < old.min_bond
        || new.max_bonus_bps > old.max_bonus_bps
        || new.redemption_fee_bps > old.redemption_fee_bps
        || new.settle_deadline_secs > old.settle_deadline_secs
    {
        return Err(RegistryError::ParamIncreaseNeedsAdmin);
    }
    Ok(())
}
