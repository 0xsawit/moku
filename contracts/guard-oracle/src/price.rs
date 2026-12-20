//! The `safe_price` algorithm.
//!
//! 1. Read every source, normalize, mark stale ones.
//! 2. Market closed: the NAV alone (max 96 h old) minus the haircut, as
//!    long as it stays within `max_deviation_bps` of the other sources.
//! 3. Market open: median of fresh readings, drop readings that deviate more
//!    than `max_deviation_bps` from it, median again, require the quorum.
//! 4. If the asset has a quote asset, divide by the quote's price.

use moku_types::{Asset, BPS, CLOSED_NAV_MAX_AGE_SECS, OracleError, PRICE_SCALE, PriceData};
use soroban_sdk::{Env, Vec};

use crate::config::MAX_SOURCES;
use crate::hours;
use crate::sources;
use crate::storage;
use crate::types::{AssetCfg, Quote, SourceReading, SourceStatus};

#[derive(Clone)]
pub struct Price {
    pub safe: i128,
    /// `safe` before the closed-market haircut.
    pub fair: i128,
    pub timestamp: u64,
}

pub struct Evaluation {
    pub result: Result<Price, OracleError>,
    pub readings: Vec<SourceReading>,
    pub market_open: bool,
    pub used: u32,
}

/// Full evaluation of one asset, including the quote conversion.
pub fn evaluate(e: &Env, asset: &Asset) -> Evaluation {
    let Some(cfg) = storage::try_cfg(e, asset) else {
        return Evaluation {
            result: Err(OracleError::AssetNotSupported),
            readings: Vec::new(e),
            market_open: false,
            used: 0,
        };
    };
    let mut eval = evaluate_usd(e, asset, &cfg);

    if let (Ok(price), Quote::Asset(quote)) = (&eval.result, &cfg.quote) {
        // One level only: the quote asset's own quote is ignored, so a
        // misconfigured pair can never recurse.
        let quote_price = match storage::try_cfg(e, quote) {
            Some(quote_cfg) => evaluate_usd(e, quote, &quote_cfg).result,
            None => Err(OracleError::AssetNotSupported),
        };
        eval.result = quote_price.and_then(|q| {
            Ok(Price {
                safe: in_quote(price.safe, q.safe)?,
                fair: in_quote(price.fair, q.fair)?,
                timestamp: price.timestamp.min(q.timestamp),
            })
        });
    }
    eval
}

fn in_quote(price: i128, quote: i128) -> Result<i128, OracleError> {
    price
        .checked_mul(PRICE_SCALE)
        .map(|prod| prod / quote)
        .filter(|&p| p > 0)
        .ok_or(OracleError::InvalidPrice)
}

/// USD price from this asset's own sources.
fn evaluate_usd(e: &Env, asset: &Asset, cfg: &AssetCfg) -> Evaluation {
    let now = e.ledger().timestamp();
    let market_open = hours::is_open(&cfg.hours, now);
    let mut readings = read_all(e, asset, cfg, now);

    let (result, used) = if market_open {
        aggregate_open(cfg, &mut readings)
    } else {
        closed_nav(cfg, &mut readings, now)
    };
    Evaluation {
        result,
        readings,
        market_open,
        used,
    }
}

fn read_all(e: &Env, asset: &Asset, cfg: &AssetCfg, now: u64) -> Vec<SourceReading> {
    let mut readings = Vec::new(e);
    for src in cfg.sources.iter() {
        readings.push_back(sources::read(e, asset, &src, now));
    }
    readings
}

fn aggregate_open(
    cfg: &AssetCfg,
    readings: &mut Vec<SourceReading>,
) -> (Result<Price, OracleError>, u32) {
    let mut buf = [0i128; MAX_SOURCES as usize];
    let mut n = 0;
    for r in readings.iter() {
        if r.status == SourceStatus::Used {
            buf[n] = r.price.unwrap();
            n += 1;
        }
    }
    if n == 0 {
        return (Err(OracleError::QuorumNotMet), 0);
    }
    let first = median(&mut buf[..n]);

    let mut kept = [0i128; MAX_SOURCES as usize];
    let mut k = 0;
    let mut oldest = u64::MAX;
    for i in 0..readings.len() {
        let mut r = readings.get_unchecked(i);
        if r.status != SourceStatus::Used {
            continue;
        }
        let p = r.price.unwrap();
        if deviates(p, first, cfg.max_deviation_bps) {
            r.status = SourceStatus::Deviant;
            readings.set(i, r);
        } else {
            kept[k] = p;
            k += 1;
            oldest = oldest.min(r.timestamp);
        }
    }

    let used = k as u32;
    if used < cfg.quorum {
        return (Err(OracleError::QuorumNotMet), used);
    }
    let price = median(&mut kept[..k]);
    (
        Ok(Price {
            safe: price,
            fair: price,
            timestamp: oldest,
        }),
        used,
    )
}

