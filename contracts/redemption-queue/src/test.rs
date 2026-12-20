//! Queue tests with the real guard-oracle and issuer-registry, a tTBILL SAC
//! with issuer flags, and a mock market that records the settle callback.
//! The full market <-> queue round trip is tested in credit-market.

extern crate std;

use super::*;
use guard_oracle::{
    GuardOracle, GuardOracleClient,
    types::{AssetCfg, Hours, PushSource, Quote, SourceCfg, SourceKind},
};
use issuer_registry::{IssuerRegistry, IssuerRegistryClient};
use moku_types::{RiskParams, math::mul_div_ceil};
use soroban_sdk::{
    Env, String, contract, contractimpl,
    testutils::{Address as _, IssuerFlags, Ledger},
    token::{StellarAssetClient, TokenClient},
    vec,
};

const UNIT: i128 = 10_000_000; // 1 token, 7 dp
const ONE: i128 = 100_000_000_000_000; // 1.0 at 14 dp
const START: u64 = 1_797_206_400; // 2026-12-14

/// Stands in for credit-market: remembers what each claim paid.
#[contract]
pub struct MockMarket;

#[contractimpl]
impl MockMarket {
    pub fn on_redemption_settled(e: Env, claim_id: u64, usdc_amount: i128, _collateral_left: i128) {
        e.storage().instance().set(&claim_id, &usdc_amount);
    }

    pub fn settled(e: Env, claim_id: u64) -> Option<i128> {
        e.storage().instance().get(&claim_id)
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
    issuer: Address,
    borrower: Address,
    tbill: StellarAssetClient<'a>,
    tbill_token: TokenClient<'a>,
    usdc_token: TokenClient<'a>,
    oracle: GuardOracleClient<'a>,
    registry: IssuerRegistryClient<'a>,
    market: MockMarketClient<'a>,
    queue: RedemptionQueueClient<'a>,
}

fn setup<'a>() -> T<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = START);

    let owner = Address::generate(&env);
    let issuer = Address::generate(&env);
    let borrower = Address::generate(&env);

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
    let market = MockMarketClient::new(&env, &env.register(MockMarket, ()));
    let queue = RedemptionQueueClient::new(
        &env,
        &env.register(
            RedemptionQueue,
            (&owner, &registry.address, &oracle.address, &usdc_addr),
        ),
    );

    // tTBILL priced by the issuer NAV alone (the queue only reads nav())
    oracle.set_asset(
        &Asset::Stellar(tbill.address.clone()),
        &AssetCfg {
            sources: vec![
                &env,
                SourceCfg {
                    id: 1,
                    kind: SourceKind::Push(PushSource {
                        publisher: issuer.clone(),
                        is_nav: true,
                    }),
                    max_age_secs: 26 * 3_600,
                },
            ],
            quorum: 1,
            max_deviation_bps: 200,
            closed_haircut_bps: 200,
            hours: Hours::AlwaysOpen,
            quote: Quote::Usd,
        },
        &issuer,
    );

    registry.set_market(&tbill.address, &market.address);
    registry.set_redemption_queue(&tbill.address, &queue.address);
    usdc.mint(&issuer, &(20_000 * UNIT));
    registry.register_issuer(
        &issuer,
        &tbill.address,
        &String::from_str(&env, "Test T-Bill Fund"),
        &queue.address,
        &params(),
        &(5_000 * UNIT),
    );
    queue.set_market(&market.address, &true);
    tbill.set_authorized(&queue.address, &true);

    let t = T {
        tbill_token: TokenClient::new(&env, &tbill.address),
        usdc_token: TokenClient::new(&env, &usdc_addr),
        env,
        issuer,
        borrower,
        tbill,
        oracle,
        registry,
        market,
        queue,
    };
    publish_nav(&t, ONE);
    t
}

fn publish_nav(t: &T, nav: i128) {
    let now = t.env.ledger().timestamp();
    t.oracle.publish(
        &t.issuer,
        &Asset::Stellar(t.tbill.address.clone()),
        &1,
        &nav,
        &now,
    );
}

