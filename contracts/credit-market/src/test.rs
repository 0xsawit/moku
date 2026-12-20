//! Integration tests: the real guard-oracle, issuer-registry and
//! redemption-queue contracts, a tTBILL SAC with AUTH_REQUIRED |
//! AUTH_REVOCABLE | CLAWBACK flags and a mock tUSDC SAC.

extern crate std;

use super::*;
use guard_oracle::{
    GuardOracle, GuardOracleClient,
    types::{AssetCfg, Hours, MarketHours, PushSource, Quote, SourceCfg, SourceKind},
};
use issuer_registry::{IssuerRegistry, IssuerRegistryClient};
use moku_types::{Asset, RiskParams};
use redemption_queue::{RedemptionQueue, RedemptionQueueClient};
use soroban_sdk::{
    Env, IntoVal, Symbol, contract, contractimpl,
    testutils::{
        Address as _, AuthorizedFunction, IssuerFlags, Ledger, MockAuth, MockAuthInvoke,
        StellarAssetContract,
    },
    token::{StellarAssetClient, TokenClient},
    vec,
};

const UNIT: i128 = 10_000_000; // 1 token, 7 dp

/// A queue that numbers every claim 1, as a freshly deployed queue would
/// right after the old one handed out claim 1.
#[contract]
pub struct FixedIdQueue;

#[contractimpl]
impl FixedIdQueue {
    pub fn enqueue(
        _e: Env,
        _market: Address,
        _borrower: Address,
        _asset: Address,
        _a: i128,
        _debt: i128,
    ) -> u64 {
        1
    }
    pub fn pending(e: Env, _asset: Address) -> soroban_sdk::Vec<u64> {
        soroban_sdk::Vec::new(&e)
    }
}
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
    /// issuer-approved liquidator, authorized on tTBILL, holds 10_000 tUSDC
    liq: Address,
    tbill: StellarAssetClient<'a>,
    tbill_token: TokenClient<'a>,
    usdc: StellarAssetClient<'a>,
    usdc_sac: StellarAssetContract,
    usdc_token: TokenClient<'a>,
    oracle: GuardOracleClient<'a>,
    registry: IssuerRegistryClient<'a>,
    queue: RedemptionQueueClient<'a>,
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
/// flags, SACs, Moku contracts, set_authorized, register, liquidator,
/// supply, prices.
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
    let liq = Address::generate(&env);

    // tTBILL with real issuer controls; tUSDC is a plain mock
    let tbill_sac = env.register_stellar_asset_contract_v2(issuer.clone());
    tbill_sac.issuer().set_flag(IssuerFlags::RequiredFlag);
    tbill_sac.issuer().set_flag(IssuerFlags::RevocableFlag);
    tbill_sac
        .issuer()
        .set_flag(IssuerFlags::ClawbackEnabledFlag);
    let tbill = StellarAssetClient::new(&env, &tbill_sac.address());
    let usdc_sac = env.register_stellar_asset_contract_v2(Address::generate(&env));
    let usdc_addr = usdc_sac.address();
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
    let queue = RedemptionQueueClient::new(
        &env,
        &env.register(
            RedemptionQueue,
            (&owner, &registry.address, &oracle.address, &usdc_addr),
        ),
    );
    queue.set_market(&market.address, &true);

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
    registry.set_redemption_queue(&tbill.address, &queue.address);
    usdc.mint(&issuer, &(10_000 * UNIT));
    registry.register_issuer(
        &issuer,
        &tbill.address,
        &soroban_sdk::String::from_str(&env, "Test T-Bill Fund"),
        &queue.address,
        &params(),
        &(5_000 * UNIT),
    );

    // issuer authorizes the market, queue, liquidator and borrower,
    // allowlists the liquidator, then issues tTBILL
    tbill.set_authorized(&market.address, &true);
    tbill.set_authorized(&queue.address, &true);
    tbill.set_authorized(&liq, &true);
    tbill.set_authorized(&borrower, &true);
    registry.set_liquidator(&tbill.address, &liq, &true);
    tbill.mint(&borrower, &(1_000 * UNIT));
    usdc.mint(&liq, &(10_000 * UNIT));

    usdc.mint(&supplier, &(10_000 * UNIT));
    market.supply(&supplier, &(10_000 * UNIT));

    let t = T {
        usdc_token: TokenClient::new(&env, &usdc_addr),
        tbill_token: TokenClient::new(&env, &tbill.address),
        env,
        owner,
        issuer,
        pub_a,
        pub_b,
        borrower,
        supplier,
        liq,
        tbill,
        usdc,
        usdc_sac,
        oracle,
        registry,
        queue,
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
    let repaid = t.market.repay(&t.borrower, &t.borrower, &(720 * UNIT));
    assert_eq!(repaid, debt);
    // took 720, refunded what the debt didn't need
    assert_eq!(t.usdc_token.balance(&t.borrower), 720 * UNIT - debt);
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    t.market.withdraw_collateral(&t.borrower, &(1_000 * UNIT));

    let shares = t.market.balance(&t.supplier);
    let out = t.market.withdraw_supply(&t.supplier, &shares);
    assert!(out > 10_000 * UNIT, "supplier earned interest: {out}");
    assert_eq!(t.market.balance(&t.supplier), 0);
}

#[test]
fn full_repay_works_with_the_amount_the_payer_signed() {
    // On chain the payer signs the exact tUSDC transfer when the tx is
    // simulated, and interest keeps accruing until it executes. The market
    // must take the signed amount (and refund the rest), not min(amount, debt).
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(300 * UNIT));
    advance(&t, 3_600);
    t.usdc.mint(&t.borrower, &(10 * UNIT)); // balance 310

    let amount = 305 * UNIT; // more than the debt
    t.env.mock_auths(&[MockAuth {
        address: &t.borrower,
        invoke: &MockAuthInvoke {
            contract: &t.market.address,
            fn_name: "repay",
            args: (&t.borrower, &t.borrower, amount).into_val(&t.env),
            sub_invokes: &[MockAuthInvoke {
                contract: &t.usdc.address,
                fn_name: "transfer",
                args: (&t.borrower, &t.market.address, amount).into_val(&t.env),
                sub_invokes: &[],
            }],
        },
    }]);
    let repaid = t.market.repay(&t.borrower, &t.borrower, &amount);
    assert!(repaid > 300 * UNIT && repaid < amount);
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    assert_eq!(t.usdc_token.balance(&t.borrower), 310 * UNIT - repaid);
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
    t.market.repay(&t.borrower, &t.borrower, &(101 * UNIT));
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
fn replaced_market_stops_lending() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(500 * UNIT));
    t.market.borrow(&t.borrower, &(100 * UNIT));
    let next = Address::generate(&t.env);
    assert_eq!(
        t.registry.try_set_market(&t.tbill.address, &next),
        Err(Ok(moku_types::RegistryError::MarketHasDebt.into()))
    );

    t.market.repay(&t.borrower, &t.borrower, &(100 * UNIT));
    t.registry.set_market(&t.tbill.address, &next);
    assert_eq!(
        t.market.try_borrow(&t.borrower, &UNIT),
        err(MarketError::BondInsufficient)
    );
    assert_eq!(
        t.market.try_deposit_collateral(&t.borrower, &UNIT),
        err(MarketError::BondInsufficient)
    );
    t.market.withdraw_collateral(&t.borrower, &(500 * UNIT));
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

