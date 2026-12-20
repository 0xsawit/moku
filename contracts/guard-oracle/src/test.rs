extern crate std;

use super::*;
use crate::feeds::{ProxyReadError, RedStonePriceData, Round};
use crate::types::{
    ChainlinkSource, PushSource, Quote, RedStoneSource, Sep40Source, SourceCfg, SourceStatus,
};
use soroban_sdk::{
    BytesN, Env, I256, String, U256, contract, contractimpl, symbol_short, testutils::Address as _,
    testutils::Ledger, vec,
};

#[contract]
pub struct MockSep40;

#[contractimpl]
impl MockSep40 {
    pub fn set(e: Env, price: i128, timestamp: u64) {
        e.storage()
            .instance()
            .set(&symbol_short!("p"), &PriceData { price, timestamp });
    }
    pub fn lastprice(e: Env, _asset: Asset) -> Option<PriceData> {
        e.storage().instance().get(&symbol_short!("p"))
    }
}

#[contract]
pub struct MockRedStone;

#[contractimpl]
impl MockRedStone {
    pub fn set(e: Env, price: u128, timestamp_ms: u64) {
        e.storage()
            .instance()
            .set(&symbol_short!("p"), &(price, timestamp_ms));
    }
    /// Traps when nothing was set, like a feed that does not exist.
    pub fn read_price_data_for_feed(e: Env, _feed_id: String) -> RedStonePriceData {
        let (price, ts): (u128, u64) = e.storage().instance().get(&symbol_short!("p")).unwrap();
        RedStonePriceData {
            package_timestamp: ts,
            price: U256::from_u128(&e, price),
            write_timestamp: ts,
        }
    }
}

#[contract]
pub struct MockChainlink;

#[contractimpl]
impl MockChainlink {
    pub fn set(e: Env, answer: i128, timestamp: u64) {
        e.storage()
            .instance()
            .set(&symbol_short!("p"), &(answer, timestamp));
    }
    pub fn latest_round(
        e: Env,
        _data_id: BytesN<32>,
        _decimals: u32,
    ) -> Result<Round, ProxyReadError> {
        let (answer, timestamp): (i128, u64) = e
            .storage()
            .instance()
            .get(&symbol_short!("p"))
            .ok_or(ProxyReadError::NoDataPresent)?;
        Ok(Round {
            answer: I256::from_i128(&e, answer),
            round_id: 1,
            timestamp,
        })
    }
}

/// Monday 2026-12-14 15:00 UTC: US market open.
const MON_OPEN: u64 = 1_797_206_400 + 54_000;
/// Saturday 2026-12-19 15:00 UTC: closed.
const SAT: u64 = MON_OPEN + 5 * 86_400;
const HOUR: u64 = 3_600;
/// 1.0 at 14 decimals.
const ONE: i128 = 100_000_000_000_000;

struct T<'a> {
    env: Env,
    oracle: GuardOracleClient<'a>,
    owner: Address,
    issuer: Address,
    pub_a: Address,
    pub_b: Address,
    reflector: MockSep40Client<'a>,
    redstone: MockRedStoneClient<'a>,
    chainlink: MockChainlinkClient<'a>,
    usdc: Asset,
    tbill: Asset,
}

fn nyse() -> MarketHours {
    MarketHours {
        open_secs_utc: 48_600,
        close_secs_utc: 72_000,
        weekdays_mask: 0b1_1111,
        force_closed: false,
    }
}

fn push(id: u32, publisher: &Address, is_nav: bool) -> SourceCfg {
    SourceCfg {
        id,
        kind: SourceKind::Push(PushSource {
            publisher: publisher.clone(),
            is_nav,
        }),
        max_age_secs: 26 * HOUR,
    }
}

