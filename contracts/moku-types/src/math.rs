//! Fixed-point helpers. All inputs are expected to be non-negative.
//!
//! Rounding rule for the whole protocol: always round **against the user**
//! (debt rounds up, collateral value and shares out round down). The two
//! helpers below make that choice explicit at every call site.
//!
//! Overflow panics (the release profile keeps `overflow-checks = true`), so a
//! bad input reverts the transaction instead of wrapping silently.

/// `a * b / c`, rounded down.
pub fn mul_div_floor(a: i128, b: i128, c: i128) -> i128 {
    a.checked_mul(b).expect("mul overflow") / c
}

/// `a * b / c`, rounded up.
pub fn mul_div_ceil(a: i128, b: i128, c: i128) -> i128 {
    let product = a.checked_mul(b).expect("mul overflow");
    let q = product / c;
    if product % c == 0 { q } else { q + 1 }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn floor_and_ceil() {
        assert_eq!(mul_div_floor(10, 3, 4), 7); // 7.5 -> 7
        assert_eq!(mul_div_ceil(10, 3, 4), 8); //  7.5 -> 8
        assert_eq!(mul_div_ceil(8, 3, 4), 6); //   exact stays exact
        assert_eq!(mul_div_floor(0, 3, 4), 0);
        assert_eq!(mul_div_ceil(0, 3, 4), 0);
    }

    #[test]
    #[should_panic(expected = "mul overflow")]
    fn overflow_panics() {
        mul_div_floor(i128::MAX, 2, 1);
    }
}