/// Deposit 1_000 tTBILL, borrow `debt`, then the NAV (and both mock
/// publishers) move to `nav`, as the demo does.
fn open_and_drop(t: &T, debt: i128, nav: i128) {
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &debt);
    advance(t, 1);
    set_prices(t, ONE, nav);
}

#[test]
fn approved_liquidator_wins_the_dutch_auction() {
    // PRD demo A / worked example: 1000 tTBILL, 700 debt, price -15%
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(700 * UNIT));
    let keeper = Address::generate(&t.env);
    assert_eq!(
        t.market.try_start_auction(&keeper, &t.borrower),
        err(MarketError::PositionHealthy)
    );

    advance(&t, 1);
    set_prices(&t, ONE, 85 * ONE / 100);
    let hf = t.market.account(&t.borrower).health_factor;
    assert!(hf < 10_000_000, "HF {hf} should be < 1");

    let a = t.market.start_auction(&keeper, &t.borrower);
    assert_eq!(a.end, a.start + 120);
    assert_eq!(a.max_repay, t.market.debt_of(&t.borrower) / 2);
    assert_eq!(
        t.market.account(&t.borrower).status,
        PositionStatus::InAuction
    );
    assert_eq!(
        t.market.try_start_auction(&keeper, &t.borrower),
        err(MarketError::AuctionActive)
    );
    // InAuction: no new borrows or withdrawals
    assert_eq!(
        t.market.try_borrow(&t.borrower, &UNIT),
        err(MarketError::WrongStatus)
    );

    // a non-approved address is rejected
    let mallory = Address::generate(&t.env);
    t.tbill.set_authorized(&mallory, &true);
    t.usdc.mint(&mallory, &(1_000 * UNIT));
    assert_eq!(
        t.market.try_bid(&mallory, &t.borrower, &(100 * UNIT)),
        err(MarketError::NotApprovedLiquidator)
    );

    // the bonus rises: 60% of the window -> 3% of the 5% cap
    assert_eq!(t.market.current_bonus_bps(&t.borrower), 0);
    advance(&t, 72);
    assert_eq!(t.market.current_bonus_bps(&t.borrower), 300);

    let repay = a.max_repay;
    let out = t.market.bid(&t.liq, &t.borrower, &repay);
    // repay * 1.03 / 0.85
    assert_eq!(
        out,
        health::collateral_for_repay(repay, 300, 85 * ONE / 100)
    );
    assert_eq!(t.tbill_token.balance(&t.liq), out);
    assert_eq!(t.usdc_token.balance(&t.liq), 10_000 * UNIT - repay);

    let acc = t.market.account(&t.borrower);
    assert_eq!(acc.status, PositionStatus::Active); // auction closed
    assert_eq!(acc.collateral, 1_000 * UNIT - out);
    assert!(
        acc.health_factor > 11_000_000,
        "HF back above 1.1: {}",
        acc.health_factor
    );
    assert_eq!(t.market.auction(&t.borrower), None);
    assert_eq!(t.market.state().booked_collateral, acc.collateral);
}

#[test]
fn bid_checks_close_factor_and_sac_authorization() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 80 * ONE / 100); // HF 0.91
    let a = t.market.start_auction(&t.liq, &t.borrower);

    assert_eq!(
        t.market.try_bid(&t.liq, &t.borrower, &(a.max_repay + 1)),
        err(MarketError::RepayExceedsCloseFactor)
    );
    t.tbill.set_authorized(&t.liq, &false);
    assert_eq!(
        t.market.try_bid(&t.liq, &t.borrower, &(100 * UNIT)),
        err(MarketError::LiquidatorNotAuthorized)
    );
    t.tbill.set_authorized(&t.liq, &true);

    // a partial bid that leaves HF < 1 keeps the auction open
    t.market.bid(&t.liq, &t.borrower, &(100 * UNIT));
    let open = t.market.auction(&t.borrower).unwrap();
    assert_eq!(open.repaid, 100 * UNIT);
    assert_eq!(
        t.market
            .try_bid(&t.liq, &t.borrower, &(a.max_repay - 100 * UNIT + 1)),
        err(MarketError::RepayExceedsCloseFactor)
    );
    // the rest of max_repay closes it
    t.market
        .bid(&t.liq, &t.borrower, &(a.max_repay - 100 * UNIT));
    assert_eq!(t.market.auction(&t.borrower), None);
}

#[test]
fn bid_refuses_a_position_that_is_healthy_again() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 85 * ONE / 100); // HF 0.97
    let a = t.market.start_auction(&t.liq, &t.borrower);

    // the borrower cures the position by repaying 200 (repay is always allowed)
    t.usdc.mint(&t.borrower, &(200 * UNIT));
    t.market.repay(&t.borrower, &t.borrower, &(200 * UNIT));
    assert!(t.market.account(&t.borrower).health_factor >= 10_000_000);
    advance(&t, 60);
    assert_eq!(
        t.market.try_bid(&t.liq, &t.borrower, &a.max_repay),
        err(MarketError::PositionHealthy)
    );
    assert_eq!(t.tbill_token.balance(&t.liq), 0);

    // anyone closes the auction early; the borrower can borrow again
    assert_eq!(t.market.expire_auction(&t.borrower), 0);
    assert_eq!(t.market.auction(&t.borrower), None);
    assert_eq!(
        t.market.position(&t.borrower).status,
        PositionStatus::Active
    );
    t.market.borrow(&t.borrower, &UNIT);
}