/// Market closed: only the NAV counts (up to 96 h old), minus the haircut.
fn closed_nav(
    cfg: &AssetCfg,
    readings: &mut Vec<SourceReading>,
    now: u64,
) -> (Result<Price, OracleError>, u32) {
    let mut nav_idx = None;
    for (i, src) in cfg.sources.iter().enumerate() {
        let i = i as u32;
        if src.is_nav() {
            nav_idx = Some(i);
            continue;
        }
        let mut r = readings.get_unchecked(i);
        if r.status == SourceStatus::Used {
            r.status = SourceStatus::Ignored;
            readings.set(i, r);
        }
    }
    let Some(i) = nav_idx else {
        return (Err(OracleError::NavStale), 0);
    };

    let mut r = readings.get_unchecked(i);
    match validate_nav(cfg, readings, i, now) {
        Ok(nav) => {
            let factor = BPS - cfg.closed_haircut_bps as i128;
            let price = (nav.price / BPS) * factor + (nav.price % BPS) * factor / BPS;
            if price <= 0 {
                r.status = SourceStatus::Failed;
                readings.set(i, r);
                return (Err(OracleError::InvalidPrice), 0);
            }
            r.status = SourceStatus::Used;
            readings.set(i, r);
            (
                Ok(Price {
                    safe: price,
                    fair: nav.price,
                    timestamp: nav.timestamp,
                }),
                1,
            )
        }
        Err(err) => {
            if r.price.is_some() {
                r.status = match err {
                    OracleError::NavDeviant => SourceStatus::Deviant,
                    OracleError::QuorumNotMet => SourceStatus::Ignored,
                    _ => SourceStatus::Stale,
                };
                readings.set(i, r);
            }
            (Err(err), 0)
        }
    }
}

/// Latest issuer NAV in USD, max 96 h old and agreeing with recent peer
/// sources. Used for redemptions (at NAV, no haircut, no quote conversion).
pub fn nav(e: &Env, asset: &Asset) -> Result<PriceData, OracleError> {
    let cfg = storage::try_cfg(e, asset).ok_or(OracleError::AssetNotSupported)?;
    let i = cfg
        .sources
        .iter()
        .position(|s| s.is_nav())
        .ok_or(OracleError::NavStale)?;
    let now = e.ledger().timestamp();
    let readings = read_all(e, asset, &cfg, now);
    validate_nav(&cfg, &readings, i as u32, now)
}

/// Validates the NAV source at `nav_idx`: present, at most 96 h old, and
/// within `max_deviation_bps` of at least half of the non-NAV peers that
/// reported within the last 96 h.
fn validate_nav(
    cfg: &AssetCfg,
    readings: &Vec<SourceReading>,
    nav_idx: u32,
    now: u64,
) -> Result<PriceData, OracleError> {
    let r = readings.get_unchecked(nav_idx);
    let price = r.price.ok_or(OracleError::NavStale)?;
    if nav_stale(now, r.timestamp) {
        return Err(OracleError::NavStale);
    }
    check_peers(price, cfg, readings, now)?;
    Ok(PriceData {
        price,
        timestamp: r.timestamp,
    })
}

/// NAV pricing alone (closed market, redemptions) must agree within
/// `max_deviation_bps` with at least half of non-NAV peers reported within 96 h.
/// An asset that has peers needs at least one recent report.
fn check_peers(
    nav: i128,
    cfg: &AssetCfg,
    readings: &Vec<SourceReading>,
    now: u64,
) -> Result<(), OracleError> {
    if cfg.sources.iter().all(|s| s.is_nav()) {
        return Ok(());
    }
    let mut peers = 0u32;
    let mut agreeing = 0u32;
    for (src, r) in cfg.sources.iter().zip(readings.iter()) {
        if src.is_nav() {
            continue;
        }
        let Some(p) = r.price else { continue };
        if nav_stale(now, r.timestamp) {
            continue;
        }
        peers += 1;
        if !deviates(nav, p, cfg.max_deviation_bps) {
            agreeing += 1;
        }
    }
    if peers == 0 {
        return Err(OracleError::QuorumNotMet);
    }
    if agreeing < peers.div_ceil(2) {
        return Err(OracleError::NavDeviant);
    }
    Ok(())
}