fn setup<'a>() -> T<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = MON_OPEN);

    let owner = Address::generate(&env);
    let issuer = Address::generate(&env);
    let pub_a = Address::generate(&env);
    let pub_b = Address::generate(&env);
    let oracle = GuardOracleClient::new(&env, &env.register(GuardOracle, (&owner,)));
    let reflector = MockSep40Client::new(&env, &env.register(MockSep40, ()));
    let redstone = MockRedStoneClient::new(&env, &env.register(MockRedStone, ()));
    let chainlink = MockChainlinkClient::new(&env, &env.register(MockChainlink, ()));

    let usdc = Asset::Other(Symbol::new(&env, "USDC"));
    let tbill = Asset::Stellar(Address::generate(&env));

    let usdc_cfg = AssetCfg {
        sources: vec![
            &env,
            SourceCfg {
                id: 1,
                kind: SourceKind::Sep40(Sep40Source {
                    contract: reflector.address.clone(),
                    asset: usdc.clone(),
                    decimals: 14,
                }),
                max_age_secs: 15 * 60,
            },
            SourceCfg {
                id: 2,
                kind: SourceKind::RedStone(RedStoneSource {
                    adapter: redstone.address.clone(),
                    feed_id: String::from_str(&env, "USDC"),
                }),
                max_age_secs: 24 * HOUR,
            },
            SourceCfg {
                id: 3,
                kind: SourceKind::Chainlink(ChainlinkSource {
                    proxy: chainlink.address.clone(),
                    data_id: BytesN::from_array(&env, &[1; 32]),
                    decimals: 8,
                }),
                max_age_secs: 24 * HOUR,
            },
        ],
        quorum: 2,
        max_deviation_bps: 200,
        closed_haircut_bps: 0,
        hours: Hours::AlwaysOpen,
        quote: Quote::Usd,
    };
    oracle.set_asset(&usdc, &usdc_cfg, &owner);

    let tbill_cfg = AssetCfg {
        sources: vec![
            &env,
            push(1, &issuer, true),
            push(2, &pub_a, false),
            push(3, &pub_b, false),
        ],
        quorum: 2,
        max_deviation_bps: 200,
        closed_haircut_bps: 200,
        hours: Hours::Window(nyse()),
        quote: Quote::Asset(usdc.clone()),
    };
    oracle.set_asset(&tbill, &tbill_cfg, &issuer);

    T {
        env,
        oracle,
        owner,
        issuer,
        pub_a,
        pub_b,
        reflector,
        redstone,
        chainlink,
        usdc,
        tbill,
    }
}

/// USDC feeds: Reflector 14 dp, RedStone 8 dp + ms, Chainlink 8 dp.
fn set_usdc(t: &T, reflector: i128, redstone_8dp: u128, chainlink_8dp: i128) {
    let now = t.env.ledger().timestamp();
    t.reflector.set(&reflector, &(now - 60));
    t.redstone.set(&redstone_8dp, &((now - HOUR) * 1000));
    t.chainlink.set(&chainlink_8dp, &(now - 16 * HOUR));
}

fn publish_tbill(t: &T, nav: i128, a: i128, b: i128, ts: u64) {
    t.oracle.publish(&t.issuer, &t.tbill, &1, &nav, &ts);
    t.oracle.publish(&t.pub_a, &t.tbill, &2, &a, &ts);
    t.oracle.publish(&t.pub_b, &t.tbill, &3, &b, &ts);
}

fn status_of(d: &PriceDetail, id: u32) -> SourceStatus {
    d.readings.iter().find(|r| r.id == id).unwrap().status
}