#[test]
fn bid_refuses_after_the_price_recovers() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 85 * ONE / 100);
    let a = t.market.start_auction(&t.liq, &t.borrower);
    advance(&t, 60);
    set_prices(&t, ONE, ONE); // NAV back to 1.00, HF 1.14
    assert_eq!(
        t.market.try_bid(&t.liq, &t.borrower, &a.max_repay),
        err(MarketError::PositionHealthy)
    );
}

#[test]
fn bid_while_closed_pays_out_at_the_nav_without_the_haircut() {
    let t = setup();
    let asset = Asset::Stellar(t.tbill.address.clone());
    let mut cfg = t.oracle.asset_cfg(&asset);
    cfg.hours = Hours::Window(MarketHours {
        open_secs_utc: 0,
        close_secs_utc: 86_400,
        weekdays_mask: 0x7f,
        force_closed: false,
    });
    t.oracle.set_asset(&asset, &cfg, &t.issuer);
    let nav = 885 * ONE / 1_000;
    open_and_drop(&t, 700 * UNIT, nav); // HF 1.01
    assert_eq!(
        t.market.try_start_auction(&t.liq, &t.borrower),
        err(MarketError::PositionHealthy)
    );

    t.oracle.set_force_closed(&asset, &true); // the 2% haircut puts HF at 0.99
    let a = t.market.start_auction(&t.liq, &t.borrower);
    let out = t.market.bid(&t.liq, &t.borrower, &a.max_repay);
    assert_eq!(out, health::collateral_for_repay(a.max_repay, 0, nav));
}

#[test]
fn unhealthy_auction_cannot_be_closed_early() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 85 * ONE / 100);
    t.market.start_auction(&t.liq, &t.borrower);
    advance(&t, 60);
    assert_eq!(
        t.market.try_expire_auction(&t.borrower),
        err(MarketError::AuctionNotEnded)
    );
}

#[test]
fn bid_takes_at_most_all_collateral() {
    let t = setup();
    // NAV crash to 0.30: 1000 tTBILL = 300 tUSDC against 700 debt
    open_and_drop(&t, 700 * UNIT, 30 * ONE / 100);
    let mut p = params();
    p.close_factor_bps = 10_000;
    t.registry.admin_set_risk_params(&t.tbill.address, &p);
    t.market.start_auction(&t.liq, &t.borrower);
    advance(&t, 120); // full 5% bonus

    let usdc_before = t.usdc_token.balance(&t.liq);
    let out = t.market.bid(&t.liq, &t.borrower, &(700 * UNIT));
    assert_eq!(out, 1_000 * UNIT);
    // paid only what 1000 tTBILL is worth at a 5% bonus: 300 / 1.05
    let paid = usdc_before - t.usdc_token.balance(&t.liq);
    assert_eq!(
        paid,
        health::repay_for_collateral(1_000 * UNIT, 500, 30 * ONE / 100)
    );
    assert!(paid < 286 * UNIT);
}

#[test]
fn debt_left_without_collateral_is_written_off() {
    let t = setup();
    // NAV crash to 0.30: 1000 tTBILL = 300 tUSDC against 700 debt
    open_and_drop(&t, 700 * UNIT, 30 * ONE / 100);
    let mut p = params();
    p.close_factor_bps = 10_000;
    t.registry.admin_set_risk_params(&t.tbill.address, &p);
    t.market.start_auction(&t.liq, &t.borrower);
    let share_price = t.market.share_price();

    // Bid takes all 1000 tTBILL: remaining unbacked debt is written off and
    // the auction closes immediately so no phantom interest can accrue.
    t.market.bid(&t.liq, &t.borrower, &(700 * UNIT));
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    assert_eq!(t.market.total_debt(), 0);
    assert_eq!(t.market.auction(&t.borrower), None);
    assert!(t.market.share_price() < share_price); // suppliers absorb it
    let pos = t.market.position(&t.borrower);
    assert_eq!((pos.collateral, pos.status), (0, PositionStatus::Active));
    assert_eq!(
        t.market.try_start_auction(&t.liq, &t.borrower),
        err(MarketError::PositionHealthy)
    );

    // and it no longer earns phantom interest
    let share_price = t.market.share_price();
    advance(&t, 30 * 86_400);
    assert_eq!(t.market.share_price(), share_price);
}

#[test]
fn bid_hitting_close_factor_with_empty_collateral_writes_off_bad_debt() {
    let t = setup();
    // 1000 tTBILL = 350 tUSDC at 0.35; 700 debt with 50% close factor (max_repay = 350).
    // At t = 0 (0% bonus), bidding 350 takes all 1000 tTBILL AND reaches max_repay,
    // which previously closed the auction leaving 350 unbacked debt Active.
    open_and_drop(&t, 700 * UNIT, 35 * ONE / 100);
    let a = t.market.start_auction(&t.liq, &t.borrower);
    let share_price = t.market.share_price();

    let out = t.market.bid(&t.liq, &t.borrower, &a.max_repay);
    assert_eq!(out, 1_000 * UNIT);
    assert_eq!(t.market.auction(&t.borrower), None);
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    assert_eq!(t.market.total_debt(), 0);
    assert!(t.market.share_price() < share_price);
}

#[test]
fn frozen_or_unpriced_positions_are_not_auctioned() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 80 * ONE / 100);
    t.market.set_position_frozen(&t.borrower, &true);
    assert_eq!(
        t.market.try_start_auction(&t.liq, &t.borrower),
        err(MarketError::AccountFrozen)
    );
    t.market.set_position_frozen(&t.borrower, &false);

    advance(&t, 27 * 3_600); // every price is stale
    assert_eq!(
        t.market.try_start_auction(&t.liq, &t.borrower),
        err(MarketError::OracleUnavailable)
    );
}

#[test]
fn freezing_a_position_ends_its_auction() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 80 * ONE / 100);
    t.market.start_auction(&t.liq, &t.borrower);
    t.market.set_position_frozen(&t.borrower, &true);
    assert_eq!(t.market.auction(&t.borrower), None);
    advance(&t, 3_600);
    t.market.set_position_frozen(&t.borrower, &false);
    assert_eq!(
        t.market.try_expire_auction(&t.borrower),
        err(MarketError::NoAuction)
    );

    let a = t.market.start_auction(&t.liq, &t.borrower);
    assert_eq!(a.end, t.env.ledger().timestamp() + 120);
    assert_eq!(t.market.current_bonus_bps(&t.borrower), 0);
}