/// What credit-market does in expire_auction: send tTBILL, then enqueue.
fn enqueue(t: &T, amount: i128) -> u64 {
    enqueue_with_debt(t, amount, 0)
}

fn enqueue_with_debt(t: &T, amount: i128, debt: i128) -> u64 {
    t.tbill.mint(&t.queue.address, &amount);
    t.queue.enqueue(
        &t.market.address,
        &t.borrower,
        &t.tbill.address,
        &amount,
        &debt,
    )
}

fn advance(t: &T, secs: u64) {
    t.env.ledger().with_mut(|l| l.timestamp += secs);
}

fn err<T>(e: QueueError) -> Result<T, Result<QueueError, soroban_sdk::InvokeError>> {
    Err(Ok(e))
}

#[test]
fn quote_math() {
    // 1000 tTBILL at NAV 0.80, 0.5% fee -> 796 tUSDC
    assert_eq!(quote_at(1_000 * UNIT, 80 * ONE / 100, 50), 796 * UNIT);
    assert_eq!(quote_at(1_000 * UNIT, ONE, 0), 1_000 * UNIT);
    assert_eq!(quote_at(0, ONE, 50), 0);
}

#[test]
fn enqueue_opens_a_pending_claim() {
    let t = setup();
    let id = enqueue(&t, 1_000 * UNIT);
    assert_eq!(id, 1);
    assert_eq!(enqueue(&t, 10 * UNIT), 2);

    let c = t.queue.claim(&id);
    assert_eq!(c.status, ClaimStatus::Pending);
    assert_eq!(c.amount, 1_000 * UNIT);
    assert_eq!(c.borrower, t.borrower);
    assert_eq!(c.market, t.market.address);
    assert_eq!(c.created, START);
    assert_eq!(c.enqueue_nav, ONE);
    assert_eq!(t.queue.pending(&t.tbill.address), vec![&t.env, 1, 2]);
    assert_eq!(t.queue.quote(&id), 995 * UNIT); // NAV 1.00 minus 0.5%
}

#[test]
fn only_allowed_markets_enqueue() {
    let t = setup();
    let other = Address::generate(&t.env);
    assert_eq!(
        t.queue
            .try_enqueue(&other, &t.borrower, &t.tbill.address, &UNIT, &0),
        err(QueueError::NotMarket)
    );
    assert_eq!(
        t.queue
            .try_enqueue(&t.market.address, &t.borrower, &t.tbill.address, &0, &0),
        err(QueueError::InvalidAmount)
    );
}

#[test]
fn issuer_settles_at_nav_minus_fee() {
    let t = setup();
    let id = enqueue(&t, 1_000 * UNIT);
    advance(&t, 60);
    publish_nav(&t, 80 * ONE / 100); // NAV fell to 0.80

    let usdc_before = t.usdc_token.balance(&t.issuer);
    let paid = t.queue.settle(&id);
    assert_eq!(paid, 796 * UNIT);

    // the issuer signed; tUSDC issuer -> market, the tTBILL is burned
    let (who, _) = t.env.auths().last().unwrap().clone();
    assert_eq!(who, t.issuer);
    assert_eq!(t.usdc_token.balance(&t.market.address), 796 * UNIT);
    assert_eq!(t.usdc_token.balance(&t.issuer), usdc_before - 796 * UNIT);
    assert_eq!(t.tbill_token.balance(&t.queue.address), 0);
    assert_eq!(t.market.settled(&id), Some(796 * UNIT));

    let c = t.queue.claim(&id);
    assert_eq!(c.status, ClaimStatus::Settled);
    assert_eq!(c.paid, 796 * UNIT);
    assert!(!c.forced);
    assert_eq!(t.queue.pending(&t.tbill.address).len(), 0);
    assert_eq!(t.queue.try_settle(&id), err(QueueError::AlreadySettled));
    assert_eq!(t.queue.try_settle(&99), err(QueueError::UnknownClaim));
}

