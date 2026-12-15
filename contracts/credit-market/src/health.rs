//! Position math (docs/contracts-spec.md section 4, "Formulas").
//! Rounding is always against the borrower.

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

/// tTBILL price (14 dp) at which the health factor reaches 1; 0 without debt.
pub fn liquidation_price(collateral: i128, debt: i128, liq_threshold_bps: u32) -> i128 {
    if debt <= 0 || collateral <= 0 {
        return 0;
    }
    mul_div_ceil(
        debt,
        PRICE_SCALE * BPS,
        collateral * liq_threshold_bps as i128,
    )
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
}
