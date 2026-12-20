#![no_std]
//! Moku redemption queue: the fallback buyer when no approved liquidator
//! bids in an auction.
//!
//! credit-market sends the unsold tTBILL here and opens a claim. The issuer
//! buys it back in tUSDC at NAV minus the redemption fee (`settle`), and the
//! redeemed tTBILL is burned (on a classic asset that is the same as paying
//! it back to the issuer account, so the fund shares are cancelled). If the
//! issuer does not settle before `settle_deadline_secs`, anyone can call
//! `force_settle` and the issuer bond pays instead; if the bond can't pay for
//! all of the collateral, the rest of the claim stays open. Either way the market is told through
//! `on_redemption_settled` and repays the borrower's debt from the tUSDC.

mod events;
mod storage;
pub mod types;

use moku_types::{
    Asset, BPS, MarketCallbackClient, OracleClient, PRICE_SCALE, QueueError, RegistryClient,
    math::mul_div_ceil,
};
use soroban_sdk::{Address, Env, Vec, contract, contractimpl, token::TokenClient};
use stellar_access::ownable::{self as ownable, Ownable};
use stellar_macros::only_owner;

use crate::events::{Enqueued, MarketAllowed, Settled};
use crate::types::{Claim, ClaimStatus, QueueConfig};

/// tUSDC paid for `amount` tTBILL at `nav` (USD, 14 dp) minus `fee_bps`,
/// rounded down. tUSDC is treated as 1 USD here: redemption is at NAV.
pub fn quote_at(amount: i128, nav: i128, fee_bps: u32) -> i128 {
    try_quote_at(amount, nav, fee_bps).expect("quote overflow")
}

fn try_quote_at(amount: i128, nav: i128, fee_bps: u32) -> Option<i128> {
    let gross = amount.checked_mul(nav)? / PRICE_SCALE;
    let factor = BPS - fee_bps as i128;
    Some((gross / BPS) * factor + (gross % BPS) * factor / BPS)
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
        storage::bump_instance(e);
    }

    /// Which credit-markets may open claims.
    #[only_owner]
    pub fn set_market(e: &Env, market: Address, allowed: bool) {
        storage::bump_instance(e);
        storage::set_allowed_market(e, &market, allowed);
        MarketAllowed { market, allowed }.publish(e);
    }

    /// Opens a claim for `amount` tTBILL that `market` has already sent to
    /// this contract, backing `debt` tUSDC. Returns the claim id (ids start at 1).
    pub fn enqueue(
        e: &Env,
        market: Address,
        borrower: Address,
        asset: Address,
        amount: i128,
        debt: i128,
    ) -> Result<u64, QueueError> {
        market.require_auth();
        storage::bump_instance(e);
        if !storage::is_allowed_market(e, &market) {
            return Err(QueueError::NotMarket);
        }
        if amount <= 0 || debt < 0 {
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
            remaining: amount,
            debt,
            created: e.ledger().timestamp(),
            status: ClaimStatus::Pending,
            paid: 0,
            forced: false,
            enqueue_nav: Self::fresh_nav(e, &cfg, &asset)
                .or_else(|| Self::safe_price(e, &cfg, &asset))
                .filter(|&n| try_quote_at(amount, n, 0).is_some())
                .unwrap_or(0),
        };
        storage::set_claim(e, &claim);
        let mut ids = storage::pending(e, &asset);
        ids.push_back(id);
        storage::set_pending(e, &asset, &ids);
        storage::set_pending_debt(e, &asset, storage::pending_debt(e, &asset) + debt);

        Enqueued {
            claim_id: id,
            market,
            borrower,
            amount,
        }
        .publish(e);
        Ok(id)
    }

    /// tUSDC the issuer would pay for this claim now:
    /// `remaining * NAV * (10_000 - redemption_fee_bps) / 10_000`.
    pub fn quote(e: &Env, claim_id: u64) -> Result<i128, QueueError> {
        let c = Self::load(e, claim_id)?;
        let (_, quote) = Self::quote_now(e, &storage::config(e), &c)?;
        Ok(quote)
    }

    /// The issuer buys the collateral back: pays the quote in tUSDC to the
    /// market, and the redeemed tTBILL is burned. Returns what was paid.
    pub fn settle(e: &Env, claim_id: u64) -> Result<i128, QueueError> {
        storage::bump_instance(e);
        let mut c = Self::load_pending(e, claim_id)?;
        let cfg = storage::config(e);
        let issuer = RegistryClient::new(e, &cfg.registry)
            .issuer_info(&c.asset)
            .issuer;
        issuer.require_auth();

        let (nav, paid) = Self::quote_now(e, &cfg, &c)?;

        if paid > 0 {
            TokenClient::new(e, &cfg.pay_token).transfer(&issuer, &c.market, &paid);
        }
        TokenClient::new(e, &c.asset).burn(&e.current_contract_address(), &c.remaining);
        c.remaining = 0;
        Self::finish(e, &mut c, paid, nav, false);
        Ok(paid)
    }

    /// After `settle_deadline_secs`, anyone can settle the claim from the issuer
    /// bond (falling back to `enqueue_nav` if live NAV is unavailable). A bond
    /// below the quote buys only its share of the collateral; the rest stays
    /// pending. Fails with `BondEmpty` when the bond can't pay anything.
    /// While other claims have unpaid debt, the bond pays this claim's debt but
    /// not the borrower's surplus (`OtherClaimsFirst`).
    pub fn force_settle(e: &Env, claim_id: u64) -> Result<i128, QueueError> {
        storage::bump_instance(e);
        let mut c = Self::load_pending(e, claim_id)?;
        let cfg = storage::config(e);
        let registry = RegistryClient::new(e, &cfg.registry);
        let params = registry.risk_params(&c.asset);
        if e.ledger().timestamp() < c.created + params.settle_deadline_secs {
            return Err(QueueError::DeadlineNotReached);
        }

        let fee = params.redemption_fee_bps;
        let (nav, quote) = Self::fresh_nav(e, &cfg, &c.asset)
            .and_then(|n| Some((n, try_quote_at(c.remaining, n, fee)?)))
            .or_else(|| {
                (c.enqueue_nav > 0)
                    .then_some(c.enqueue_nav)
                    .and_then(|n| Some((n, try_quote_at(c.remaining, n, fee)?)))
            })
            .ok_or(QueueError::NavUnavailable)?;
        let queue = e.current_contract_address();
        let others_wait = storage::pending_debt(e, &c.asset) > c.debt;
        let due = if others_wait {
            quote.min(c.debt)
        } else {
            quote
        };
        if due == 0 && quote > 0 {
            return Err(QueueError::OtherClaimsFirst);
        }
        let paid = registry.draw_bond(&queue, &c.asset, &due, &c.market);

        let bought = if paid == quote {
            c.remaining
        } else if paid > 0 {
            mul_div_ceil(c.remaining, paid, quote)
        } else {
            return Err(QueueError::BondEmpty);
        };
        c.remaining -= bought;

        // Best-effort burn: SAC freeze/clawback on the queue must not block bond payout.
        let _ = TokenClient::new(e, &c.asset).try_burn(&queue, &bought);
        Self::finish(e, &mut c, paid, nav, true);
        Ok(paid)
    }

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

