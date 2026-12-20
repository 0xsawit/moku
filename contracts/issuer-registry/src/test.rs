extern crate std;

use super::*;
use soroban_sdk::{
    Env, IntoVal, String, Symbol, Vec, contract, contractimpl, symbol_short,
    testutils::{Address as _, AuthorizedFunction, AuthorizedInvocation, MockAuth, MockAuthInvoke},
    token::{StellarAssetClient, TokenClient},
};

const UNIT: i128 = 10_000_000; // 1 token, 7 decimals

/// Stands in for redemption-queue's `pending` view.
#[contract]
pub struct MockQueue;

#[contractimpl]
impl MockQueue {
    pub fn set_pending(e: Env, ids: Vec<u64>) {
        e.storage().instance().set(&symbol_short!("p"), &ids);
    }
    pub fn pending(e: Env, _asset: Address) -> Vec<u64> {
        e.storage()
            .instance()
            .get(&symbol_short!("p"))
            .unwrap_or_else(|| Vec::new(&e))
    }
}

/// Stands in for credit-market's views.
#[contract]
pub struct MockMarket;

#[contractimpl]
impl MockMarket {
    pub fn set_shortfall(e: Env, amount: i128) {
        e.storage().instance().set(&symbol_short!("s"), &amount);
    }
    pub fn clawback_shortfall(e: Env) -> i128 {
        e.storage().instance().get(&symbol_short!("s")).unwrap_or(0)
    }
    pub fn set_debt(e: Env, amount: i128) {
        e.storage().instance().set(&symbol_short!("d"), &amount);
    }
    pub fn total_debt(e: Env) -> i128 {
        e.storage().instance().get(&symbol_short!("d")).unwrap_or(0)
    }
}

fn demo_params() -> RiskParams {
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

struct Setup<'a> {
    env: Env,
    owner: Address,
    issuer: Address,
    tbill: Address,
    usdc: TokenClient<'a>,
    queue: Address,
    registry: IssuerRegistryClient<'a>,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();

    let owner = Address::generate(&env);
    let issuer = Address::generate(&env);
    let usdc_admin = Address::generate(&env);

    // tTBILL: SAC admin is the issuer. tUSDC: mock, minted freely.
    let tbill = env
        .register_stellar_asset_contract_v2(issuer.clone())
        .address();
    let usdc = env.register_stellar_asset_contract_v2(usdc_admin).address();
    StellarAssetClient::new(&env, &usdc).mint(&issuer, &(20_000 * UNIT));

    let id = env.register(IssuerRegistry, (&owner, &usdc));
    let registry = IssuerRegistryClient::new(&env, &id);
    let queue = Address::generate(&env);
    registry.set_redemption_queue(&tbill, &queue); // admin wires the queue

    Setup {
        usdc: TokenClient::new(&env, &usdc),
        env,
        owner,
        issuer,
        tbill,
        queue,
        registry,
    }
}

fn register(s: &Setup, bond: i128) {
    s.registry.register_issuer(
        &s.issuer,
        &s.tbill,
        &String::from_str(&s.env, "Test T-Bill Fund"),
        &s.queue,
        &demo_params(),
        &bond,
    );
}

#[test]
fn constructor_sets_owner_and_bond_token() {
    let s = setup();
    assert_eq!(s.registry.get_owner(), Some(s.owner.clone()));
    assert_eq!(s.registry.bond_token(), s.usdc.address);
}

#[test]
fn register_issuer_takes_bond() {
    let s = setup();
    register(&s, 5_000 * UNIT);

    // the issuer signed it
    assert_eq!(
        s.env.auths()[0],
        (
            s.issuer.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.registry.address.clone(),
                    Symbol::new(&s.env, "register_issuer"),
                    (
                        &s.issuer,
                        &s.tbill,
                        String::from_str(&s.env, "Test T-Bill Fund"),
                        &s.queue,
                        demo_params(),
                        5_000 * UNIT,
                    )
                        .into_val(&s.env),
                )),
                sub_invocations: std::vec![AuthorizedInvocation {
                    function: AuthorizedFunction::Contract((
                        s.usdc.address.clone(),
                        Symbol::new(&s.env, "transfer"),
                        (&s.issuer, &s.registry.address, 5_000 * UNIT).into_val(&s.env),
                    )),
                    sub_invocations: std::vec![],
                }],
            }
        )
    );

    assert_eq!(s.usdc.balance(&s.registry.address), 5_000 * UNIT);
    assert_eq!(s.registry.bond_balance(&s.tbill), 5_000 * UNIT);
    assert_eq!(s.registry.risk_params(&s.tbill), demo_params());
    let info = s.registry.issuer_info(&s.tbill);
    assert_eq!(info.issuer, s.issuer);
    assert_eq!(info.redemption_queue, s.queue);
    assert!(info.active);
    assert!(s.registry.bond_ok(&s.tbill));
}

