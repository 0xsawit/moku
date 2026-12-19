use moku_types::{Asset, BPS_U32, OracleError};

use crate::types::{AssetCfg, Hours, MarketHours, PushSource, Quote, SourceKind};

/// Upper bound on sources per asset; keeps the median a small stack sort.
pub const MAX_SOURCES: u32 = 8;

pub fn validate_asset(asset: &Asset, cfg: &AssetCfg) -> Result<(), OracleError> {
    let n = cfg.sources.len();
    if n == 0 || n > MAX_SOURCES || cfg.quorum == 0 || cfg.quorum > n {
        return Err(OracleError::InvalidConfig);
    }
    if cfg.max_deviation_bps > BPS_U32 || cfg.closed_haircut_bps >= BPS_U32 {
        return Err(OracleError::InvalidConfig);
    }
    if let Quote::Asset(q) = &cfg.quote
        && q == asset
    {
        return Err(OracleError::InvalidConfig);
    }
    if let Hours::Window(hours) = &cfg.hours {
        validate_hours(hours)?;
    }

    let mut nav_sources = 0;
    for (i, src) in cfg.sources.iter().enumerate() {
        if src.max_age_secs == 0 {
            return Err(OracleError::InvalidConfig);
        }
        match &src.kind {
            SourceKind::Sep40(s) if s.decimals > 38 => return Err(OracleError::InvalidConfig),
            SourceKind::Chainlink(s) if s.decimals > 38 => return Err(OracleError::InvalidConfig),
            _ => {}
        }
        // ids must be unique: they key the pushed prices
        for other in cfg.sources.iter().skip(i + 1) {
            if other.id == src.id {
                return Err(OracleError::InvalidConfig);
            }
        }
        if src.is_nav() {
            nav_sources += 1;
        }
    }
    // At most one NAV. A market with trading hours needs one, because the
    // NAV alone prices the asset while the market is closed.
    let has_window = matches!(cfg.hours, Hours::Window(_));
    if nav_sources > 1 || (has_window && nav_sources == 0) {
        return Err(OracleError::InvalidConfig);
    }
    Ok(())
}

pub fn validate_hours(h: &MarketHours) -> Result<(), OracleError> {
    if h.open_secs_utc >= h.close_secs_utc
        || h.close_secs_utc > 86_400
        || !(1..=0x7f).contains(&h.weekdays_mask)
    {
        return Err(OracleError::InvalidConfig);
    }
    Ok(())
}

/// Index and settings of the Push source `source_id`.
pub fn push_source(cfg: &AssetCfg, source_id: u32) -> Option<(u32, PushSource)> {
    cfg.sources
        .iter()
        .enumerate()
        .find_map(|(i, s)| match s.kind {
            SourceKind::Push(p) if s.id == source_id => Some((i as u32, p)),
            _ => None,
        })
}
