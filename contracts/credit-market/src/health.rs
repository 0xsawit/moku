//! Position math. Rounding is always against the borrower.

use moku_types::{
    BPS, HF_SCALE, INDEX_SCALE, PRICE_SCALE,
    math::{mul_div_ceil, mul_div_floor},
};

use crate::types::{MarketState, Position};

/// Debt of one position including interest, rounded up.
pub fn debt(p: &Position, s: &MarketState) -> i128 {
    mul_div_ceil(p.debt_shares, s.borrow_index, INDEX_SCALE)
}

/// tUSDC value of `collateral` tTBILL at `price` (14 dp, in USDC), rounded down.
pub fn collateral_value(collateral: i128, price: i128) -> i128 {
    mul_div_floor(collateral, price, PRICE_SCALE)
}

/// Max debt at the borrow LTV.
pub fn borrow_limit(value: i128, max_ltv_bps: u32) -> i128 {
    mul_div_floor(value, max_ltv_bps as i128, BPS)
}

/// value * threshold / debt at 1e7 scale; `i128::MAX` without debt.
pub fn health_factor(value: i128, liq_threshold_bps: u32, debt: i128) -> i128 {
    if debt <= 0 {
        return i128::MAX;
    }
    let weighted = mul_div_floor(value, liq_threshold_bps as i128, BPS);
    mul_div_floor(weighted, HF_SCALE, debt)
}

/// Health factor >= 1 at `price`; always true without debt.
/// Equivalent to `health_factor(..) >= HF_SCALE` without the extra `HF_SCALE`
/// multiply/divide.
pub fn is_healthy(collateral: i128, price: i128, liq_threshold_bps: u32, debt: i128) -> bool {
    debt <= 0
        || mul_div_floor(
            collateral_value(collateral, price),
            liq_threshold_bps as i128,
            BPS,
        ) >= debt
}

/// tTBILL price (14 dp) at which the health factor reaches 1; 0 without debt.
/// Mirrors the two-step rounding of `collateral_value` and `health_factor` so
/// `is_healthy(collateral, liquidation_price(..), lt, debt)` is always true.
pub fn liquidation_price(collateral: i128, debt: i128, liq_threshold_bps: u32) -> i128 {
    if debt <= 0 || collateral <= 0 {
        return 0;
    }
    let min_value = mul_div_ceil(debt, BPS, liq_threshold_bps as i128);
    mul_div_ceil(min_value, PRICE_SCALE, collateral)
}

/// Dutch auction bonus at `now`: 0 at `start`, rising linearly to
/// `max_bonus_bps` at `end`, capped there.
pub fn bonus_bps(max_bonus_bps: u32, start: u64, end: u64, now: u64) -> u32 {
    if end <= start || now >= end {
        return max_bonus_bps;
    }
    let elapsed = now.saturating_sub(start);
    (max_bonus_bps as u64 * elapsed / (end - start)) as u32
}

/// tTBILL a liquidator gets for repaying `repay` tUSDC at `bonus_bps`:
/// `repay * (1 + bonus) / price`, rounded down (against the liquidator).
pub fn collateral_for_repay(repay: i128, bonus_bps: u32, price: i128) -> i128 {
    let with_bonus = mul_div_floor(repay, BPS + bonus_bps as i128, BPS);
    mul_div_floor(with_bonus, PRICE_SCALE, price)
}

/// Inverse of `collateral_for_repay`: the tUSDC repay that buys exactly
/// `collateral` tTBILL, rounded up (against the liquidator).
pub fn repay_for_collateral(collateral: i128, bonus_bps: u32, price: i128) -> i128 {
    let value = mul_div_ceil(collateral, price, PRICE_SCALE);
    mul_div_ceil(value, BPS, BPS + bonus_bps as i128)
}

#[cfg(test)]
mod test {
    use super::*;

    const UNIT: i128 = 10_000_000;