#[test]
fn auction_gets_a_full_window_after_an_outage() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 80 * ONE / 100);
    t.market.start_auction(&t.liq, &t.borrower);
    assert_eq!(
        t.market.try_pause_auction(&t.borrower),
        err(MarketError::BiddingOpen)
    );

    advance(&t, 27 * 3_600); // every price is stale
    t.market.pause_auction(&t.borrower);
    assert_eq!(
        t.market.try_resume_auction(&t.borrower),
        err(MarketError::OracleUnavailable)
    );

    set_prices(&t, ONE, 80 * ONE / 100);
    assert_eq!(
        t.market.try_expire_auction(&t.borrower),
        err(MarketError::AuctionPaused)
    );
    assert_eq!(
        t.market.try_bid(&t.liq, &t.borrower, &UNIT),
        err(MarketError::AuctionPaused)
    );
    let a = t.market.resume_auction(&t.borrower);
    assert_eq!(a.end, t.env.ledger().timestamp() + 120);
    assert_eq!(t.market.current_bonus_bps(&t.borrower), 0);
    assert_eq!(
        t.market.try_expire_auction(&t.borrower),
        err(MarketError::AuctionNotEnded)
    );
    advance(&t, 120);
    assert_eq!(t.market.expire_auction(&t.borrower), 1);
}

#[test]
fn unauthorized_borrower_sac_cannot_block_liquidation() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 80 * ONE / 100);
    // Borrower loses SAC authorization (e.g. removes their own zero-balance
    // trustline after depositing all tTBILL): must still be liquidatable.
    t.tbill.set_authorized(&t.borrower, &false);

    let a = t.market.start_auction(&t.liq, &t.borrower);
    advance(&t, 60);
    let out = t.market.bid(&t.liq, &t.borrower, &(100 * UNIT));
    assert!(out > 0);
    // Remaining auction can still expire into redemption even without borrower SAC auth
    advance(&t, 60);
    assert!(a.end <= t.env.ledger().timestamp());
    let claim_id = t.market.expire_auction(&t.borrower);
    assert_eq!(claim_id, 1);
}

/// Unhealthy position, auction started, window over with no bids.
/// Returns (claim id, frozen debt).
fn expire_unsold(t: &T, nav: i128) -> (u64, i128) {
    open_and_drop(t, 700 * UNIT, nav);
    t.market.start_auction(&t.liq, &t.borrower);
    advance(t, 120);
    let debt = t.market.debt_of(&t.borrower);
    (t.market.expire_auction(&t.borrower), debt)
}

#[test]
fn no_bidder_sends_collateral_to_the_queue_and_the_issuer_settles() {
    // PRD demo B
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 80 * ONE / 100);
    t.market.start_auction(&t.liq, &t.borrower);
    assert_eq!(
        t.market.try_expire_auction(&t.borrower),
        err(MarketError::AuctionNotEnded)
    );
    advance(&t, 120);
    let debt = t.market.debt_of(&t.borrower);
    let share_price = t.market.share_price();
    let claim_id = t.market.expire_auction(&t.borrower);
    assert_eq!(claim_id, 1);

    let pos = t.market.position(&t.borrower);
    assert_eq!(pos.status, PositionStatus::InRedemption);
    assert_eq!(pos.collateral, 0);
    assert_eq!(pos.claim_id, 1);
    assert_eq!(t.tbill_token.balance(&t.queue.address), 1_000 * UNIT);
    assert_eq!(t.tbill_token.balance(&t.market.address), 0);
    let s = t.market.state();
    assert_eq!(s.in_redemption, debt);
    assert_eq!(s.booked_collateral, 0);
    assert_eq!(s.total_debt_shares, 0);
    assert!(t.market.share_price() >= share_price);

    // the debt is frozen while the issuer has the claim
    advance(&t, 3_600);
    assert_eq!(t.market.debt_of(&t.borrower), debt);
    assert_eq!(
        t.market.try_repay(&t.borrower, &t.borrower, &UNIT),
        err(MarketError::NoDebt)
    );

    // the issuer buys the collateral back at NAV 0.80 minus 0.5%
    let borrower_usdc = t.usdc_token.balance(&t.borrower);
    let paid = t.queue.settle(&claim_id);
    assert_eq!(paid, 796 * UNIT);
    assert_eq!(
        t.usdc_token.balance(&t.borrower),
        borrower_usdc + paid - debt
    );

    assert_eq!(
        t.market.position(&t.borrower).status,
        PositionStatus::Closed
    );
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    assert_eq!(t.market.state().in_redemption, 0);
    assert_eq!(t.market.redemption(&claim_id), None);
    assert_eq!(t.tbill_token.balance(&t.queue.address), 0); // redeemed = burned
    assert!(t.market.share_price() >= share_price); // suppliers lost nothing
    assert_eq!(t.registry.bond_balance(&t.tbill.address), 5_000 * UNIT);
}

#[test]
fn redemption_shortfall_is_drawn_from_the_bond() {
    let t = setup();
    let (claim_id, debt) = expire_unsold(&t, 50 * ONE / 100);
    let share_price = t.market.share_price();
    let paid = t.queue.settle(&claim_id);
    assert_eq!(paid, 4_975_000_000); // 1000 * 0.50 * 99.5%
    assert_eq!(
        t.registry.bond_balance(&t.tbill.address),
        5_000 * UNIT - (debt - paid)
    );
    assert!(t.market.share_price() >= share_price);
}

#[test]
fn silent_issuer_is_paid_for_by_the_bond() {
    let t = setup();
    let (claim_id, debt) = expire_unsold(&t, 80 * ONE / 100);
    let borrower_usdc = t.usdc_token.balance(&t.borrower);
    advance(&t, 300); // settle deadline
    let paid = t.queue.force_settle(&claim_id);
    assert_eq!(paid, 796 * UNIT);
    assert_eq!(t.registry.bond_balance(&t.tbill.address), 4_204 * UNIT);
    assert_eq!(
        t.usdc_token.balance(&t.borrower),
        borrower_usdc + paid - debt
    );
    assert_eq!(
        t.market.position(&t.borrower).status,
        PositionStatus::Closed
    );
    assert!(t.queue.claim(&claim_id).forced);
}