#[test]
fn register_rejects_non_issuer() {
    let s = setup();
    let stranger = Address::generate(&s.env);
    let res = s.registry.try_register_issuer(
        &stranger,
        &s.tbill,
        &String::from_str(&s.env, "Fake"),
        &s.queue,
        &demo_params(),
        &(5_000 * UNIT),
    );
    assert_eq!(res, Err(Ok(RegistryError::NotAssetIssuer)));
}

#[test]
fn register_rejects_small_bond_bad_params_and_duplicates() {
    let s = setup();
    let name = String::from_str(&s.env, "Fund");

    let res = s.registry.try_register_issuer(
        &s.issuer,
        &s.tbill,
        &name,
        &s.queue,
        &demo_params(),
        &(4_999 * UNIT),
    );
    assert_eq!(res, Err(Ok(RegistryError::BondBelowMinimum)));

    let mut bad = demo_params();
    bad.max_ltv_bps = 8_000; // must be below the threshold
    let res =
        s.registry
            .try_register_issuer(&s.issuer, &s.tbill, &name, &s.queue, &bad, &(5_000 * UNIT));
    assert_eq!(res, Err(Ok(RegistryError::InvalidParams)));

    register(&s, 5_000 * UNIT);
    let res = s.registry.try_register_issuer(
        &s.issuer,
        &s.tbill,
        &name,
        &s.queue,
        &demo_params(),
        &(5_000 * UNIT),
    );
    assert_eq!(res, Err(Ok(RegistryError::AlreadyRegistered)));
}

#[test]
fn issuer_can_only_make_params_safer() {
    let s = setup();
    register(&s, 5_000 * UNIT);

    // lower LTV and threshold, raise min bond: allowed
    let mut safer = demo_params();
    safer.max_ltv_bps = 6_000;
    safer.liq_threshold_bps = 7_500;
    safer.min_bond = 5_000 * UNIT;
    s.registry.set_risk_params(&s.tbill, &safer);
    assert_eq!(s.registry.risk_params(&s.tbill), safer);

    // raising LTV back needs the admin
    let res = s.registry.try_set_risk_params(&s.tbill, &demo_params());
    assert_eq!(res, Err(Ok(RegistryError::ParamIncreaseNeedsAdmin)));

    // lowering min_bond needs the admin
    let mut lower_bond = safer.clone();
    lower_bond.min_bond = 0;
    let res = s.registry.try_set_risk_params(&s.tbill, &lower_bond);
    assert_eq!(res, Err(Ok(RegistryError::ParamIncreaseNeedsAdmin)));

    // the admin may do both
    s.registry.admin_set_risk_params(&s.tbill, &demo_params());
    assert_eq!(s.registry.risk_params(&s.tbill), demo_params());
}

#[test]
fn issuer_may_only_lower_bonus_fee_and_settle_deadline() {
    let s = setup();
    register(&s, 5_000 * UNIT);

    let mut lower = demo_params();
    lower.max_bonus_bps = 400;
    lower.redemption_fee_bps = 25;
    lower.settle_deadline_secs = 120;
    s.registry.set_risk_params(&s.tbill, &lower);
    assert_eq!(s.registry.risk_params(&s.tbill), lower);

    let raises: [fn(&mut RiskParams); 3] = [
        |p| p.max_bonus_bps = 2_000,
        |p| p.redemption_fee_bps = 500,
        |p| p.settle_deadline_secs = 7 * 86_400,
    ];
    for raise in raises {
        let mut p = lower.clone();
        raise(&mut p);
        let res = s.registry.try_set_risk_params(&s.tbill, &p);
        assert_eq!(res, Err(Ok(RegistryError::ParamIncreaseNeedsAdmin)));
        s.registry.admin_set_risk_params(&s.tbill, &p); // the admin may
        s.registry.admin_set_risk_params(&s.tbill, &lower);
    }
    assert_eq!(s.registry.risk_params(&s.tbill), lower);
}