#[test]
fn set_asset_rejects_bad_configs() {
    let t = setup();
    let mut cfg = t.oracle.asset_cfg(&t.tbill);
    let admin = t.issuer.clone();

    cfg.quorum = 4; // more than 3 sources
    assert_eq!(
        t.oracle.try_set_asset(&t.tbill, &cfg, &admin),
        Err(Ok(OracleError::InvalidConfig.into()))
    );

    let mut cfg = t.oracle.asset_cfg(&t.tbill);
    cfg.sources.set(1, push(1, &t.pub_a, false)); // duplicate id 1
    assert_eq!(
        t.oracle.try_set_asset(&t.tbill, &cfg, &admin),
        Err(Ok(OracleError::InvalidConfig.into()))
    );

    let mut cfg = t.oracle.asset_cfg(&t.tbill);
    cfg.sources.set(0, push(1, &t.issuer, false)); // trading hours but no NAV
    assert_eq!(
        t.oracle.try_set_asset(&t.tbill, &cfg, &admin),
        Err(Ok(OracleError::InvalidConfig.into()))
    );

    let mut cfg = t.oracle.asset_cfg(&t.tbill);
    cfg.closed_haircut_bps = 10_000; // 100% haircut would yield price 0
    assert_eq!(
        t.oracle.try_set_asset(&t.tbill, &cfg, &admin),
        Err(Ok(OracleError::InvalidConfig.into()))
    );

    let mut bad_hours = nyse();
    bad_hours.weekdays_mask = 0;
    assert_eq!(
        t.oracle.try_set_market_hours(&t.tbill, &bad_hours),
        Err(Ok(OracleError::InvalidConfig.into()))
    );

    let mut cfg = t.oracle.asset_cfg(&t.tbill);
    let mut src = cfg.sources.get_unchecked(0);
    src.max_age_secs = 0;
    cfg.sources.set(0, src);
    assert_eq!(
        t.oracle.try_set_asset(&t.tbill, &cfg, &admin),
        Err(Ok(OracleError::InvalidConfig.into()))
    );

    let mut usdc_cfg = t.oracle.asset_cfg(&t.usdc);
    let mut sep_src = usdc_cfg.sources.get_unchecked(0);
    sep_src.kind = SourceKind::Sep40(Sep40Source {
        contract: t.reflector.address.clone(),
        asset: t.usdc.clone(),
        decimals: 39,
    });
    usdc_cfg.sources.set(0, sep_src);
    assert_eq!(
        t.oracle.try_set_asset(&t.usdc, &usdc_cfg, &t.owner),
        Err(Ok(OracleError::InvalidConfig.into()))
    );

    assert_eq!(
        t.oracle.assets(),
        vec![&t.env, t.usdc.clone(), t.tbill.clone()]
    );
    assert_eq!(t.oracle.decimals(), 14);
    assert_eq!(t.oracle.base(), Asset::Other(Symbol::new(&t.env, "USD")));
}

#[test]
fn publish_checks_publisher_and_timestamps() {
    let t = setup();
    let now = t.env.ledger().timestamp();

    let res = t.oracle.try_publish(&t.pub_a, &t.tbill, &1, &ONE, &now); // NAV slot, wrong key
    assert_eq!(res, Err(Ok(OracleError::NotPublisher)));
    let res = t
        .oracle
        .try_publish(&t.issuer, &t.tbill, &1, &ONE, &(now + 1));
    assert_eq!(res, Err(Ok(OracleError::TimestampInFuture)));
    let res = t.oracle.try_publish(&t.issuer, &t.tbill, &1, &0, &now);
    assert_eq!(res, Err(Ok(OracleError::InvalidPrice)));
    let res = t.oracle.try_publish(&t.issuer, &t.usdc, &1, &ONE, &now); // Sep40 source
    assert_eq!(res, Err(Ok(OracleError::UnknownSource)));

    t.oracle.publish(&t.issuer, &t.tbill, &1, &ONE, &now);
    let res = t.oracle.try_publish(&t.issuer, &t.tbill, &1, &ONE, &now);
    assert_eq!(res, Err(Ok(OracleError::TimestampNotIncreasing)));
    assert_eq!(
        t.oracle.pushed_price(&t.tbill, &1),
        Some(PriceData {
            price: ONE,
            timestamp: now
        })
    );
}