#[test]
fn bond_pays_when_the_issuer_nav_was_already_invalid_at_enqueue() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(650 * UNIT));
    advance(&t, 1);
    // the publishers see 0.80 while the issuer leaves its NAV at 1.00
    let now = t.env.ledger().timestamp();
    let asset = Asset::Stellar(t.tbill.address.clone());
    for (publisher, id) in [(&t.pub_a, 2), (&t.pub_b, 3)] {
        t.oracle
            .publish(publisher, &asset, &id, &(80 * ONE / 100), &now);
    }
    t.market.start_auction(&t.liq, &t.borrower);
    advance(&t, 120);
    let claim = t.market.expire_auction(&t.borrower);
    assert!(t.oracle.try_nav(&asset).is_err());

    advance(&t, 300);
    assert_eq!(t.queue.force_settle(&claim), 796 * UNIT);
    assert_eq!(t.market.state().in_redemption, 0);
}

#[test]
fn partly_paid_redemption_keeps_the_rest_of_the_debt_open() {
    let t = setup();
    let (claim, debt) = expire_unsold(&t, 80 * ONE / 100);
    // leave 100 tUSDC in the bond
    t.registry.draw_bond(
        &t.market.address,
        &t.tbill.address,
        &(4_900 * UNIT),
        &t.market.address,
    );
    advance(&t, 300);
    let share_price = t.market.share_price();
    assert_eq!(t.queue.force_settle(&claim), 100 * UNIT);

    let r = t.market.redemption(&claim).unwrap();
    assert_eq!(r.debt, debt - 100 * UNIT);
    assert_eq!(r.collateral, t.tbill_token.balance(&t.queue.address));
    assert_eq!(t.market.state().in_redemption, r.debt);
    assert_eq!(t.market.share_price(), share_price);
    assert_eq!(
        t.market.position(&t.borrower).status,
        PositionStatus::InRedemption
    );

    let before = t.usdc_token.balance(&t.borrower);
    let rest = t.queue.settle(&claim);
    assert_eq!(t.usdc_token.balance(&t.borrower), before + rest - r.debt);
    assert_eq!(t.market.state().in_redemption, 0);
    assert_eq!(t.market.redemption(&claim), None);
    assert_eq!(
        t.market.position(&t.borrower).status,
        PositionStatus::Closed
    );
}

#[test]
fn queue_with_pending_claims_cannot_be_replaced() {
    let t = setup();
    let (claim, _) = expire_unsold(&t, 80 * ONE / 100);
    let next = t.env.register(FixedIdQueue, ());
    assert_eq!(
        t.registry.try_set_redemption_queue(&t.tbill.address, &next),
        Err(Ok(moku_types::RegistryError::QueuePending))
    );
    t.queue.settle(&claim);
    t.registry.set_redemption_queue(&t.tbill.address, &next);
}

#[test]
fn a_reused_claim_id_never_overwrites_a_pending_redemption() {
    let t = setup();
    let fixed = t.env.register(FixedIdQueue, ());
    t.registry.set_redemption_queue(&t.tbill.address, &fixed);
    t.tbill.set_authorized(&fixed, &true);
    let (claim, _) = expire_unsold(&t, 80 * ONE / 100);
    assert_eq!(claim, 1);

    // a second unsold position gets claim id 1 again
    let other = Address::generate(&t.env);
    t.tbill.set_authorized(&other, &true);
    t.tbill.mint(&other, &(1_000 * UNIT));
    set_prices(&t, ONE, ONE);
    t.market.deposit_collateral(&other, &(1_000 * UNIT));
    t.market.borrow(&other, &(700 * UNIT));
    advance(&t, 1);
    set_prices(&t, ONE, 80 * ONE / 100);
    t.market.start_auction(&t.liq, &other);
    advance(&t, 120);
    assert_eq!(
        t.market.try_expire_auction(&other),
        err(MarketError::ClaimIdTaken)
    );
    assert_eq!(t.market.redemption(&1).unwrap().borrower, t.borrower);
}

#[test]
fn recovered_position_just_closes_the_auction() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 85 * ONE / 100);
    t.market.start_auction(&t.liq, &t.borrower);
    advance(&t, 120);
    set_prices(&t, ONE, ONE); // NAV back to 1.00, HF 1.14
    assert_eq!(t.market.expire_auction(&t.borrower), 0);
    assert_eq!(
        t.market.position(&t.borrower).status,
        PositionStatus::Active
    );
    assert_eq!(t.market.auction(&t.borrower), None);
    assert_eq!(t.queue.pending(&t.tbill.address).len(), 0);
}

#[test]
fn surplus_waits_when_the_borrower_cannot_receive_it() {
    let t = setup();
    let (claim_id, debt) = expire_unsold(&t, 80 * ONE / 100);
    // the borrower's tUSDC is frozen: settle must still go through
    t.usdc_sac.issuer().set_flag(IssuerFlags::RevocableFlag);
    t.usdc.set_authorized(&t.borrower, &false);
    let paid = t.queue.settle(&claim_id);
    assert_eq!(t.market.unclaimed(&t.borrower), paid - debt);

    t.usdc.set_authorized(&t.borrower, &true);
    assert_eq!(t.market.claim_surplus(&t.borrower), paid - debt);
    assert_eq!(t.market.unclaimed(&t.borrower), 0);
    assert_eq!(
        t.market.try_claim_surplus(&t.borrower),
        err(MarketError::InvalidAmount)
    );
}

#[test]
fn frozen_borrower_gets_the_surplus_only_after_the_unfreeze() {
    let t = setup();
    let (claim_id, debt) = expire_unsold(&t, 80 * ONE / 100);
    t.market.set_position_frozen(&t.borrower, &true);
    let before = t.usdc_token.balance(&t.borrower);
    let paid = t.queue.settle(&claim_id);
    assert_eq!(t.usdc_token.balance(&t.borrower), before);
    assert_eq!(t.market.unclaimed(&t.borrower), paid - debt);
    assert_eq!(
        t.market.try_claim_surplus(&t.borrower),
        err(MarketError::AccountFrozen)
    );

    t.market.set_position_frozen(&t.borrower, &false);
    assert_eq!(t.market.claim_surplus(&t.borrower), paid - debt);
}

#[test]
fn only_the_claims_queue_can_settle_it() {
    let t = setup();
    assert_eq!(
        t.market.try_on_redemption_settled(&7, &UNIT, &0),
        err(MarketError::UnknownClaim)
    );
    let (claim_id, _) = expire_unsold(&t, 80 * ONE / 100);
    t.env.set_auths(&[]); // nobody signs: the queue isn't the caller here
    assert!(
        t.market
            .try_on_redemption_settled(&claim_id, &(10_000 * UNIT), &0)
            .is_err()
    );
}