#[test]
fn issuer_cannot_slow_liquidations_or_raise_the_cap() {
    let s = setup();
    register(&s, 5_000 * UNIT);

    let mut safer = demo_params();
    safer.auction_window_secs = 60;
    safer.close_factor_bps = 10_000;
    safer.borrow_cap = 5_000 * UNIT;
    s.registry.set_risk_params(&s.tbill, &safer);

    let riskier: [fn(&mut RiskParams); 3] = [
        |p| p.auction_window_secs = 120,
        |p| p.close_factor_bps = 5_000,
        |p| p.borrow_cap = 10_000 * UNIT,
    ];
    for risk in riskier {
        let mut p = safer.clone();
        risk(&mut p);
        let res = s.registry.try_set_risk_params(&s.tbill, &p);
        assert_eq!(res, Err(Ok(RegistryError::ParamIncreaseNeedsAdmin)));
        s.registry.admin_set_risk_params(&s.tbill, &p);
        s.registry.admin_set_risk_params(&s.tbill, &safer);
    }

    let endless: [fn(&mut RiskParams); 2] = [
        |p| p.auction_window_secs = u64::MAX,
        |p| p.settle_deadline_secs = u64::MAX,
    ];
    for endless in endless {
        let mut p = safer.clone();
        endless(&mut p);
        let res = s.registry.try_admin_set_risk_params(&s.tbill, &p);
        assert_eq!(res, Err(Ok(RegistryError::InvalidParams)));
    }
}

#[test]
fn threshold_and_bonus_must_leave_liquidations_solvent() {
    let s = setup();
    register(&s, 5_000 * UNIT);

    let mut p = demo_params();
    p.liq_threshold_bps = 9_500;
    p.max_bonus_bps = 2_000;
    assert_eq!(
        s.registry.try_admin_set_risk_params(&s.tbill, &p),
        Err(Ok(RegistryError::InvalidParams))
    );
    p.max_bonus_bps = 527; // 0.95 * 1.0527 > 1
    assert_eq!(
        s.registry.try_admin_set_risk_params(&s.tbill, &p),
        Err(Ok(RegistryError::InvalidParams))
    );
    p.max_bonus_bps = 526;
    s.registry.admin_set_risk_params(&s.tbill, &p);
}

#[test]
fn bond_top_up_and_withdraw_keeps_minimum() {
    let s = setup();
    register(&s, 5_000 * UNIT);

    s.registry.post_bond(&s.tbill, &(2_000 * UNIT));
    assert_eq!(s.registry.bond_balance(&s.tbill), 7_000 * UNIT);

    s.registry.withdraw_bond(&s.tbill, &(2_000 * UNIT));
    assert_eq!(s.registry.bond_balance(&s.tbill), 5_000 * UNIT);

    let res = s.registry.try_withdraw_bond(&s.tbill, &1);
    assert_eq!(res, Err(Ok(RegistryError::BondBelowMinimum)));
    assert_eq!(s.usdc.balance(&s.issuer), 15_000 * UNIT);
}

#[test]
fn withdraw_bond_refuses_when_inactive_or_queue_has_pending_claims() {
    let s = setup();
    register(&s, 7_000 * UNIT);

    s.registry.set_active(&s.tbill, &false);
    assert_eq!(
        s.registry.try_withdraw_bond(&s.tbill, &(1_000 * UNIT)),
        Err(Ok(RegistryError::IssuerInactive))
    );
    s.registry.post_bond(&s.tbill, &(1_000 * UNIT));
    s.registry.set_active(&s.tbill, &true);

    let busy = MockQueueClient::new(&s.env, &s.env.register(MockQueue, ()));
    s.registry.set_redemption_queue(&s.tbill, &busy.address);
    busy.set_pending(&Vec::from_array(&s.env, [1u64]));
    assert_eq!(
        s.registry.try_withdraw_bond(&s.tbill, &(1_000 * UNIT)),
        Err(Ok(RegistryError::QueuePending))
    );

    busy.set_pending(&Vec::new(&s.env));
    s.registry.withdraw_bond(&s.tbill, &(3_000 * UNIT));
    assert_eq!(s.registry.bond_balance(&s.tbill), 5_000 * UNIT);
}

#[test]
fn withdraw_bond_waits_for_the_clawback_to_be_reconciled() {
    let s = setup();
    register(&s, 7_000 * UNIT);
    let market = MockMarketClient::new(&s.env, &s.env.register(MockMarket, ()));
    s.registry.set_market(&s.tbill, &market.address);

    market.set_shortfall(&1);
    assert_eq!(
        s.registry.try_withdraw_bond(&s.tbill, &UNIT),
        Err(Ok(RegistryError::ClawbackPending))
    );
    market.set_shortfall(&0);
    s.registry.withdraw_bond(&s.tbill, &UNIT);
}

