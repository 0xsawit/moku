//! Market hours: is the underlying market (e.g. US T-bills) trading now?

use crate::types::{Hours, MarketHours};

const SECS_PER_DAY: u64 = 86_400;

/// Weekday index for a unix timestamp, Monday = 0 ... Sunday = 6.
/// 1970-01-01 was a Thursday (index 3).
pub fn weekday(now: u64) -> u32 {
    ((now / SECS_PER_DAY + 3) % 7) as u32
}

pub fn is_open(hours: &Hours, now: u64) -> bool {
    match hours {
        Hours::AlwaysOpen => true,
        Hours::Window(h) => window_open(h, now),
    }
}

fn window_open(h: &MarketHours, now: u64) -> bool {
    if h.force_closed {
        return false;
    }
    let day_bit = 1u32 << weekday(now);
    let secs = (now % SECS_PER_DAY) as u32;
    h.weekdays_mask & day_bit != 0 && secs >= h.open_secs_utc && secs < h.close_secs_utc
}

#[cfg(test)]
mod test {
    use super::*;

    // Mon-Fri 13:30-20:00 UTC (NYSE)
    fn nyse() -> Hours {
        Hours::Window(MarketHours {
            open_secs_utc: 48_600,
            close_secs_utc: 72_000,
            weekdays_mask: 0b0001_1111,
            force_closed: false,
        })
    }

    // 2026-12-14 00:00:00 UTC is a Monday
    const MONDAY: u64 = 1_797_206_400;

    #[test]
    fn weekdays() {
        assert_eq!(weekday(0), 3); // Thu 1970-01-01
        assert_eq!(weekday(MONDAY), 0);
        assert_eq!(weekday(MONDAY + 5 * SECS_PER_DAY), 5); // Saturday
    }

    #[test]
    fn nyse_window() {
        let h = nyse();
        assert!(!is_open(&h, MONDAY + 48_599)); // 13:29:59
        assert!(is_open(&h, MONDAY + 48_600)); // 13:30
        assert!(is_open(&h, MONDAY + 71_999)); // 19:59:59
        assert!(!is_open(&h, MONDAY + 72_000)); // 20:00
        assert!(!is_open(&h, MONDAY + 5 * SECS_PER_DAY + 50_000)); // Saturday
        assert!(is_open(&Hours::AlwaysOpen, MONDAY + 5 * SECS_PER_DAY));
    }

    #[test]
    fn force_closed_wins() {
        let Hours::Window(mut h) = nyse() else {
            unreachable!()
        };
        h.force_closed = true;
        assert!(!is_open(&Hours::Window(h), MONDAY + 50_000));
    }
}
