//! Integration tests: the real guard-oracle and issuer-registry contracts,
//! a tTBILL SAC with AUTH_REQUIRED | AUTH_REVOCABLE | CLAWBACK flags and a
//! mock tUSDC SAC.

extern crate std;

use super::*;
use guard_oracle::{
    GuardOracle, GuardOracleClient,
    types::{AssetCfg, Hours, PushSource, Quote, SourceCfg, SourceKind},
};
use issuer_registry::{IssuerRegistry, IssuerRegistryClient};
use moku_types::{Asset, RiskParams};
use soroban_sdk::{
    Env, IntoVal, Symbol,
    testutils::{Address as _, AuthorizedFunction, IssuerFlags, Ledger},
    token::{StellarAssetClient, TokenClient},
    vec,
};

const UNIT: i128 = 10_000_000; // 1 token, 7 dp
const ONE: i128 = 100_000_000_000_000; // 1.0 at 14 dp
const START: u64 = 1_797_206_400; // 2026-12-14
const YEAR: u64 = 31_536_000;

fn rate() -> RateModel {
    RateModel {
        base_bps: 100,
        slope1_bps: 600,
        kink_bps: 8_000,
        slope2_bps: 5_300,
        reserve_factor_bps: 1_000,
    }
}

fn params() -> RiskParams {
    RiskParams {
        max_ltv_bps: 7_000,
        liq_threshold_bps: 8_000,
        close_factor_bps: 5_000,
        max_bonus_bps: 500,
        auction_window_secs: 120,
        redemption_fee_bps: 50,
        settle_deadline_secs: 300,
        borrow_cap: 10_000 * UNIT,
        min_bond: 5_000 * UNIT,
    }
}

struct T<'a> {
    env: Env,
    owner: Address,
    issuer: Address,
    pub_a: Address,
    pub_b: Address,
    borrower: Address,
    supplier: Address,
    tbill: StellarAssetClient<'a>,
    usdc: StellarAssetClient<'a>,
    usdc_token: TokenClient<'a>,
    oracle: GuardOracleClient<'a>,
    registry: IssuerRegistryClient<'a>,
    market: CreditMarketClient<'a>,
}

fn push(id: u32, publisher: &Address, is_nav: bool) -> SourceCfg {
    SourceCfg {
        id,
        kind: SourceKind::Push(PushSource {
            publisher: publisher.clone(),
            is_nav,
        }),
        max_age_secs: 26 * 3_600,
    }
}

/// Mirrors the testnet setup order in docs/testnet-setup.md:
/// flags, SACs, Moku contracts, set_authorized, register, supply, prices.
fn setup<'a>() -> T<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = START);

    let owner = Address::generate(&env);
    let issuer = Address::generate(&env);
    let pub_a = Address::generate(&env);
    let pub_b = Address::generate(&env);
    let borrower = Address::generate(&env);
    let supplier = Address::generate(&env);

    // tTBILL with real issuer controls; tUSDC is a plain mock
    let tbill_sac = env.register_stellar_asset_contract_v2(issuer.clone());
    tbill_sac.issuer().set_flag(IssuerFlags::RequiredFlag);
    tbill_sac.issuer().set_flag(IssuerFlags::RevocableFlag);
    tbill_sac
        .issuer()
        .set_flag(IssuerFlags::ClawbackEnabledFlag);
    let tbill = StellarAssetClient::new(&env, &tbill_sac.address());
    let usdc_addr = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let usdc = StellarAssetClient::new(&env, &usdc_addr);

    let oracle = GuardOracleClient::new(&env, &env.register(GuardOracle, (&owner,)));
    let registry =
        IssuerRegistryClient::new(&env, &env.register(IssuerRegistry, (&owner, &usdc_addr)));
    let market = CreditMarketClient::new(
        &env,
        &env.register(
            CreditMarket,
            (
                &owner,
                &tbill.address,
                &usdc_addr,
                &oracle.address,
                &registry.address,
                rate(),
            ),
        ),
    );

    // oracle: USDC from two push publishers, tTBILL = NAV + 2 publishers in USDC
    let usdc_asset = Asset::Other(Symbol::new(&env, "USDC"));
    oracle.set_asset(
        &usdc_asset,
        &AssetCfg {
            sources: vec![&env, push(1, &pub_a, false), push(2, &pub_b, false)],
            quorum: 2,
            max_deviation_bps: 200,
            closed_haircut_bps: 0,
            hours: Hours::AlwaysOpen,
            quote: Quote::Usd,
        },
        &owner,
    );
    oracle.set_asset(
        &Asset::Stellar(tbill.address.clone()),
        &AssetCfg {
            sources: vec![
                &env,
                push(1, &issuer, true),
                push(2, &pub_a, false),
                push(3, &pub_b, false),
            ],
            quorum: 2,
            max_deviation_bps: 200,
            closed_haircut_bps: 200,
            hours: Hours::AlwaysOpen,
            quote: Quote::Asset(usdc_asset),
        },
        &issuer,
    );

    // registry: market wiring, issuer registers with a 5_000 tUSDC bond
    registry.set_market(&tbill.address, &market.address);
    usdc.mint(&issuer, &(10_000 * UNIT));
    registry.register_issuer(
        &issuer,
        &tbill.address,
        &soroban_sdk::String::from_str(&env, "Test T-Bill Fund"),
        &Address::generate(&env),
        &params(),
        &(5_000 * UNIT),
    );

    // issuer authorizes the market and the borrower, then issues tTBILL
    tbill.set_authorized(&market.address, &true);
    tbill.set_authorized(&borrower, &true);
    tbill.mint(&borrower, &(1_000 * UNIT));

    usdc.mint(&supplier, &(10_000 * UNIT));
    market.supply(&supplier, &(10_000 * UNIT));

    let t = T {
        usdc_token: TokenClient::new(&env, &usdc_addr),
        env,
        owner,
        issuer,
        pub_a,
        pub_b,
        borrower,
        supplier,
        tbill,
        usdc,
        oracle,
        registry,
        market,
    };
    set_prices(&t, ONE, ONE);
    t
}