#[test]
fn only_market_or_queue_can_draw_bond_and_only_to_the_market() {
    let s = setup();
    register(&s, 5_000 * UNIT);
    let market = Address::generate(&s.env);
    let stranger = Address::generate(&s.env);

    let res = s
        .registry
        .try_draw_bond(&market, &s.tbill, &(100 * UNIT), &market);
    assert_eq!(res, Err(Ok(RegistryError::NotMarket))); // market not wired yet

    s.registry.set_market(&s.tbill, &market);
    assert_eq!(
        s.registry
            .draw_bond(&market, &s.tbill, &(1_000 * UNIT), &market),
        1_000 * UNIT
    );
    assert_eq!(s.usdc.balance(&market), 1_000 * UNIT);
    assert!(!s.registry.bond_ok(&s.tbill)); // 4_000 < min 5_000

    // the money only ever goes to the market
    let res = s
        .registry
        .try_draw_bond(&market, &s.tbill, &UNIT, &stranger);
    assert_eq!(res, Err(Ok(RegistryError::RecipientNotMarket)));
    let res = s
        .registry
        .try_draw_bond(&s.queue, &s.tbill, &UNIT, &s.queue);
    assert_eq!(res, Err(Ok(RegistryError::RecipientNotMarket)));

    // the queue may draw too, and a draw is capped at what is left
    assert_eq!(
        s.registry
            .draw_bond(&s.queue, &s.tbill, &(9_000 * UNIT), &market),
        4_000 * UNIT
    );
    assert_eq!(s.registry.bond_balance(&s.tbill), 0);
    assert_eq!(s.registry.draw_bond(&market, &s.tbill, &UNIT, &market), 0);

    let res = s
        .registry
        .try_draw_bond(&stranger, &s.tbill, &UNIT, &market);
    assert_eq!(res, Err(Ok(RegistryError::NotMarket)));
}

