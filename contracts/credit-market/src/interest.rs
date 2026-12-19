//! Interest: kinked rate curve and borrow-index accrual.
//!
//! Debt is stored as shares of a growing `borrow_index` (like Compound's
//! `borrowIndex`): `debt = debt_shares * borrow_index / 1e12`. Accrual is
//! linear per call: `index += index * apr * dt / (10_000 * 1 year)`.

use moku_types::{
    BPS, INDEX_SCALE, SECONDS_PER_YEAR,
    math::{mul_div_ceil, mul_div_floor},
};

use crate::errors::MarketError;
use crate::types::{MarketState, RateModel};

pub fn validate(r: &RateModel) -> Result<(), MarketError> {
    let total_bps = r.base_bps as u64 + r.slope1_bps as u64 + r.slope2_bps as u64;
    let ok = r.kink_bps > 0
        && r.kink_bps < 10_000
        && r.reserve_factor_bps <= 5_000
        && total_bps <= 100_000; // max 1000% APR
    if ok {
        Ok(())
    } else {
        Err(MarketError::InvalidRateModel)
    }
}

/// Total debt including interest, rounded up (against the borrower).
pub fn total_debt(s: &MarketState) -> i128 {
    mul_div_ceil(s.total_debt_shares, s.borrow_index, INDEX_SCALE)
}

/// What suppliers own: cash + debt + debt waiting for the redemption
/// queue - reserves.
pub fn total_assets(s: &MarketState) -> i128 {
    (s.cash + total_debt(s) + s.in_redemption - s.reserves).max(0)
}

/// tUSDC that can leave the market (borrows, supplier withdrawals).
pub fn available_cash(s: &MarketState) -> i128 {
    s.cash - s.reserves
}

/// Utilization in bps: tUSDC out of the market (debt + debt waiting for
/// the redemption queue) / total assets, capped at 100%.
pub fn utilization_bps(s: &MarketState) -> u32 {
    let assets = total_assets(s);
    if assets <= 0 {
        return 0;
    }
    mul_div_floor(total_debt(s) + s.in_redemption, BPS, assets).min(BPS) as u32
}

/// base + slope1 * min(u, kink) / kink + slope2 * max(u - kink, 0) / (1 - kink)
pub fn borrow_apr_bps(r: &RateModel, util_bps: u32) -> u32 {
    let u = util_bps as u64;
    let kink = r.kink_bps as u64;
    let below = u.min(kink);
    let above = u.saturating_sub(kink);
    let apr = r.base_bps as u64
        + r.slope1_bps as u64 * below / kink
        + r.slope2_bps as u64 * above / (10_000 - kink);
    apr as u32
}

/// Share of total assets actively accruing interest, in bps (`total_debt / total_assets`).
/// Differs from `utilization_bps` while frozen debt sits in `in_redemption`.
pub fn earning_utilization_bps(s: &MarketState) -> u32 {
    let assets = total_assets(s);
    if assets <= 0 {
        return 0;
    }
    mul_div_floor(total_debt(s), BPS, assets).min(BPS) as u32
}

/// borrow APR * earning utilization * (1 - reserve factor)
pub fn supply_apr_bps(r: &RateModel, borrow_apr_bps: u32, earning_util_bps: u32) -> u32 {
    (borrow_apr_bps as u64 * earning_util_bps as u64 * (10_000 - r.reserve_factor_bps as u64)
        / 100_000_000) as u32
}

/// State after accruing interest up to `now` (pure; the caller stores it).
pub fn accrued(s: &MarketState, r: &RateModel, now: u64) -> MarketState {
    let mut s = s.clone();
    if now <= s.last_accrual {
        return s;
    }
    let dt = (now - s.last_accrual) as i128;
    s.last_accrual = now;
    if s.total_debt_shares == 0 {
        return s;
    }

    let apr = borrow_apr_bps(r, utilization_bps(&s)) as i128;
    let debt_before = total_debt(&s);
    let index_delta = mul_div_floor(s.borrow_index, apr * dt, BPS * SECONDS_PER_YEAR);
    s.borrow_index += index_delta;

    let interest = total_debt(&s) - debt_before;
    s.reserves += mul_div_floor(interest, r.reserve_factor_bps as i128, BPS);
    s
}

#[cfg(test)]
mod test {
    use super::*;

    fn model() -> RateModel {
        RateModel {
            base_bps: 100,
            slope1_bps: 600,
            kink_bps: 8_000,
            slope2_bps: 5_300,
            reserve_factor_bps: 1_000,
        }
    }

    #[test]
    fn curve_matches_decided_points() {
        let r = model();
        assert_eq!(borrow_apr_bps(&r, 0), 100); //       1% at 0%
        assert_eq!(borrow_apr_bps(&r, 8_000), 700); //   7% at the kink
        assert_eq!(borrow_apr_bps(&r, 10_000), 6_000); // 60% at 100%
        // the app design's example: 68.8% util -> 6.16% borrow, 3.81% supply
        let borrow = borrow_apr_bps(&r, 6_880);
        assert_eq!(borrow, 616);
        assert_eq!(supply_apr_bps(&r, borrow, 6_880), 381);
    }

    #[test]
    fn one_year_at_80pct_util_adds_7pct() {
        let r = model();
        let s = MarketState {
            total_debt_shares: 800 * 10_000_000,
            borrow_index: INDEX_SCALE,
            cash: 200 * 10_000_000,
            reserves: 0,
            booked_collateral: 0,
            in_redemption: 0,
            last_accrual: 0,
        };
        let after = accrued(&s, &r, SECONDS_PER_YEAR as u64);
        assert_eq!(after.borrow_index, INDEX_SCALE * 107 / 100);
        assert_eq!(total_debt(&after), 856 * 10_000_000); // 800 + 7%
        assert_eq!(after.reserves, 56 * 1_000_000); // 10% of 56 interest
    }

    #[test]
    fn utilization_is_capped_before_the_cast() {
        // debt 2^32 + 5 against assets of 10_000: 2^32 + 5 bps, which a
        // u32 cast would wrap to 5
        let debt = (1i128 << 32) + 5;
        let s = MarketState {
            total_debt_shares: debt,
            borrow_index: INDEX_SCALE,
            cash: 0,
            reserves: debt - 10_000,
            booked_collateral: 0,
            in_redemption: 0,
            last_accrual: 0,
        };
        assert_eq!(total_assets(&s), 10_000);
        assert_eq!(utilization_bps(&s), 10_000);
    }

    #[test]
    fn no_debt_only_moves_the_clock() {
        let s = MarketState {
            total_debt_shares: 0,
            borrow_index: INDEX_SCALE,
            cash: 0,
            reserves: 0,
            booked_collateral: 0,
            in_redemption: 0,
            last_accrual: 5,
        };
        let after = accrued(&s, &model(), 100);
        assert_eq!(after.borrow_index, INDEX_SCALE);
        assert_eq!(after.last_accrual, 100);
    }
}