/// USDC/USD and tTBILL NAV (USD), all publishers agree.
fn set_prices(t: &T, usdc: i128, nav: i128) {
    let now = t.env.ledger().timestamp();
    let usdc_asset = Asset::Other(Symbol::new(&t.env, "USDC"));
    let tbill_asset = Asset::Stellar(t.tbill.address.clone());
    t.oracle.publish(&t.pub_a, &usdc_asset, &1, &usdc, &now);
    t.oracle.publish(&t.pub_b, &usdc_asset, &2, &usdc, &now);
    t.oracle.publish(&t.issuer, &tbill_asset, &1, &nav, &now);
    t.oracle.publish(&t.pub_a, &tbill_asset, &2, &nav, &now);
    t.oracle.publish(&t.pub_b, &tbill_asset, &3, &nav, &now);
}

fn advance(t: &T, secs: u64) {
    t.env.ledger().with_mut(|l| l.timestamp += secs);
}

fn err<T>(e: MarketError) -> Result<T, Result<MarketError, soroban_sdk::InvokeError>> {
    Err(Ok(e))
}

// ---------------------------------------------------------------- supply

#[test]
fn first_supply_mints_shares_minus_dead_shares() {
    let t = setup();
    assert_eq!(t.market.balance(&t.supplier), 10_000 * UNIT - 1_000);
    assert_eq!(t.market.balance(&t.market.address), 1_000);
    assert_eq!(t.market.total_supply(), 10_000 * UNIT);
    assert_eq!(t.market.share_price(), INDEX_SCALE);
    assert_eq!(
        t.market.symbol(),
        soroban_sdk::String::from_str(&t.env, "mkUSDC")
    );
    assert_eq!(t.market.decimals(), 7);
}

// ---------------------------------------------------------------- the milestone

#[test]
fn deposit_and_borrow_700_gives_hf_1_14() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(700 * UNIT));

    // the borrower signed the borrow
    let (who, invocation) = t.env.auths().last().unwrap().clone();
    assert_eq!(who, t.borrower);
    assert_eq!(
        invocation.function,
        AuthorizedFunction::Contract((
            t.market.address.clone(),
            Symbol::new(&t.env, "borrow"),
            (&t.borrower, 700 * UNIT).into_val(&t.env),
        ))
    );

    let acc = t.market.account(&t.borrower);
    assert_eq!(acc.collateral, 1_000 * UNIT);
    assert_eq!(acc.debt, 700 * UNIT);
    assert_eq!(acc.collateral_value, 1_000 * UNIT);
    assert_eq!(acc.borrow_limit, 700 * UNIT);
    assert_eq!(acc.health_factor, 11_428_571); // 1.14
    assert_eq!(acc.liquidation_price, 87_500_000_000_000); // 0.875 USDC

    assert_eq!(t.usdc_token.balance(&t.borrower), 700 * UNIT);
    assert_eq!(
        TokenClient::new(&t.env, &t.tbill.address).balance(&t.market.address),
        1_000 * UNIT
    );
    assert_eq!(t.market.state().cash, 9_300 * UNIT);
    assert_eq!(t.market.utilization_bps(), 700);
}

