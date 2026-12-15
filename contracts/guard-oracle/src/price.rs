//! The `safe_price` algorithm (docs/contracts-spec.md section 2).
//!
//! 1. Read every source, normalize, mark stale ones.
//! 2. Market closed: the NAV alone (max 96 h old) minus the haircut.
//! 3. Market open: median of fresh readings, drop readings that deviate more
//!    than `max_deviation_bps` from it, median again, require the quorum.
//! 4. If the asset has a quote asset, divide by the quote's price.

use moku_types::{
    Asset, BPS, CLOSED_NAV_MAX_AGE_SECS, OracleError, PRICE_SCALE, PriceData, math::mul_div_floor,
};
use soroban_sdk::{Env, Vec};

use crate::config::MAX_SOURCES;
use crate::hours;
use crate::sources;
use crate::storage;
use crate::types::{AssetCfg, Quote, SourceKind, SourceReading, SourceStatus};

pub struct Evaluation {
    pub result: Result<PriceData, OracleError>,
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
        eval.result = quote_price.map(|q| PriceData {
            price: mul_div_floor(price.price, PRICE_SCALE, q.price),
            timestamp: price.timestamp.min(q.timestamp),
        });
    }
    eval
}

/// USD price from this asset's own sources.
fn evaluate_usd(e: &Env, asset: &Asset, cfg: &AssetCfg) -> Evaluation {
    let now = e.ledger().timestamp();
    let market_open = hours::is_open(&cfg.hours, now);

    let mut readings = Vec::new(e);
    for src in cfg.sources.iter() {
        readings.push_back(sources::read(e, asset, &src, now));
    }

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

fn aggregate_open(
    cfg: &AssetCfg,
    readings: &mut Vec<SourceReading>,
) -> (Result<PriceData, OracleError>, u32) {
    // first median over every fresh reading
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

    // drop outliers, then median of what is left
    let mut kept = [0i128; MAX_SOURCES as usize];
    let mut k = 0;
    let mut oldest = u64::MAX;
    for i in 0..readings.len() {
        let mut r = readings.get_unchecked(i);
        if r.status != SourceStatus::Used {
            continue;
        }
        let p = r.price.unwrap();
        if (p - first).abs() * BPS / first > cfg.max_deviation_bps as i128 {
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
        Ok(PriceData {
            price,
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
) -> (Result<PriceData, OracleError>, u32) {
    let mut result = Err(OracleError::NavStale);
    let mut used = 0;
    for (i, src) in cfg.sources.iter().enumerate() {
        let i = i as u32;
        let mut r = readings.get_unchecked(i);
        let is_nav = matches!(src.kind, SourceKind::Push(ref p) if p.is_nav);
        if !is_nav {
            if r.status == SourceStatus::Used {
                r.status = SourceStatus::Ignored;
                readings.set(i, r);
            }
            continue;
        }
        let Some(nav) = r.price else { continue };
        if sources::age(now, r.timestamp) > CLOSED_NAV_MAX_AGE_SECS {
            r.status = SourceStatus::Stale;
        } else {
            r.status = SourceStatus::Used;
            used = 1;
            let price = mul_div_floor(nav, BPS - cfg.closed_haircut_bps as i128, BPS);
            result = Ok(PriceData {
                price,
                timestamp: r.timestamp,
            });
        }
        readings.set(i, r);
    }
    (result, used)
}

/// Latest issuer NAV in USD, max 96 h old. Used for redemptions (at NAV,
/// no haircut, no quote conversion).
pub fn nav(e: &Env, asset: &Asset) -> Result<PriceData, OracleError> {
    let cfg = storage::try_cfg(e, asset).ok_or(OracleError::AssetNotSupported)?;
    let src = cfg
        .sources
        .iter()
        .find(|s| matches!(s.kind, SourceKind::Push(ref p) if p.is_nav))
        .ok_or(OracleError::NavStale)?;
    let p = storage::pushed(e, asset, src.id).ok_or(OracleError::NavStale)?;
    if sources::age(e.ledger().timestamp(), p.timestamp) > CLOSED_NAV_MAX_AGE_SECS {
        return Err(OracleError::NavStale);
    }
    Ok(p)
}

/// Median of a small slice (sorted in place). Even length: mean of the two
/// middle values, rounded down.
fn median(values: &mut [i128]) -> i128 {
    values.sort_unstable();
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2
    }
}

#[cfg(test)]
mod test {
    use super::median;

    #[test]
    fn median_odd_even() {
        assert_eq!(median(&mut [3, 1, 2]), 2);
        assert_eq!(median(&mut [4, 1, 3, 2]), 2); // (2 + 3) / 2 rounded down
        assert_eq!(median(&mut [7]), 7);
    }
}