#[test]
fn issuer_can_rotate_its_nav_key() {
    let t = setup();
    let new_key = Address::generate(&t.env);
    t.oracle.set_publisher(&t.tbill, &1, &new_key);
    assert_eq!(t.env.auths()[0].0, t.issuer);
    let now = t.env.ledger().timestamp();
    assert_eq!(
        t.oracle.try_publish(&t.issuer, &t.tbill, &1, &ONE, &now),
        Err(Ok(OracleError::NotPublisher))
    );
    t.oracle.publish(&new_key, &t.tbill, &1, &ONE, &now);
}

#[test]
fn only_the_owner_rotates_an_independent_publisher() {
    let t = setup();
    let new_key = Address::generate(&t.env);
    t.oracle.set_publisher(&t.tbill, &2, &new_key);
    assert_eq!(t.env.auths()[0].0, t.owner);
    let now = t.env.ledger().timestamp();
    assert_eq!(
        t.oracle.try_publish(&t.pub_a, &t.tbill, &2, &ONE, &now),
        Err(Ok(OracleError::NotPublisher))
    );
    t.oracle.publish(&new_key, &t.tbill, &2, &ONE, &now);
}

#[test]
fn usdc_median_of_three_feeds() {
    let t = setup();
    // 0.9999, 0.9998, 1.0001
    set_usdc(&t, 99_990_000_000_000, 99_980_000, 100_010_000);
    let p = t.oracle.safe_price(&t.usdc);
    assert_eq!(p.price, 99_990_000_000_000);
    assert_eq!(p.timestamp, MON_OPEN - 16 * HOUR); // oldest reading used

    let d = t.oracle.price_detail(&t.usdc);
    assert_eq!(d.used, 3);
    assert_eq!(d.error, 0);
}

#[test]
fn deviant_feed_is_dropped() {
    let t = setup();
    // Chainlink says 0.95: 5% off, dropped; median of the other two
    set_usdc(&t, 100_000_000_000_000, 100_020_000, 95_000_000);
    let p = t.oracle.safe_price(&t.usdc);
    assert_eq!(p.price, 100_010_000_000_000);

    let d = t.oracle.price_detail(&t.usdc);
    assert_eq!(status_of(&d, 3), SourceStatus::Deviant);
    assert_eq!(d.used, 2);
}

#[test]
fn absurd_push_price_is_dropped_not_fatal() {
    let t = setup();
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    publish_tbill(&t, ONE, i128::MAX / 2, ONE, MON_OPEN - HOUR);
    assert_eq!(t.oracle.safe_price(&t.tbill).price, ONE);
    assert_eq!(
        status_of(&t.oracle.price_detail(&t.tbill), 2),
        SourceStatus::Deviant
    );
}

#[test]
fn stale_feed_is_dropped_but_quorum_holds() {
    let t = setup();
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    t.reflector.set(&ONE, &(MON_OPEN - 16 * 60)); // 16 min > 15 min limit
    assert_eq!(t.oracle.safe_price(&t.usdc).price, ONE);
    assert_eq!(
        status_of(&t.oracle.price_detail(&t.usdc), 1),
        SourceStatus::Stale
    );
}

#[test]
fn quorum_not_met_refuses_price() {
    let t = setup();
    t.reflector.set(&ONE, &(MON_OPEN - 60));
    // RedStone never set (call traps), Chainlink has no data
    assert_eq!(
        t.oracle.try_safe_price(&t.usdc),
        Err(Ok(OracleError::QuorumNotMet))
    );
    assert_eq!(t.oracle.lastprice(&t.usdc), None);

    let d = t.oracle.price_detail(&t.usdc);
    assert_eq!(d.price, 0);
    assert_eq!(d.error, OracleError::QuorumNotMet as u32);
    assert_eq!(status_of(&d, 1), SourceStatus::Used);
    assert_eq!(status_of(&d, 2), SourceStatus::Failed);
    assert_eq!(status_of(&d, 3), SourceStatus::Missing);
}