#[test]
fn issuer_cannot_redirect_the_queue_or_drain_the_bond() {
    let s = setup();
    register(&s, 5_000 * UNIT);
    s.registry.set_market(&s.tbill, &Address::generate(&s.env));

    // only the issuer signs from here on
    s.env.set_auths(&[]);
    s.env.mock_auths(&[MockAuth {
        address: &s.issuer,
        invoke: &MockAuthInvoke {
            contract: &s.registry.address,
            fn_name: "set_redemption_queue",
            args: (&s.tbill, &s.issuer).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);
    assert!(
        s.registry
            .try_set_redemption_queue(&s.tbill, &s.issuer)
            .is_err()
    );
    assert_eq!(s.registry.issuer_info(&s.tbill).redemption_queue, s.queue);

    s.env.mock_auths(&[MockAuth {
        address: &s.issuer,
        invoke: &MockAuthInvoke {
            contract: &s.registry.address,
            fn_name: "draw_bond",
            args: (&s.issuer, &s.tbill, 5_000 * UNIT, &s.issuer).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);
    let res = s
        .registry
        .try_draw_bond(&s.issuer, &s.tbill, &(5_000 * UNIT), &s.issuer);
    assert_eq!(res, Err(Ok(RegistryError::NotMarket)));
    assert_eq!(s.registry.bond_balance(&s.tbill), 5_000 * UNIT);
}

#[test]
fn register_needs_the_admin_wired_queue() {
    let s = setup();
    let res = s.registry.try_register_issuer(
        &s.issuer,
        &s.tbill,
        &String::from_str(&s.env, "Fund"),
        &s.issuer, // its own account instead of the queue
        &demo_params(),
        &(5_000 * UNIT),
    );
    assert_eq!(res, Err(Ok(RegistryError::QueueNotApproved)));
}

#[test]
fn admin_can_move_the_queue_after_registration() {
    let s = setup();
    register(&s, 5_000 * UNIT);
    let new_queue = Address::generate(&s.env);
    s.registry.set_redemption_queue(&s.tbill, &new_queue);
    assert_eq!(
        s.registry.redemption_queue(&s.tbill),
        Some(new_queue.clone())
    );
    assert_eq!(s.registry.issuer_info(&s.tbill).redemption_queue, new_queue);
}

#[test]
fn queue_cannot_move_while_it_has_pending_claims() {
    let s = setup();
    register(&s, 5_000 * UNIT);
    let busy = MockQueueClient::new(&s.env, &s.env.register(MockQueue, ()));
    s.registry.set_redemption_queue(&s.tbill, &busy.address);
    busy.set_pending(&Vec::from_array(&s.env, [1u64]));

    let next = Address::generate(&s.env);
    assert_eq!(
        s.registry.try_set_redemption_queue(&s.tbill, &next),
        Err(Ok(RegistryError::QueuePending))
    );
    s.registry.set_redemption_queue(&s.tbill, &busy.address); // same queue: fine

    busy.set_pending(&Vec::new(&s.env));
    s.registry.set_redemption_queue(&s.tbill, &next);
    assert_eq!(s.registry.redemption_queue(&s.tbill), Some(next));
}

#[test]
fn market_cannot_move_while_queue_has_pending_claims() {
    let s = setup();
    register(&s, 5_000 * UNIT);
    let old_market = Address::generate(&s.env);
    let new_market = Address::generate(&s.env);
    s.registry.set_market(&s.tbill, &old_market);

    let busy = MockQueueClient::new(&s.env, &s.env.register(MockQueue, ()));
    s.registry.set_redemption_queue(&s.tbill, &busy.address);
    busy.set_pending(&Vec::from_array(&s.env, [1u64]));

    assert_eq!(
        s.registry.try_set_market(&s.tbill, &new_market),
        Err(Ok(RegistryError::QueuePending.into()))
    );
    s.registry.set_market(&s.tbill, &old_market); // same market: fine

    busy.set_pending(&Vec::new(&s.env));
    s.registry.set_market(&s.tbill, &new_market);
    assert_eq!(s.registry.market(&s.tbill), Some(new_market));
}

#[test]
fn market_cannot_move_while_it_has_open_loans() {
    let s = setup();
    register(&s, 5_000 * UNIT);
    let old = MockMarketClient::new(&s.env, &s.env.register(MockMarket, ()));
    let new = Address::generate(&s.env);
    s.registry.set_market(&s.tbill, &old.address);
    assert!(s.registry.bond_covers(&s.tbill, &old.address));
    assert!(!s.registry.bond_covers(&s.tbill, &new));

    old.set_debt(&1);
    assert_eq!(
        s.registry.try_set_market(&s.tbill, &new),
        Err(Ok(RegistryError::MarketHasDebt.into()))
    );
    s.registry.set_market(&s.tbill, &old.address); // same market: fine

    old.set_debt(&0);
    s.registry.set_market(&s.tbill, &new);
    assert!(!s.registry.bond_covers(&s.tbill, &old.address));
    assert!(s.registry.bond_covers(&s.tbill, &new));
}

#[test]
fn liquidators_and_kill_switch() {
    let s = setup();
    register(&s, 5_000 * UNIT);
    let liq = Address::generate(&s.env);

    assert!(!s.registry.is_liquidator(&s.tbill, &liq));
    s.registry.set_liquidator(&s.tbill, &liq, &true);
    assert!(s.registry.is_liquidator(&s.tbill, &liq));
    s.registry.set_liquidator(&s.tbill, &liq, &false);
    assert!(!s.registry.is_liquidator(&s.tbill, &liq));

    s.registry.set_active(&s.tbill, &false);
    assert!(!s.registry.bond_ok(&s.tbill));
    s.registry.set_active(&s.tbill, &true);
    assert!(s.registry.bond_ok(&s.tbill));
}

#[test]
fn admin_rotates_the_issuer_to_the_new_sac_admin() {
    let s = setup();
    register(&s, 7_000 * UNIT);
    let new_issuer = Address::generate(&s.env);
    assert_eq!(
        s.registry.try_rotate_issuer(&s.tbill, &new_issuer),
        Err(Ok(RegistryError::NotAssetIssuer))
    );

    StellarAssetClient::new(&s.env, &s.tbill).set_admin(&new_issuer);
    s.registry.rotate_issuer(&s.tbill, &new_issuer);
    assert_eq!(s.env.auths()[0].0, s.owner);
    assert_eq!(s.registry.issuer_info(&s.tbill).issuer, new_issuer);
    assert_eq!(s.registry.bond_balance(&s.tbill), 7_000 * UNIT);

    s.registry
        .set_liquidator(&s.tbill, &Address::generate(&s.env), &true);
    assert_eq!(s.env.auths()[0].0, new_issuer);
}

#[test]
fn unknown_asset_is_not_ok() {
    let s = setup();
    assert!(!s.registry.bond_ok(&s.tbill));
    let res = s.registry.try_risk_params(&s.tbill);
    assert_eq!(res, Err(Ok(RegistryError::NotRegistered.into())));
}

#[test]
#[should_panic]
fn set_market_needs_owner() {
    let s = setup();
    s.env.set_auths(&[]); // turn off mock auths: nobody signs
    s.registry.set_market(&s.tbill, &Address::generate(&s.env));
}