#[test]
fn settle_needs_a_fresh_nav() {
    let t = setup();
    let id = enqueue(&t, 100 * UNIT);
    advance(&t, 97 * 3_600); // older than 96 h
    assert_eq!(t.queue.try_settle(&id), err(QueueError::NavUnavailable));
    assert_eq!(t.queue.try_quote(&id), err(QueueError::NavUnavailable));
}

#[test]
fn force_settle_pays_from_the_bond_after_the_deadline() {
    let t = setup();
    let id = enqueue(&t, 1_000 * UNIT);
    advance(&t, 299);
    assert_eq!(
        t.queue.try_force_settle(&id),
        err(QueueError::DeadlineNotReached)
    );

    advance(&t, 1);
    let paid = t.queue.force_settle(&id);
    assert_eq!(paid, 995 * UNIT);
    assert_eq!(t.registry.bond_balance(&t.tbill.address), 4_005 * UNIT);
    assert_eq!(t.usdc_token.balance(&t.market.address), 995 * UNIT);
    assert_eq!(t.tbill_token.balance(&t.queue.address), 0);
    assert_eq!(t.market.settled(&id), Some(995 * UNIT));
    let c = t.queue.claim(&id);
    assert!(c.forced);
    assert_eq!(c.status, ClaimStatus::Settled);
}

#[test]
fn force_settle_uses_the_enqueue_nav_when_the_issuer_goes_dark() {
    let t = setup();
    let id = enqueue(&t, 1_000 * UNIT);
    advance(&t, 97 * 3_600); // issuer stopped publishing
    assert_eq!(t.queue.force_settle(&id), 995 * UNIT);
}

#[test]
fn issuer_cannot_block_force_settle_through_the_sac() {
    let t = setup();
    let frozen = enqueue(&t, 1_000 * UNIT);
    let clawed = enqueue(&t, 1_000 * UNIT);
    t.tbill.set_authorized(&t.queue.address, &false);
    advance(&t, 300);
    assert_eq!(t.queue.force_settle(&frozen), 995 * UNIT);
    assert_eq!(t.market.settled(&frozen), Some(995 * UNIT));

    t.tbill.set_authorized(&t.queue.address, &true);
    t.tbill.clawback(&t.queue.address, &(2_000 * UNIT));
    assert_eq!(t.queue.force_settle(&clawed), 995 * UNIT);
    assert_eq!(t.market.settled(&clawed), Some(995 * UNIT));
}

#[test]
fn force_settle_buys_only_what_the_bond_can_pay_for() {
    let t = setup();
    // 10_000 tTBILL at NAV 1.00 quotes 9_950, the bond only holds 5_000
    let id = enqueue(&t, 10_000 * UNIT);
    advance(&t, 300);
    assert_eq!(t.queue.force_settle(&id), 5_000 * UNIT);
    assert_eq!(t.registry.bond_balance(&t.tbill.address), 0);
    assert_eq!(t.market.settled(&id), Some(5_000 * UNIT));

    let c = t.queue.claim(&id);
    let bought = mul_div_ceil(10_000 * UNIT, 5_000, 9_950);
    assert_eq!(c.remaining, 10_000 * UNIT - bought);
    assert_eq!(t.tbill_token.balance(&t.queue.address), c.remaining);
    assert_eq!(c.status, ClaimStatus::Pending);
    assert_eq!(t.queue.pending(&t.tbill.address), vec![&t.env, id]);
    assert_eq!(t.queue.try_force_settle(&id), err(QueueError::BondEmpty));

    // the issuer still owes the NAV for the rest
    let rest = t.queue.settle(&id);
    assert_eq!(rest, quote_at(c.remaining, ONE, 50));
    let c = t.queue.claim(&id);
    assert_eq!((c.status, c.remaining), (ClaimStatus::Settled, 0));
    assert_eq!(c.paid, 5_000 * UNIT + rest);
    assert_eq!(t.tbill_token.balance(&t.queue.address), 0);
    assert_eq!(t.queue.pending(&t.tbill.address).len(), 0);
}