#[test]
fn tbill_open_market_priced_in_usdc() {
    let t = setup();
    set_usdc(&t, 99_990_000_000_000, 99_990_000, 99_990_000); // USDC = 0.9999
    publish_tbill(
        &t,
        101 * ONE / 100,
        101 * ONE / 100,
        1_011 * ONE / 1_000,
        MON_OPEN - HOUR,
    );

    // median 1.01 USD / 0.9999 USD per USDC = 1.010101... USDC
    let p = t.oracle.safe_price(&t.tbill);
    assert_eq!(p.price, 101_010_101_010_101);
    assert!(t.oracle.is_market_open(&t.tbill));
}

#[test]
fn tbill_needs_two_fresh_publishers_while_open() {
    let t = setup();
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    t.oracle
        .publish(&t.issuer, &t.tbill, &1, &ONE, &(MON_OPEN - HOUR));
    assert_eq!(
        t.oracle.try_safe_price(&t.tbill),
        Err(Ok(OracleError::QuorumNotMet))
    );

    // a mock publisher 27 h old is stale (26 h limit)
    t.oracle
        .publish(&t.pub_a, &t.tbill, &2, &ONE, &(MON_OPEN - 27 * HOUR));
    assert_eq!(
        t.oracle.try_safe_price(&t.tbill),
        Err(Ok(OracleError::QuorumNotMet))
    );

    t.oracle
        .publish(&t.pub_b, &t.tbill, &3, &ONE, &(MON_OPEN - HOUR));
    assert_eq!(t.oracle.safe_price(&t.tbill).price, ONE);
}

#[test]
fn tbill_fails_when_usdc_fails() {
    let t = setup();
    publish_tbill(&t, ONE, ONE, ONE, MON_OPEN - HOUR);
    assert_eq!(
        t.oracle.try_safe_price(&t.tbill),
        Err(Ok(OracleError::QuorumNotMet))
    );
}

#[test]
fn closed_market_uses_nav_with_haircut() {
    let t = setup();
    // Friday 19:00 UTC NAV, read on Saturday (44 h later: > 26 h, < 96 h)
    let friday = SAT - 20 * HOUR;
    t.env.ledger().with_mut(|l| l.timestamp = friday);
    // mocks are ignored while closed, as long as the NAV stays within 2% of them
    publish_tbill(&t, ONE, 101 * ONE / 100, 101 * ONE / 100, friday);
    t.env.ledger().with_mut(|l| l.timestamp = SAT);
    set_usdc(&t, ONE, 100_000_000, 100_000_000);

    assert!(!t.oracle.is_market_open(&t.tbill));
    let p = t.oracle.safe_price(&t.tbill);
    assert_eq!(p.price, 98 * ONE / 100); // NAV 1.00 - 2% haircut
    let lp = t.oracle.liquidation_price(&t.tbill);
    assert_eq!((lp.safe, lp.fair), (98 * ONE / 100, ONE));
    let d = t.oracle.price_detail(&t.tbill);
    assert_eq!(d.used, 1);
    assert!(!d.market_open);
    assert_eq!(status_of(&d, 1), SourceStatus::Used);
    assert_eq!(status_of(&d, 2), SourceStatus::Ignored);
}

#[test]
fn nav_alone_must_stay_near_the_other_publishers() {
    let t = setup();
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    publish_tbill(&t, ONE, ONE, ONE, MON_OPEN - HOUR);
    t.oracle.set_force_closed(&t.tbill, &true);
    // the issuer pushes a NAV 10x higher; the publishers' last prices say 1.00
    t.oracle
        .publish(&t.issuer, &t.tbill, &1, &(10 * ONE), &MON_OPEN);
    assert_eq!(
        t.oracle.try_safe_price(&t.tbill),
        Err(Ok(OracleError::NavDeviant))
    );
    assert_eq!(t.oracle.try_nav(&t.tbill), Err(Ok(OracleError::NavDeviant)));
    let d = t.oracle.price_detail(&t.tbill);
    assert_eq!(d.error, OracleError::NavDeviant as u32);
    assert_eq!(status_of(&d, 1), SourceStatus::Deviant);
}