    #[test]
    fn spec_example_hf_1_14() {
        // 1000 tTBILL at 1.00 USDC, 700 debt, threshold 80%
        let value = collateral_value(1_000 * UNIT, PRICE_SCALE);
        assert_eq!(value, 1_000 * UNIT);
        assert_eq!(borrow_limit(value, 7_000), 700 * UNIT);
        assert_eq!(health_factor(value, 8_000, 700 * UNIT), 11_428_571); // 1.1428571
        // HF = 1 at 700 / (1000 * 0.8) = 0.875 USDC
        assert_eq!(
            liquidation_price(1_000 * UNIT, 700 * UNIT, 8_000),
            87_500_000_000_000
        );
        assert_eq!(health_factor(value, 8_000, 0), i128::MAX);
    }

    #[test]
    fn dutch_bonus_rises_linearly_then_caps() {
        assert_eq!(bonus_bps(500, 100, 220, 100), 0);
        assert_eq!(bonus_bps(500, 100, 220, 160), 250); // halfway
        assert_eq!(bonus_bps(500, 100, 220, 220), 500);
        assert_eq!(bonus_bps(500, 100, 220, 9_999), 500);
    }

    #[test]
    fn prd_worked_example() {
        // price 0.85, repay 350 at the full 5% bonus -> 367.50 USD of tTBILL
        let price = 85 * PRICE_SCALE / 100;
        let out = collateral_for_repay(350 * UNIT, 500, price);
        assert_eq!(collateral_value(out, price), 3_674_999_999); // 367.4999999
        // 1000 - out left, debt 350 -> HF 1.10
        let left = collateral_value(1_000 * UNIT - out, price);
        assert_eq!(health_factor(left, 8_000, 350 * UNIT), 11_028_571);
        // the inverse buys at least that much collateral
        let repay = repay_for_collateral(out, 500, price);
        assert!(repay <= 350 * UNIT && collateral_for_repay(repay, 500, price) >= out - 1);
    }

    fn next_u64(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    #[test]
    fn fuzz_health_factor_and_liquidation_invariants() {
        let mut seed = 0x5EED_CAFE_1234_5678u64;
        for _ in 0..2_000 {
            let collateral = (next_u64(&mut seed) % 100_000_000_000_000) as i128 + 1;
            let price = (next_u64(&mut seed) % (100 * PRICE_SCALE as u64)) as i128 + 1;
            let debt = (next_u64(&mut seed) % 100_000_000_000_000) as i128 + 1;
            let lt = (next_u64(&mut seed) % 9_500) as u32 + 1;
            let bonus = (next_u64(&mut seed) % 2_001) as u32;

            // 1. is_healthy must match health_factor >= HF_SCALE identically
            let val = collateral_value(collateral, price);
            let hf = health_factor(val, lt, debt);
            assert_eq!(is_healthy(collateral, price, lt, debt), hf >= HF_SCALE);

            // 2. Monotonicity: more collateral or less debt never worsens HF
            let val_more = collateral_value(collateral + UNIT, price);
            assert!(health_factor(val_more, lt, debt) >= hf);
            if debt > 1 {
                assert!(health_factor(val, lt, debt - 1) >= hf);
            }

            // 3. At liquidation_price (rounded up), position must be healthy
            let liq_px = liquidation_price(collateral, debt, lt);
            assert!(liq_px > 0);
            assert!(is_healthy(collateral, liq_px, lt, debt));

            // 4. Bid / inverse rounding always works against the liquidator
            let repay = (next_u64(&mut seed) % 10_000_000_000_000) as i128 + 1;
            let out = collateral_for_repay(repay, bonus, price);
            if out > 0 {
                assert!(repay_for_collateral(out, bonus, price) <= repay);
            }
            let min_repay = repay_for_collateral(collateral.min(10_000 * UNIT), bonus, price);
            assert!(collateral_for_repay(min_repay, bonus, price) >= collateral.min(10_000 * UNIT));

            // 5. Dutch auction bonus is bounded and monotonic in time
            let start = next_u64(&mut seed) % 1_000_000;
            let window = (next_u64(&mut seed) % 86_400) + 1;
            let end = start + window;
            let t1 = start + next_u64(&mut seed) % (window + 100);
            let t2 = t1 + next_u64(&mut seed) % 100;
            let b1 = bonus_bps(bonus, start, end, t1);
            let b2 = bonus_bps(bonus, start, end, t2);
            assert!(b1 <= b2 && b2 <= bonus);
            assert_eq!(bonus_bps(bonus, start, end, start), 0);
            assert_eq!(bonus_bps(bonus, start, end, end), bonus);
        }
    }
}