#[test]
fn bond_pays_every_claims_debt_before_any_surplus() {
    let t = setup();
    advance(&t, 1);
    publish_nav(&t, 80 * ONE / 100);
    // each claim quotes 3_980 and backs 3_250 of debt; the bond holds 5_000
    let a = enqueue_with_debt(&t, 5_000 * UNIT, 3_250 * UNIT);
    let b = enqueue_with_debt(&t, 5_000 * UNIT, 3_250 * UNIT);
    advance(&t, 300);

    assert_eq!(t.queue.force_settle(&a), 3_250 * UNIT);
    let claim = t.queue.claim(&a);
    assert_eq!((claim.status, claim.debt), (ClaimStatus::Pending, 0));
    assert!(claim.remaining > 0);
    assert_eq!(
        t.queue.try_force_settle(&a),
        err(QueueError::OtherClaimsFirst)
    );

    assert_eq!(t.queue.force_settle(&b), 1_750 * UNIT);
    assert_eq!(t.queue.claim(&b).debt, 1_500 * UNIT);

    // the issuer tops up the bond: b's debt still goes before a's surplus
    t.registry.post_bond(&t.tbill.address, &(5_000 * UNIT));
    assert_eq!(
        t.queue.try_force_settle(&a),
        err(QueueError::OtherClaimsFirst)
    );
    t.queue.force_settle(&b);
    assert_eq!(t.queue.claim(&b).status, ClaimStatus::Settled);
    assert_eq!(
        t.queue.force_settle(&a),
        quote_at(claim.remaining, 80 * ONE / 100, 50)
    );
    assert_eq!(t.queue.pending(&t.tbill.address).len(), 0);
}

#[test]
#[should_panic]
fn set_market_needs_owner() {
    let t = setup();
    t.env.set_auths(&[]);
    t.queue.set_market(&Address::generate(&t.env), &true);
}

#[test]
fn allowed_market_ttl_extends_on_reads_and_clears_on_disable() {
    use moku_types::constants::DAY_IN_LEDGERS;
    use soroban_sdk::testutils::storage::Persistent as _;

    let t = setup();
    // Advance 2 days so the remaining TTL drops below PERSISTENT_THRESHOLD
    t.env
        .ledger()
        .with_mut(|l| l.sequence_number += 2 * DAY_IN_LEDGERS);
    assert!(t.queue.is_market(&t.market.address));

    let ttl = t.env.as_contract(&t.queue.address, || {
        t.env
            .storage()
            .persistent()
            .get_ttl(&storage::DataKey::AllowedMarket(t.market.address.clone()))
    });
    assert!(ttl >= 29 * DAY_IN_LEDGERS, "TTL was not extended: {ttl}");

    t.queue.set_market(&t.market.address, &false);
    assert!(!t.queue.is_market(&t.market.address));
    let exists = t.env.as_contract(&t.queue.address, || {
        t.env
            .storage()
            .persistent()
            .has(&storage::DataKey::AllowedMarket(t.market.address.clone()))
    });
    assert!(!exists);
}

#[test]
fn force_settle_falls_back_to_enqueue_nav_on_overflow_and_clears_pending_key() {
    let t = setup();
    let id = enqueue(&t, 1_000 * UNIT);

    // Rogue issuer pushes an absurd NAV that overflows amount * nav:
    // quote/settle refuse cleanly, and force_settle falls back to enqueue_nav.
    advance(&t, 300);
    publish_nav(&t, i128::MAX);
    assert_eq!(t.queue.try_quote(&id), err(QueueError::NavUnavailable));
    assert_eq!(t.queue.try_settle(&id), err(QueueError::NavUnavailable));

    assert_eq!(t.queue.force_settle(&id), 995 * UNIT);
    let pending_exists = t.env.as_contract(&t.queue.address, || {
        t.env
            .storage()
            .persistent()
            .has(&storage::DataKey::Pending(t.tbill.address.clone()))
    });
    assert!(!pending_exists);
}