#[test]
fn closed_nav_survives_one_absurd_or_ancient_peer() {
    let t = setup();
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    // One non-NAV peer pushes an absurd price while the other agrees with NAV
    publish_tbill(&t, ONE, i128::MAX / 2, ONE, MON_OPEN - HOUR);
    t.oracle.set_force_closed(&t.tbill, &true);
    assert_eq!(t.oracle.safe_price(&t.tbill).price, 98 * ONE / 100);
    assert_eq!(t.oracle.nav(&t.tbill).price, ONE);

    // Ancient (> 96h) stale peer readings must not poison NAV after yield accrual
    t.env
        .ledger()
        .with_mut(|l| l.timestamp = MON_OPEN + 200 * HOUR);
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    let now = t.env.ledger().timestamp();
    // Both old peers are now > 96h old; NAV accrued 5% to 1.05 alongside one live peer
    let accrued = 105 * ONE / 100;
    t.oracle.publish(&t.issuer, &t.tbill, &1, &accrued, &now);
    t.oracle.publish(&t.pub_b, &t.tbill, &3, &accrued, &now);
    assert_eq!(t.oracle.nav(&t.tbill).price, accrued);
    assert_eq!(t.oracle.safe_price(&t.tbill).price, accrued * 98 / 100);
}

#[test]
fn nav_is_refused_when_every_publisher_is_silent() {
    let t = setup();
    publish_tbill(&t, ONE, ONE, ONE, MON_OPEN - HOUR);
    t.env
        .ledger()
        .with_mut(|l| l.timestamp = MON_OPEN + 5 * 24 * HOUR);
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    let now = t.env.ledger().timestamp();
    t.oracle.publish(&t.issuer, &t.tbill, &1, &(ONE / 2), &now);

    assert_eq!(
        t.oracle.try_safe_price(&t.tbill),
        Err(Ok(OracleError::QuorumNotMet))
    );
    assert_eq!(
        t.oracle.try_nav(&t.tbill),
        Err(Ok(OracleError::QuorumNotMet))
    );
    let d = t.oracle.price_detail(&t.tbill);
    assert_eq!(status_of(&d, 1), SourceStatus::Ignored);

    t.oracle.publish(&t.pub_a, &t.tbill, &2, &(ONE / 2), &now);
    assert_eq!(t.oracle.nav(&t.tbill).price, ONE / 2);
}

#[test]
fn closed_market_nav_older_than_96h_is_refused() {
    let t = setup();
    t.env.ledger().with_mut(|l| l.timestamp = SAT - 97 * HOUR);
    publish_tbill(&t, ONE, ONE, ONE, SAT - 97 * HOUR);
    t.env.ledger().with_mut(|l| l.timestamp = SAT);
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    assert_eq!(
        t.oracle.try_safe_price(&t.tbill),
        Err(Ok(OracleError::NavStale))
    );
    assert_eq!(t.oracle.try_nav(&t.tbill), Err(Ok(OracleError::NavStale)));
}

#[test]
fn issuer_force_closes_market() {
    let t = setup();
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    publish_tbill(&t, ONE, ONE, ONE, MON_OPEN - HOUR);
    assert_eq!(t.oracle.safe_price(&t.tbill).price, ONE);

    t.oracle.set_force_closed(&t.tbill, &true);
    assert!(!t.oracle.is_market_open(&t.tbill));
    assert_eq!(t.oracle.safe_price(&t.tbill).price, 98 * ONE / 100);

    t.oracle.set_force_closed(&t.tbill, &false);
    assert_eq!(t.oracle.safe_price(&t.tbill).price, ONE);
}

#[test]
fn nav_is_raw_usd() {
    let t = setup();
    publish_tbill(
        &t,
        1_041 * ONE / 1_000,
        1_040 * ONE / 1_000,
        1_040 * ONE / 1_000,
        MON_OPEN - HOUR,
    );
    assert_eq!(t.oracle.nav(&t.tbill).price, 104_100_000_000_000);
}

