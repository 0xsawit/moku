//! Reading one price source and normalizing it to 14 decimals / seconds.
//!
//! External feeds are called with the `try_*` client variants, so a broken
//! or missing feed only drops out of the median instead of reverting the
//! whole price read.

use moku_types::{Asset, PRICE_DECIMALS};
use soroban_sdk::Env;

use crate::feeds;
use crate::storage;
use crate::types::{SourceCfg, SourceKind, SourceReading, SourceStatus};

/// What a source returned, before staleness is checked.
pub enum Raw {
    /// Price (14 dp, > 0) and timestamp (seconds).
    Price(i128, u64),
    Missing,
    Failed,
}

/// Maximum future timestamp drift accepted from external feeds (5 minutes).
/// Prevents a broken feed returning far-future timestamps (or ms instead of s)
/// from saturating age to 0 and looking fresh forever.
pub const MAX_FUTURE_DRIFT_SECS: u64 = 300;

pub fn read(e: &Env, asset: &Asset, src: &SourceCfg, now: u64) -> SourceReading {
    let raw = match &src.kind {
        SourceKind::Push(_) => match storage::pushed(e, asset, src.id) {
            Some(p) => Raw::Price(p.price, p.timestamp),
            None => Raw::Missing,
        },
        SourceKind::Sep40(s) => feeds::read_sep40(e, s),
        SourceKind::RedStone(s) => feeds::read_redstone(e, s),
        SourceKind::Chainlink(s) => feeds::read_chainlink(e, s),
    };

    match raw {
        Raw::Price(price, timestamp)
            if price > 0 && timestamp <= now.saturating_add(MAX_FUTURE_DRIFT_SECS) =>
        {
            let status = if age(now, timestamp) > src.max_age_secs {
                SourceStatus::Stale
            } else {
                SourceStatus::Used
            };
            SourceReading {
                id: src.id,
                price: Some(price),
                timestamp,
                status,
            }
        }
        Raw::Price(..) | Raw::Failed => failed(src.id, SourceStatus::Failed),
        Raw::Missing => failed(src.id, SourceStatus::Missing),
    }
}

/// Age in seconds; a timestamp slightly in the future counts as fresh.
pub fn age(now: u64, timestamp: u64) -> u64 {
    now.saturating_sub(timestamp)
}

fn failed(id: u32, status: SourceStatus) -> SourceReading {
    SourceReading {
        id,
        price: None,
        timestamp: 0,
        status,
    }
}

/// Converts a fixed-point value with `from` decimals to 14 decimals.
/// Rounds down when dropping digits; `None` on overflow.
pub fn rescale(value: i128, from: u32) -> Option<i128> {
    if from > 38 {
        return None;
    }
    if from <= PRICE_DECIMALS {
        value.checked_mul(10i128.checked_pow(PRICE_DECIMALS - from)?)
    } else {
        Some(value / 10i128.checked_pow(from - PRICE_DECIMALS)?)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn rescale_up_and_down() {
        assert_eq!(rescale(99_980_963, 8), Some(99_980_963_000_000)); // RedStone 8 dp
        assert_eq!(rescale(99_991_111_724_958, 14), Some(99_991_111_724_958)); // Reflector
        assert_eq!(
            rescale(1_041_000_000_000_000_000, 18),
            Some(104_100_000_000_000)
        ); // NAV 18 dp
        assert_eq!(rescale(1, 39), None);
        assert_eq!(rescale(i128::MAX, 0), None);
    }
}