#[test]
fn borrow_respects_ltv_cap_and_liquidity() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    assert_eq!(
        t.market.try_borrow(&t.borrower, &(700 * UNIT + 1)),
        err(MarketError::ExceedsBorrowLimit)
    );

    // a higher NAV raises the limit; the borrow cap (10_000) still applies
    let rich = Address::generate(&t.env);
    t.tbill.set_authorized(&rich, &true);
    t.tbill.mint(&rich, &(100_000 * UNIT));
    t.market.deposit_collateral(&rich, &(100_000 * UNIT));
    assert_eq!(
        t.market.try_borrow(&rich, &(10_001 * UNIT)),
        err(MarketError::BorrowCapReached)
    );

    // all idle cash is 10_000; a cap of 20_000 leaves liquidity as the limit
    let mut p = params();
    p.borrow_cap = 20_000 * UNIT;
    t.registry.admin_set_risk_params(&t.tbill.address, &p);
    assert_eq!(
        t.market.try_borrow(&rich, &(10_001 * UNIT)),
        err(MarketError::InsufficientLiquidity)
    );
}

#[test]
fn collateral_is_valued_in_usdc() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    // NAV 1.00 USD and USDC 0.98 USD: tTBILL = 1.0204 USDC, so 714 fits
    advance(&t, 1);
    set_prices(&t, 98 * ONE / 100, ONE);
    t.market.borrow(&t.borrower, &(714 * UNIT));
    assert_eq!(t.market.account(&t.borrower).debt, 714 * UNIT);
}

// ---------------------------------------------------------------- interest

#[test]
fn interest_accrues_to_suppliers_and_reserves() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(700 * UNIT));
    assert_eq!(t.market.rates(), (152, 9)); // 7% util: 1.52% borrow, 0.09% supply

    advance(&t, YEAR);
    let debt = t.market.debt_of(&t.borrower);
    assert_eq!(debt, 7_106_400_000); // 700 * 1.0152
    let s = t.market.state();
    assert_eq!(s.reserves, 10_640_000); // 10% of 10.64 interest
    assert!(t.market.share_price() > INDEX_SCALE);

    // repay everything (borrower needs the interest on top), then withdraw
    t.usdc.mint(&t.borrower, &(20 * UNIT));
    let repaid = t.market.repay(&t.borrower, &t.borrower, &(1_000 * UNIT));
    assert_eq!(repaid, debt);
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    t.market.withdraw_collateral(&t.borrower, &(1_000 * UNIT));

    let shares = t.market.balance(&t.supplier);
    let out = t.market.withdraw_supply(&t.supplier, &shares);
    assert!(out > 10_000 * UNIT, "supplier earned interest: {out}");
    assert_eq!(t.market.balance(&t.supplier), 0);
}

#[test]
fn partial_repay_by_third_party() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(700 * UNIT));
    let friend = Address::generate(&t.env);
    t.usdc.mint(&friend, &(300 * UNIT));
    assert_eq!(
        t.market.repay(&friend, &t.borrower, &(300 * UNIT)),
        300 * UNIT
    );
    assert_eq!(t.market.debt_of(&t.borrower), 400 * UNIT);
    assert_eq!(
        t.market.try_repay(&friend, &friend, &UNIT),
        err(MarketError::NoDebt)
    );
}

// ---------------------------------------------------------------- collateral

#[test]
fn withdraw_collateral_keeps_hf_above_one() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(700 * UNIT));
    // HF = 1 at 875 collateral; 125 out is fine, 126 is not
    assert_eq!(
        t.market.try_withdraw_collateral(&t.borrower, &(126 * UNIT)),
        err(MarketError::HealthFactorTooLow)
    );
    t.market.withdraw_collateral(&t.borrower, &(125 * UNIT));
    assert_eq!(t.market.account(&t.borrower).health_factor, 10_000_000);
}