#[test]
fn unknown_asset() {
    let t = setup();
    let other = Asset::Other(Symbol::new(&t.env, "XLM"));
    assert_eq!(
        t.oracle.try_safe_price(&other),
        Err(Ok(OracleError::AssetNotSupported))
    );
    assert_eq!(t.oracle.lastprice(&other), None);
    assert!(t.oracle.try_price_detail(&other).is_err());
}

#[test]
fn missing_quote_asset_shows_as_an_error() {
    let t = setup();
    publish_tbill(&t, ONE, ONE, ONE, MON_OPEN - HOUR);
    t.oracle.remove_asset(&t.usdc);
    let d = t.oracle.price_detail(&t.tbill);
    assert_eq!(d.price, 0);
    assert_eq!(d.error, OracleError::AssetNotSupported as u32);
    assert_eq!(d.used, 3);
}

#[test]
#[should_panic]
fn set_asset_needs_owner() {
    let t = setup();
    let cfg = t.oracle.asset_cfg(&t.usdc);
    t.env.set_auths(&[]);
    t.oracle.set_asset(&t.usdc, &cfg, &t.issuer);
}

#[test]
fn far_future_external_timestamp_is_rejected_as_failed() {
    let t = setup();
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    // Reflector returns a far-future timestamp (> 300s drift): must fail, not stay fresh forever
    t.reflector.set(&ONE, &(MON_OPEN + 600));
    assert_eq!(t.oracle.safe_price(&t.usdc).price, ONE);
    let d = t.oracle.price_detail(&t.usdc);
    assert_eq!(status_of(&d, 1), SourceStatus::Failed);
    assert_eq!(d.used, 2);
}

#[test]
fn quote_conversion_overflow_returns_invalid_price_without_panicking() {
    let t = setup();
    set_usdc(&t, ONE, 100_000_000, 100_000_000);
    let huge = i128::MAX / 2;
    publish_tbill(&t, huge, huge, huge, MON_OPEN - HOUR);
    assert_eq!(
        t.oracle.try_safe_price(&t.tbill),
        Err(Ok(OracleError::InvalidPrice))
    );
    let d = t.oracle.price_detail(&t.tbill);
    assert_eq!(d.price, 0);
    assert_eq!(d.error, OracleError::InvalidPrice as u32);

    // Closed-market haircut also never panics on huge NAV values
    t.oracle.set_force_closed(&t.tbill, &true);
    assert_eq!(
        t.oracle.try_safe_price(&t.tbill),
        Err(Ok(OracleError::InvalidPrice))
    );
    let d_closed = t.oracle.price_detail(&t.tbill);
    assert_eq!(d_closed.price, 0);
    assert_eq!(d_closed.error, OracleError::InvalidPrice as u32);
}

#[test]
fn rotating_publisher_and_removing_asset_clear_pushed_prices() {
    let t = setup();
    publish_tbill(&t, ONE, ONE, ONE, MON_OPEN);
    assert!(t.oracle.pushed_price(&t.tbill, &1).is_some());

    // Rotating NAV key clears the old pushed value and lets the new key publish at the same ts
    let new_key = Address::generate(&t.env);
    t.oracle.set_publisher(&t.tbill, &1, &new_key);
    assert_eq!(t.oracle.pushed_price(&t.tbill, &1), None);
    t.oracle.publish(&new_key, &t.tbill, &1, &ONE, &MON_OPEN);

    // Removing an asset clears every Push source's stored price
    let cfg = t.oracle.asset_cfg(&t.tbill);
    t.oracle.remove_asset(&t.tbill);
    assert_eq!(t.oracle.pushed_price(&t.tbill, &1), None);
    assert_eq!(t.oracle.pushed_price(&t.tbill, &2), None);
    assert_eq!(t.oracle.pushed_price(&t.tbill, &3), None);

    // Re-adding the asset starts clean (no lingering stale readings)
    t.oracle.set_asset(&t.tbill, &cfg, &t.issuer);
    assert_eq!(t.oracle.pushed_price(&t.tbill, &1), None);
}
