#![no_std]
//! Moku redemption queue: the fallback buyer when no approved liquidator
//! bids in an auction.
//!
//! credit-market sends the unsold tTBILL here and opens a claim. The issuer
//! buys it back in tUSDC at NAV minus the redemption fee (`settle`), and the
//! redeemed tTBILL is burned (on a classic asset that is the same as paying
//! it back to the issuer account, so the fund shares are cancelled). If the
//! issuer does not settle before `settle_deadline_secs`, anyone can call
//! `force_settle` and the issuer bond pays instead, so suppliers never wait
//! on the issuer forever. Either way the market is told through
//! `on_redemption_settled` and repays the borrower's debt from the tUSDC.

mod events;
mod storage;
pub mod types;

use moku_types::{
    Asset, BPS, MarketCallbackClient, OracleClient, PRICE_SCALE, QueueError, RegistryClient,
    math::mul_div_floor,
};
use soroban_sdk::{Address, Env, Vec, contract, contractimpl, token::TokenClient};
use stellar_access::ownable::{self as ownable, Ownable};
use stellar_macros::only_owner;

use crate::events::{Enqueued, MarketAllowed, Settled};
use crate::types::{Claim, ClaimStatus, QueueConfig};

/// tUSDC paid for `amount` tTBILL at `nav` (USD, 14 dp) minus `fee_bps`,
/// rounded down. tUSDC is treated as 1 USD here: redemption is at NAV.
pub fn quote_at(amount: i128, nav: i128, fee_bps: u32) -> i128 {
    let gross = mul_div_floor(amount, nav, PRICE_SCALE);
    mul_div_floor(gross, BPS - fee_bps as i128, BPS)
}

#[contract]
pub struct RedemptionQueue;

#[contractimpl]
impl RedemptionQueue {
    /// `pay_token` is the tUSDC SAC the issuer pays in.
    pub fn __constructor(
        e: &Env,
        owner: Address,
        registry: Address,
        oracle: Address,
        pay_token: Address,
    ) {
        ownable::set_owner(e, &owner);
        storage::set_config(
            e,
            &QueueConfig {
                registry,
                oracle,
                pay_token,
            },
        );
    }

    // ------------------------------------------------------------ admin

    /// Which credit-markets may open claims.
    #[only_owner]
    pub fn set_market(e: &Env, market: Address, allowed: bool) {
        storage::bump_instance(e);
        storage::set_allowed_market(e, &market, allowed);
        MarketAllowed { market, allowed }.publish(e);
    }

    // ------------------------------------------------------------ market

    /// Opens a claim for `amount` tTBILL that `market` has already sent to
    /// this contract. Returns the claim id (ids start at 1).
    pub fn enqueue(
        e: &Env,
        market: Address,
        borrower: Address,
        asset: Address,
        amount: i128,
    ) -> Result<u64, QueueError> {
        market.require_auth();
        storage::bump_instance(e);
        if !storage::is_allowed_market(e, &market) {
            return Err(QueueError::NotMarket);
        }
        if amount <= 0 {
            return Err(QueueError::InvalidAmount);
        }

        let cfg = storage::config(e);
        let id = storage::next_id(e);
        let claim = Claim {
            id,
            market: market.clone(),
            borrower: borrower.clone(),
            asset: asset.clone(),
            amount,
            created: e.ledger().timestamp(),
            status: ClaimStatus::Pending,
            paid: 0,
            forced: false,
            enqueue_nav: Self::fresh_nav(e, &cfg, &asset).unwrap_or(0),
        };
        storage::set_claim(e, &claim);
        let mut ids = storage::pending(e, &asset);
        ids.push_back(id);
        storage::set_pending(e, &asset, &ids);

        Enqueued {
            claim_id: id,
            market,
            borrower,
            amount,
        }
        .publish(e);
        Ok(id)
    }

    // ------------------------------------------------------------ issuer / anyone

    /// tUSDC the issuer would pay for this claim now:
    /// `amount * NAV * (10_000 - redemption_fee_bps) / 10_000`.
    pub fn quote(e: &Env, claim_id: u64) -> Result<i128, QueueError> {
        let c = Self::load(e, claim_id)?;
        let cfg = storage::config(e);
        let nav = Self::fresh_nav(e, &cfg, &c.asset).ok_or(QueueError::NavUnavailable)?;
        let fee = RegistryClient::new(e, &cfg.registry)
            .risk_params(&c.asset)
            .redemption_fee_bps;
        Ok(quote_at(c.amount, nav, fee))
    }

