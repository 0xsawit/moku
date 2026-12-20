//! Risk parameter validation.

use moku_types::{BPS_U32, RegistryError, RiskParams};

/// Longest Dutch auction: past a day the price has moved on anyway.
pub const MAX_AUCTION_WINDOW_SECS: u64 = 86_400;
/// Longest wait before `force_settle` may pay a claim from the bond.
pub const MAX_SETTLE_DEADLINE_SECS: u64 = 30 * 86_400;

/// Hard ranges every parameter set must respect, whoever sets it. The upper
/// bounds on the two windows keep `now + window` from overflowing and stop a
/// window so long that auctions or claims never end.
pub fn validate_ranges(p: &RiskParams) -> Result<(), RegistryError> {
    let ok = p.max_ltv_bps > 0
        && p.max_ltv_bps < p.liq_threshold_bps
        && p.liq_threshold_bps <= 9_500
        && (1..=10_000).contains(&p.close_factor_bps)
        && p.max_bonus_bps <= 2_000
        // threshold * (1 + bonus) <= 1, or a liquidation at HF 1 leaves bad debt
        && p.liq_threshold_bps as u64 * (BPS_U32 + p.max_bonus_bps) as u64
            <= BPS_U32 as u64 * BPS_U32 as u64
        && (60..=MAX_AUCTION_WINDOW_SECS).contains(&p.auction_window_secs)
        && p.redemption_fee_bps <= 500
        && (60..=MAX_SETTLE_DEADLINE_SECS).contains(&p.settle_deadline_secs)
        && p.borrow_cap >= 0
        && p.min_bond >= 0;
    if ok {
        Ok(())
    } else {
        Err(RegistryError::InvalidParams)
    }
}

/// Issuer updates on a live market may only move parameters in the safer
/// direction for suppliers and borrowers; loosening requires `admin_set_risk_params`.
pub fn check_issuer_change(old: &RiskParams, new: &RiskParams) -> Result<(), RegistryError> {
    if new.max_ltv_bps > old.max_ltv_bps
        || new.liq_threshold_bps > old.liq_threshold_bps
        || new.min_bond < old.min_bond
        || new.max_bonus_bps > old.max_bonus_bps
        || new.redemption_fee_bps > old.redemption_fee_bps
        || new.settle_deadline_secs > old.settle_deadline_secs
        || new.auction_window_secs > old.auction_window_secs
        || new.close_factor_bps < old.close_factor_bps
        || new.borrow_cap > old.borrow_cap
    {
        return Err(RegistryError::ParamIncreaseNeedsAdmin);
    }
    Ok(())
}