#[test]
fn clawback_reconcile_repays_the_debt_from_the_bond() {
    // PRD demo C
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(650 * UNIT));
    let share_price = t.market.share_price();

    t.market.set_position_frozen(&t.borrower, &true);
    assert_eq!(
        t.market.try_borrow(&t.borrower, &UNIT),
        err(MarketError::AccountFrozen)
    );
    assert_eq!(
        t.market.try_reconcile(&t.borrower),
        err(MarketError::NoShortfall)
    );

    // the issuer claws the borrower's tTBILL back out of the market
    t.tbill.clawback(&t.market.address, &(1_000 * UNIT));
    let debt = t.market.debt_of(&t.borrower);
    assert_eq!(t.market.reconcile(&t.borrower), 1_000 * UNIT);
    assert_eq!(t.env.auths()[0].0, t.issuer); // only the issuer names the borrower

    let pos = t.market.position(&t.borrower);
    assert_eq!(pos.status, PositionStatus::Closed);
    assert_eq!(pos.collateral, 0);
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    assert_eq!(t.market.state().booked_collateral, 0);
    assert_eq!(
        t.registry.bond_balance(&t.tbill.address),
        5_000 * UNIT - debt
    );
    assert!(t.market.share_price() >= share_price); // suppliers lose nothing

    // bond below its minimum: no new collateral until the issuer tops up
    let other = Address::generate(&t.env);
    t.tbill.set_authorized(&other, &true);
    t.tbill.mint(&other, &UNIT);
    assert_eq!(
        t.market.try_deposit_collateral(&other, &UNIT),
        err(MarketError::BondInsufficient)
    );
    t.registry.post_bond(&t.tbill.address, &debt);
    t.market.deposit_collateral(&other, &UNIT);
    assert_eq!(
        t.market.try_reconcile(&t.borrower),
        err(MarketError::WrongStatus)
    );
}

#[test]
fn reconcile_needs_a_frozen_borrower() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(650 * UNIT));
    t.tbill.clawback(&t.market.address, &(100 * UNIT));
    assert_eq!(
        t.market.try_reconcile(&t.borrower),
        err(MarketError::BorrowerNotFrozen)
    );
    // a SAC freeze of the borrower's own account counts too
    t.tbill.set_authorized(&t.borrower, &false);
    assert_eq!(t.market.reconcile(&t.borrower), 100 * UNIT);
}

#[test]
fn no_collateral_leaves_while_a_clawback_is_unreconciled() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 80 * ONE / 100);
    let dave = Address::generate(&t.env);
    t.tbill.set_authorized(&dave, &true);
    t.tbill.mint(&dave, &(1_000 * UNIT));
    t.market.deposit_collateral(&dave, &(1_000 * UNIT));
    t.market.start_auction(&t.liq, &t.borrower);

    // dave's tTBILL is clawed back without a freeze first
    t.tbill.clawback(&t.market.address, &(1_000 * UNIT));
    assert_eq!(t.market.clawback_shortfall(), 1_000 * UNIT);
    assert_eq!(
        t.market.try_withdraw_collateral(&dave, &(1_000 * UNIT)),
        err(MarketError::ClawbackPending)
    );
    assert_eq!(
        t.market.try_bid(&t.liq, &t.borrower, &(100 * UNIT)),
        err(MarketError::ClawbackPending)
    );
    advance(&t, 120);
    assert_eq!(
        t.market.try_expire_auction(&t.borrower),
        err(MarketError::ClawbackPending)
    );

    t.registry.post_bond(&t.tbill.address, &UNIT);
    assert_eq!(
        t.registry.try_withdraw_bond(&t.tbill.address, &UNIT),
        Err(Ok(moku_types::RegistryError::ClawbackPending))
    );

    t.market.set_position_frozen(&dave, &true);
    assert_eq!(t.market.reconcile(&dave), 1_000 * UNIT);
    assert_eq!(t.market.clawback_shortfall(), 0);
    t.registry.withdraw_bond(&t.tbill.address, &UNIT);
    t.market.bid(&t.liq, &t.borrower, &(100 * UNIT));
}

#[test]
fn anyone_reconciles_after_the_deadline_when_the_issuer_does_not() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(650 * UNIT));
    let eve = Address::generate(&t.env);
    t.tbill.set_authorized(&eve, &true);
    t.tbill.mint(&eve, &(1_000 * UNIT));
    t.market.deposit_collateral(&eve, &(1_000 * UNIT));

    t.market.set_position_frozen(&t.borrower, &true);
    assert_eq!(t.market.report_clawback(), 0);
    assert_eq!(
        t.market.try_force_reconcile(&t.borrower),
        err(MarketError::NoShortfall)
    );

    advance(&t, 10);
    t.tbill.clawback(&t.market.address, &(1_000 * UNIT));
    assert_eq!(t.market.report_clawback(), 1_000 * UNIT);
    // the issuer can't dodge by unfreezing, freezing again or naming eve later
    assert_eq!(
        t.market.try_set_position_frozen(&t.borrower, &false),
        err(MarketError::ClawbackPending)
    );
    advance(&t, 1);
    t.market.set_position_frozen(&t.borrower, &true);
    t.market.set_position_frozen(&eve, &true);

    advance(&t, 298);
    t.market.report_clawback(); // a second report doesn't restart the clock
    assert_eq!(
        t.market.try_force_reconcile(&t.borrower),
        err(MarketError::DeadlineNotReached)
    );
    advance(&t, 1);
    assert_eq!(
        t.market.try_force_reconcile(&eve),
        err(MarketError::BorrowerNotFrozen)
    );

    t.env.set_auths(&[]); // nobody signs
    let debt = t.market.debt_of(&t.borrower);
    assert_eq!(t.market.force_reconcile(&t.borrower), 1_000 * UNIT);
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    assert_eq!(
        t.registry.bond_balance(&t.tbill.address),
        5_000 * UNIT - debt
    );
    assert_eq!(
        t.market.try_force_reconcile(&eve),
        err(MarketError::NoShortfall)
    );
}