    /// The issuer buys the collateral back: pays the quote in tUSDC to the
    /// market, and the redeemed tTBILL is burned. Returns what was paid.
    pub fn settle(e: &Env, claim_id: u64) -> Result<i128, QueueError> {
        storage::bump_instance(e);
        let mut c = Self::load_pending(e, claim_id)?;
        let cfg = storage::config(e);
        let registry = RegistryClient::new(e, &cfg.registry);
        let issuer = registry.issuer_info(&c.asset).issuer;
        issuer.require_auth();

        let nav = Self::fresh_nav(e, &cfg, &c.asset).ok_or(QueueError::NavUnavailable)?;
        let paid = quote_at(
            c.amount,
            nav,
            registry.risk_params(&c.asset).redemption_fee_bps,
        );

        if paid > 0 {
            TokenClient::new(e, &cfg.pay_token).transfer(&issuer, &c.market, &paid);
        }
        Self::burn_collateral(e, &c);
        Self::finish(e, &mut c, paid, nav, false);
        Ok(paid)
    }

    /// After the settle deadline anyone can make the issuer bond pay the
    /// quote instead. If the NAV went stale meanwhile, the NAV from when the
    /// claim was opened is used. The bond may pay less than the quote if it
    /// is short; the market then books the rest as a shortfall.
    pub fn force_settle(e: &Env, claim_id: u64) -> Result<i128, QueueError> {
        storage::bump_instance(e);
        let mut c = Self::load_pending(e, claim_id)?;
        let cfg = storage::config(e);
        let registry = RegistryClient::new(e, &cfg.registry);
        let params = registry.risk_params(&c.asset);
        if e.ledger().timestamp() < c.created + params.settle_deadline_secs {
            return Err(QueueError::DeadlineNotReached);
        }

        let nav = match Self::fresh_nav(e, &cfg, &c.asset) {
            Some(nav) => nav,
            None if c.enqueue_nav > 0 => c.enqueue_nav,
            None => return Err(QueueError::NavUnavailable),
        };
        let quote = quote_at(c.amount, nav, params.redemption_fee_bps);
        let queue = e.current_contract_address();
        // the queue is the calling contract, so its auth for draw_bond is implicit
        let paid = registry.draw_bond(&queue, &c.asset, &quote, &c.market);

        // the issuer paid through its bond, so the shares are redeemed too
        Self::burn_collateral(e, &c);
        Self::finish(e, &mut c, paid, nav, true);
        Ok(paid)
    }

    // ------------------------------------------------------------ views

    pub fn claim(e: &Env, claim_id: u64) -> Result<Claim, QueueError> {
        Self::load(e, claim_id)
    }

    /// Pending claim ids for one tTBILL asset, oldest first.
    pub fn pending(e: &Env, asset: Address) -> Vec<u64> {
        storage::pending(e, &asset)
    }

    pub fn is_market(e: &Env, market: Address) -> bool {
        storage::is_allowed_market(e, &market)
    }

    pub fn config(e: &Env) -> QueueConfig {
        storage::config(e)
    }
}

// ---------------------------------------------------------------- internal helpers

impl RedemptionQueue {
    fn load(e: &Env, claim_id: u64) -> Result<Claim, QueueError> {
        if storage::has_claim(e, claim_id) {
            Ok(storage::claim(e, claim_id))
        } else {
            Err(QueueError::UnknownClaim)
        }
    }

    fn load_pending(e: &Env, claim_id: u64) -> Result<Claim, QueueError> {
        let c = Self::load(e, claim_id)?;
        if c.status != ClaimStatus::Pending {
            return Err(QueueError::AlreadySettled);
        }
        Ok(c)
    }

    /// Issuer NAV in USD (14 dp), at most 96 h old; `None` if there is none.
    fn fresh_nav(e: &Env, cfg: &QueueConfig, asset: &Address) -> Option<i128> {
        match OracleClient::new(e, &cfg.oracle).try_nav(&Asset::Stellar(asset.clone())) {
            Ok(Ok(p)) if p.price > 0 => Some(p.price),
            _ => None,
        }
    }

    /// Burns the claim's tTBILL held by the queue (= redeemed with the issuer).
    fn burn_collateral(e: &Env, c: &Claim) {
        TokenClient::new(e, &c.asset).burn(&e.current_contract_address(), &c.amount);
    }

    /// Marks the claim settled, drops it from the pending list and tells
    /// the market, which repays the borrower's debt from `paid`.
    fn finish(e: &Env, c: &mut Claim, paid: i128, nav: i128, forced: bool) {
        c.status = ClaimStatus::Settled;
        c.paid = paid;
        c.forced = forced;
        storage::set_claim(e, c);

        let mut ids = storage::pending(e, &c.asset);
        if let Some(i) = ids.first_index_of(c.id) {
            ids.remove(i);
            storage::set_pending(e, &c.asset, &ids);
        }

        Settled {
            claim_id: c.id,
            paid,
            nav,
            forced,
        }
        .publish(e);
        MarketCallbackClient::new(e, &c.market).on_redemption_settled(&c.id, &paid);
    }
}

/// Exposes get_owner, transfer_ownership, accept_ownership, renounce_ownership.
#[contractimpl(contracttrait)]
impl Ownable for RedemptionQueue {}

#[cfg(test)]
mod test;