// ---------------------------------------------------------------- circuit breaker

#[test]
fn issuer_freezes_position_but_repay_still_works() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(300 * UNIT));

    t.market.set_position_frozen(&t.borrower, &true);
    let (who, _) = t.env.auths().last().unwrap().clone();
    assert_eq!(who, t.issuer); // only the issuer can freeze
    assert!(t.market.account(&t.borrower).frozen);

    assert_eq!(
        t.market.try_borrow(&t.borrower, &UNIT),
        err(MarketError::AccountFrozen)
    );
    assert_eq!(
        t.market.try_withdraw_collateral(&t.borrower, &UNIT),
        err(MarketError::AccountFrozen)
    );
    assert_eq!(
        t.market.repay(&t.borrower, &t.borrower, &(100 * UNIT)),
        100 * UNIT
    );

    t.market.set_position_frozen(&t.borrower, &false);
    t.market.borrow(&t.borrower, &UNIT);
}

#[test]
fn sac_deauthorization_gives_clear_errors() {
    let t = setup();
    // borrower's own account frozen on the SAC
    t.tbill.set_authorized(&t.borrower, &false);
    assert_eq!(
        t.market.try_deposit_collateral(&t.borrower, &UNIT),
        err(MarketError::AccountFrozen)
    );
    t.tbill.set_authorized(&t.borrower, &true);

    // the market itself frozen on the SAC: collateral is stuck
    t.market.deposit_collateral(&t.borrower, &(10 * UNIT));
    t.tbill.set_authorized(&t.market.address, &false);
    assert_eq!(
        t.market.try_deposit_collateral(&t.borrower, &UNIT),
        err(MarketError::MarketFrozen)
    );
    assert_eq!(
        t.market.try_withdraw_collateral(&t.borrower, &UNIT),
        err(MarketError::MarketFrozen)
    );
}

#[test]
fn stale_oracle_blocks_borrow_not_repay() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(100 * UNIT));
    advance(&t, 27 * 3_600); // all pushes older than 26 h

    assert_eq!(
        t.market.try_borrow(&t.borrower, &UNIT),
        err(MarketError::OracleUnavailable)
    );
    assert_eq!(
        t.market.try_withdraw_collateral(&t.borrower, &UNIT),
        err(MarketError::OracleUnavailable)
    );
    t.usdc.mint(&t.borrower, &UNIT);
    t.market.repay(&t.borrower, &t.borrower, &(1_000 * UNIT));
    // no debt left: collateral can leave without a price
    t.market.withdraw_collateral(&t.borrower, &(1_000 * UNIT));
}

#[test]
fn bond_below_minimum_blocks_new_risk() {
    let t = setup();
    t.registry.set_active(&t.tbill.address, &false); // admin kill switch
    assert_eq!(
        t.market.try_deposit_collateral(&t.borrower, &UNIT),
        err(MarketError::BondInsufficient)
    );
    t.registry.set_active(&t.tbill.address, &true);
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
}

#[test]
fn pause_blocks_supply_and_borrow_only() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(100 * UNIT));
    t.market.set_paused(&true);
    assert_eq!(
        t.market.try_borrow(&t.borrower, &UNIT),
        err(MarketError::Paused)
    );
    assert_eq!(
        t.market.try_supply(&t.supplier, &UNIT),
        err(MarketError::Paused)
    );
    t.market.repay(&t.borrower, &t.borrower, &(50 * UNIT));
    t.market.withdraw_supply(&t.supplier, &UNIT);
}

#[test]
fn supplier_cannot_withdraw_lent_out_cash() {
    let t = setup();
    let rich = Address::generate(&t.env);
    t.tbill.set_authorized(&rich, &true);
    t.tbill.mint(&rich, &(20_000 * UNIT));
    t.market.deposit_collateral(&rich, &(20_000 * UNIT));
    t.market.borrow(&rich, &(9_000 * UNIT));
    let shares = t.market.balance(&t.supplier);
    assert_eq!(
        t.market.try_withdraw_supply(&t.supplier, &shares),
        err(MarketError::InsufficientLiquidity)
    );
}

#[test]
#[should_panic]
fn admin_functions_need_owner() {
    let t = setup();
    let _ = &t.owner;
    t.env.set_auths(&[]);
    t.market.set_paused(&true);
}