fn nav_stale(now: u64, timestamp: u64) -> bool {
    sources::age(now, timestamp) > CLOSED_NAV_MAX_AGE_SECS
}

/// True when `price` is strictly more than `max_bps` away from `reference` (> 0).
/// Uses exact cross-multiplication without integer-division truncation, and
/// never overflows so one absurd price drops out instead of reverting.
fn deviates(price: i128, reference: i128, max_bps: u32) -> bool {
    let diff = price.abs_diff(reference);
    let r = reference as u128;
    let m = max_bps as u128;
    match (diff.checked_mul(BPS as u128), r.checked_mul(m)) {
        (Some(lhs), Some(rhs)) => lhs > rhs,
        (Some(_), None) => false,
        (None, Some(_)) => true,
        (None, None) => (diff >> 14) * (BPS as u128) > (r >> 14) * m,
    }
}

/// Median of a small slice of positive prices (sorted in place). Even
/// length: mean of the two middle values, rounded down, computed without
/// adding them so two huge readings can't overflow.
fn median(values: &mut [i128]) -> i128 {
    values.sort_unstable();
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        let (lo, hi) = (values[n / 2 - 1], values[n / 2]);
        lo + (hi - lo) / 2
    }
}

#[cfg(test)]
mod test {
    use super::{deviates, median};

    #[test]
    fn median_odd_even() {
        assert_eq!(median(&mut [3, 1, 2]), 2);
        assert_eq!(median(&mut [4, 1, 3, 2]), 2); // (2 + 3) / 2 rounded down
        assert_eq!(median(&mut [7]), 7);
        assert_eq!(median(&mut [i128::MAX, i128::MAX - 2]), i128::MAX - 1);
    }

    #[test]
    fn deviation_never_overflows() {
        assert!(!deviates(102, 100, 200)); // exactly 2%
        assert!(deviates(103, 100, 200));
        assert!(deviates(97, 100, 200));
        assert!(deviates(i128::MAX, 100, 200));
        assert!(!deviates(i128::MAX, i128::MAX, 200));
        assert!(deviates(1, i128::MAX, 200));
    }

    fn next_u64(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    #[test]
    fn fuzz_median_and_deviation_invariants() {
        let mut seed = 0xDEAD_BEEF_9876_5432u64;
        for _ in 0..2_000 {
            let len = (next_u64(&mut seed) % super::MAX_SOURCES as u64) as usize + 1;
            let mut vals = [0i128; super::MAX_SOURCES as usize];
            for v in &mut vals[..len] {
                let raw = next_u64(&mut seed) as i128;
                // Mix normal prices with huge values near i128::MAX
                *v = match next_u64(&mut seed) % 5 {
                    0 => i128::MAX - (raw % 10_000),
                    1 => raw + 1,
                    _ => (raw % 1_000_000_000_000_000) + 1,
                };
            }

            let mut reversed = vals;
            reversed[..len].reverse();
            let m1 = median(&mut vals[..len]);
            let m2 = median(&mut reversed[..len]);
            assert_eq!(m1, m2, "median must be permutation-invariant");
            assert!(m1 >= vals[0] && m1 <= vals[len - 1], "median out of bounds");

            // Identical values preserve the constant
            let c = vals[0];
            let mut same = [c; super::MAX_SOURCES as usize];
            assert_eq!(median(&mut same[..len]), c);

            // Deviation invariants: reflexive, overflow-safe, monotonic in max_bps
            let r = vals[len / 2];
            let p = vals[0];
            let b1 = (next_u64(&mut seed) % 5_000) as u32;
            let b2 = b1 + (next_u64(&mut seed) % 5_001) as u32;
            assert!(!deviates(r, r, b1));
            if deviates(p, r, b2) {
                assert!(deviates(p, r, b1));
            }
        }
    }
}