#[test]
fn partial_clawback_clears_only_the_debt_it_backed() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(650 * UNIT));
    t.market.set_position_frozen(&t.borrower, &true);
    t.tbill.clawback(&t.market.address, &(400 * UNIT));
    assert_eq!(t.market.reconcile(&t.borrower), 400 * UNIT);

    // 40% of the collateral was taken, so the bond repays 40% of the debt
    let pos = t.market.position(&t.borrower);
    assert_eq!(pos.collateral, 600 * UNIT);
    assert_eq!(pos.status, PositionStatus::Active);
    assert_eq!(t.market.debt_of(&t.borrower), 390 * UNIT);
    assert_eq!(t.registry.bond_balance(&t.tbill.address), 4_740 * UNIT);
    assert_eq!(
        t.market.try_withdraw_collateral(&t.borrower, &(600 * UNIT)),
        err(MarketError::AccountFrozen)
    );
    t.market.set_position_frozen(&t.borrower, &false);
    t.market.repay(&t.borrower, &t.borrower, &(390 * UNIT));
    t.market.withdraw_collateral(&t.borrower, &(600 * UNIT));
}

#[test]
fn a_tiny_clawback_does_not_forgive_the_debt() {
    let t = setup();
    let rich = Address::generate(&t.env);
    t.tbill.set_authorized(&rich, &true);
    t.tbill.mint(&rich, &(20_000 * UNIT));
    t.market.deposit_collateral(&rich, &(20_000 * UNIT));
    t.market.borrow(&rich, &(9_000 * UNIT));
    let share_price = t.market.share_price();

    t.market.set_position_frozen(&rich, &true);
    t.tbill.clawback(&t.market.address, &1);
    assert_eq!(t.market.reconcile(&rich), 1);
    assert_eq!(t.market.debt_of(&rich), 9_000 * UNIT);
    assert_eq!(t.registry.bond_balance(&t.tbill.address), 5_000 * UNIT);
    assert!(t.market.share_price() >= share_price);
}

#[test]
fn reconcile_ends_a_running_auction() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 80 * ONE / 100);
    t.market.start_auction(&t.liq, &t.borrower);
    t.market.set_position_frozen(&t.borrower, &true);
    t.tbill.clawback(&t.market.address, &(1_000 * UNIT));
    t.market.reconcile(&t.borrower);
    assert_eq!(t.market.auction(&t.borrower), None);
    assert_eq!(
        t.market.position(&t.borrower).status,
        PositionStatus::Closed
    );
}

#[test]
fn bond_too_small_leaves_bad_debt_for_suppliers() {
    let t = setup();
    let rich = Address::generate(&t.env);
    t.tbill.set_authorized(&rich, &true);
    t.tbill.mint(&rich, &(20_000 * UNIT));
    t.market.deposit_collateral(&rich, &(20_000 * UNIT));
    t.market.borrow(&rich, &(9_000 * UNIT));

    t.market.set_position_frozen(&rich, &true);
    t.tbill.clawback(&t.market.address, &(20_000 * UNIT));
    t.market.reconcile(&rich);
    // the bond paid 5_000 of 9_000; suppliers absorb 4_000
    assert_eq!(t.registry.bond_balance(&t.tbill.address), 0);
    assert_eq!(t.market.debt_of(&rich), 0);
    assert!(t.market.share_price() < INDEX_SCALE * 61 / 100);
}

#[test]
fn bad_debt_reduces_reserves_before_suppliers() {
    let t = setup();
    let rich = Address::generate(&t.env);
    t.tbill.set_authorized(&rich, &true);
    t.tbill.mint(&rich, &(20_000 * UNIT));
    t.market.deposit_collateral(&rich, &(20_000 * UNIT));
    // Borrow 9_500 of 10_000 cash -> high utilization (> 80% kink)
    t.market.borrow(&rich, &(9_500 * UNIT));

    // Accrue 2 years of high interest so uncollected reserves exceed idle cash (500)
    advance(&t, 2 * YEAR);
    t.market.accrue();
    let s_before = t.market.state();
    assert!(
        s_before.reserves > s_before.cash,
        "reserves {} should exceed idle cash {}",
        s_before.reserves,
        s_before.cash
    );

    // Drain bond to 0 (via admin min_bond=0) so cash stays below accrued reserves
    let mut p = params();
    p.min_bond = 0;
    t.registry.admin_set_risk_params(&t.tbill.address, &p);
    t.registry.withdraw_bond(&t.tbill.address, &(5_000 * UNIT));

    // Full clawback with 0 bond: without reserves write-down, total_assets
    // (cash - reserves) would go negative and brick supply/withdraw_supply.
    t.market.set_position_frozen(&rich, &true);
    t.tbill.clawback(&t.market.address, &(20_000 * UNIT));
    t.market.reconcile(&rich);

    assert_eq!(t.market.state().reserves, 0);
    assert!(t.market.share_price() > 0);
    let shares = t.market.balance(&t.supplier);
    let withdrawn = t.market.withdraw_supply(&t.supplier, &shares);
    assert!(withdrawn > 0 && withdrawn < 500 * UNIT);
}

#[test]
fn accruing_calls_always_write_the_state() {
    // Found on testnet: a start_auction simulated in the same second as the
    // last accrual had nothing to accrue, so its footprint only read the
    // market instance. A few seconds later, when it ran, interest did
    // accrue, the state was written and the tx failed with "access outside
    // the footprint". So every accruing call writes the state, even with
    // nothing to accrue, and its footprint no longer depends on when it was
    // simulated.
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(650 * UNIT));

    t.market.accrue(); // same timestamp as the borrow: nothing to accrue
    let writes = t.env.cost_estimate().resources().write_entries;
    assert!(writes >= 1, "accrue wrote {writes} entries");
}

#[test]
fn fully_repaid_auction_and_redemption_account_work_without_oracle() {
    let t = setup();
    open_and_drop(&t, 700 * UNIT, 85 * ONE / 100);
    t.market.start_auction(&t.liq, &t.borrower);

    // Borrower repays 100% of their debt, then oracle goes stale (> 26 h)
    t.usdc.mint(&t.borrower, &(10 * UNIT));
    t.market.repay(&t.borrower, &t.borrower, &(710 * UNIT));
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    advance(&t, 27 * 3_600);

    // Must still close the auction and allow collateral withdrawal without oracle
    assert_eq!(t.market.expire_auction(&t.borrower), 0);
    assert_eq!(
        t.market.position(&t.borrower).status,
        PositionStatus::Active
    );
    t.market.withdraw_collateral(&t.borrower, &(1_000 * UNIT));

    // Also check InRedemption: account() works without oracle and supply APR is 0
    let t2 = setup();
    let (_, debt) = expire_unsold(&t2, 80 * ONE / 100);
    assert_eq!(t2.market.rates().1, 0); // all debt is frozen in redemption
    advance(&t2, 27 * 3_600);
    let acc = t2.market.account(&t2.borrower);
    assert_eq!(acc.status, PositionStatus::InRedemption);
    assert_eq!(acc.collateral, 0);
    assert_eq!(acc.debt, debt);
}