impl RedemptionQueue {
    fn load(e: &Env, claim_id: u64) -> Result<Claim, QueueError> {
        storage::claim(e, claim_id).ok_or(QueueError::UnknownClaim)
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

    fn safe_price(e: &Env, cfg: &QueueConfig, asset: &Address) -> Option<i128> {
        match OracleClient::new(e, &cfg.oracle).try_safe_price(&Asset::Stellar(asset.clone())) {
            Ok(Ok(p)) if p.price > 0 => Some(p.price),
            _ => None,
        }
    }

    /// (NAV, tUSDC the issuer owes for the claim right now).
    fn quote_now(e: &Env, cfg: &QueueConfig, c: &Claim) -> Result<(i128, i128), QueueError> {
        let nav = Self::fresh_nav(e, cfg, &c.asset).ok_or(QueueError::NavUnavailable)?;
        let fee = RegistryClient::new(e, &cfg.registry)
            .risk_params(&c.asset)
            .redemption_fee_bps;
        let quote = try_quote_at(c.remaining, nav, fee).ok_or(QueueError::NavUnavailable)?;
        Ok((nav, quote))
    }

    /// Records the payment and tells the market, which repays the borrower's
    /// debt from `paid`. Closes the claim once no collateral is left.
    fn finish(e: &Env, c: &mut Claim, paid: i128, nav: i128, forced: bool) {
        c.paid += paid;
        c.forced |= forced;
        // the market writes off or covers whatever debt is left on the last payment
        let cleared = if c.remaining == 0 {
            c.debt
        } else {
            paid.min(c.debt)
        };
        c.debt -= cleared;
        storage::set_pending_debt(e, &c.asset, storage::pending_debt(e, &c.asset) - cleared);
        if c.remaining == 0 {
            c.status = ClaimStatus::Settled;
            let mut ids = storage::pending(e, &c.asset);
            if let Some(i) = ids.first_index_of(c.id) {
                ids.remove(i);
                storage::set_pending(e, &c.asset, &ids);
            }
        }
        storage::set_claim(e, c);

        Settled {
            claim_id: c.id,
            paid,
            nav,
            forced,
            remaining: c.remaining,
        }
        .publish(e);
        MarketCallbackClient::new(e, &c.market).on_redemption_settled(&c.id, &paid, &c.remaining);
    }
}

#[contractimpl(contracttrait)]
impl Ownable for RedemptionQueue {}

#[cfg(test)]
mod test;