#[test]
fn dust_repay_burning_zero_shares_is_rejected() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(700 * UNIT));
    advance(&t, YEAR); // borrow_index > INDEX_SCALE
    t.market.accrue();
    assert!(t.market.state().borrow_index > INDEX_SCALE);

    // 1 stroop rounds down to 0 debt shares: must be rejected, not kept for free
    let before = t.usdc_token.balance(&t.borrower);
    assert_eq!(
        t.market.try_repay(&t.borrower, &t.borrower, &1),
        err(MarketError::InvalidAmount)
    );
    assert_eq!(t.usdc_token.balance(&t.borrower), before);
}

#[test]
fn rate_model_validate_handles_u32_overflow() {
    let bad = RateModel {
        base_bps: u32::MAX,
        slope1_bps: 1,
        kink_bps: 8_000,
        slope2_bps: 0,
        reserve_factor_bps: 1_000,
    };
    assert_eq!(interest::validate(&bad), Err(MarketError::InvalidRateModel));
}

#[test]
fn in_redemption_debt_counts_toward_borrow_cap_and_huge_borrow_will_not_panic() {
    let t = setup();
    let (_, frozen_debt) = expire_unsold(&t, 80 * ONE / 100);
    assert!(frozen_debt > 700 * UNIT - 1);

    let rich = Address::generate(&t.env);
    t.tbill.set_authorized(&rich, &true);
    t.tbill.mint(&rich, &(100_000 * UNIT));
    set_prices(&t, ONE, ONE);
    t.market.deposit_collateral(&rich, &(100_000 * UNIT));

    assert_eq!(
        t.market.try_borrow(&rich, &i128::MAX),
        err(MarketError::ExceedsBorrowLimit)
    );
    let remaining_cap = params().borrow_cap - frozen_debt;
    assert_eq!(
        t.market.try_borrow(&rich, &(remaining_cap + 1)),
        err(MarketError::BorrowCapReached)
    );
    t.market.borrow(&rich, &remaining_cap);
}

#[test]
fn dust_collateral_buyout_succeeds_after_accrual_and_repaid_auction_closes_while_frozen() {
    let t = setup();
    t.market.deposit_collateral(&t.borrower, &(1_000 * UNIT));
    t.market.borrow(&t.borrower, &(700 * UNIT));
    advance(&t, YEAR);
    t.market.accrue();
    assert!(t.market.state().borrow_index > INDEX_SCALE);

    let mut p = params();
    p.close_factor_bps = 10_000;
    t.registry.admin_set_risk_params(&t.tbill.address, &p);
    t.market.set_position_frozen(&t.borrower, &true);
    t.tbill.clawback(&t.market.address, &(1_000 * UNIT - 1));
    t.market.reconcile(&t.borrower);
    t.market.set_position_frozen(&t.borrower, &false);
    assert_eq!(t.market.position(&t.borrower).collateral, 1);
    assert!(t.market.debt_of(&t.borrower) > 1);

    // Price drops to 0.50 -> 1 stroop collateral is unhealthy, repay_for_collateral = 1 stroop
    advance(&t, 1);
    set_prices(&t, ONE, 50 * ONE / 100);
    let a = t.market.start_auction(&t.liq, &t.borrower);
    let out = t.market.bid(&t.liq, &t.borrower, &a.max_repay);
    assert_eq!(out, 1);
    assert_eq!(t.market.debt_of(&t.borrower), 0);
    assert_eq!(t.market.auction(&t.borrower), None);

    // A borrower who repays in full while the market is frozen can still have the dead auction closed
    t.registry.post_bond(&t.tbill.address, &(1_000 * UNIT));
    let other = Address::generate(&t.env);
    t.tbill.set_authorized(&other, &true);
    t.tbill.mint(&other, &(1_000 * UNIT));
    advance(&t, 1);
    set_prices(&t, ONE, ONE);
    t.market.deposit_collateral(&other, &(1_000 * UNIT));
    t.market.borrow(&other, &(700 * UNIT));
    advance(&t, 1);
    set_prices(&t, ONE, 80 * ONE / 100);
    t.market.start_auction(&t.liq, &other);
    t.tbill.set_authorized(&t.market.address, &false);
    t.usdc.mint(&other, &(10 * UNIT));
    t.market.repay(&other, &other, &(710 * UNIT));
    assert_eq!(t.market.expire_auction(&other), 0);
    assert_eq!(t.market.position(&other).status, PositionStatus::Active);
}

#[test]
fn set_rate_model_and_claim_reserves_respect_accrual_and_liquidity() {
    let t = setup();
    let rich = Address::generate(&t.env);
    t.tbill.set_authorized(&rich, &true);
    t.tbill.mint(&rich, &(20_000 * UNIT));
    t.market.deposit_collateral(&rich, &(20_000 * UNIT));
    t.market.borrow(&rich, &(9_500 * UNIT));

    advance(&t, YEAR);
    let index_before_switch = t.market.state().borrow_index;
    let mut bad = rate();
    bad.kink_bps = 10_000;
    assert_eq!(
        t.market.try_set_rate_model(&bad),
        Err(Ok(MarketError::InvalidRateModel.into()))
    );

    let mut higher = rate();
    higher.base_bps = 500;
    t.market.set_rate_model(&higher);
    // Switching rate model accrues at the old rate up to now first
    assert_eq!(t.market.state().borrow_index, index_before_switch);
    assert_eq!(t.market.rate_model(), higher);

    // Accrue 2 more years so reserves exceed remaining idle cash (500 tUSDC)
    advance(&t, 2 * YEAR);
    t.market.accrue();
    let s = t.market.state();
    assert!(s.reserves > s.cash);

    let treasury = Address::generate(&t.env);
    assert_eq!(
        t.market.try_claim_reserves(&treasury, &(s.reserves + 1)),
        Err(Ok(MarketError::InvalidAmount.into()))
    );
    assert_eq!(
        t.market.try_claim_reserves(&treasury, &(s.cash + 1)),
        Err(Ok(MarketError::InsufficientLiquidity.into()))
    );

    let share_price_before = t.market.share_price();
    t.market.claim_reserves(&treasury, &(200 * UNIT));
    assert_eq!(t.usdc_token.balance(&treasury), 200 * UNIT);
    assert_eq!(t.market.state().reserves, s.reserves - 200 * UNIT);
    assert_eq!(t.market.share_price(), share_price_before);
}
