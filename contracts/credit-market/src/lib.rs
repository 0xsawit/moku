#![no_std]
//! Moku credit market: an isolated lending vault.
//!
//! Suppliers lend tUSDC and receive mkUSDC shares; borrowers lock tTBILL (a
//! permissioned RWA token with freeze / clawback) and borrow tUSDC against it.
//! Risk params come live from issuer-registry, prices from guard-oracle.
//!
//! Unhealthy positions go to a Dutch auction where only issuer-approved
//! liquidators may buy; if nobody does, the collateral goes to the issuer's
//! redemption queue. If the issuer claws back collateral from a frozen
//! position, `reconcile` repays the debt from the issuer bond.

mod errors;
mod events;
mod guards;
mod health;
mod interest;
mod storage;
pub mod types;

pub use errors::MarketError;

use moku_types::{
    BPS, INDEX_SCALE, QueueClient, RegistryClient,
    math::{mul_div_ceil, mul_div_floor},
};
use soroban_sdk::{
    Address, Env, MuxedAddress, String, contract, contractimpl, panic_with_error,
    token::TokenClient,
};
use stellar_access::ownable::{self as ownable, Ownable};
use stellar_macros::only_owner;
use stellar_tokens::fungible::{
    Base, Compose, FungibleToken,
    burnable::emit_burn,
    total_supply::{self, FungibleTotalSupply, TotalSupply},
};

use crate::events::{
    Accrued, AuctionClosed, AuctionPaused, AuctionResumed, AuctionStarted, BadDebt, Bid, Borrow,
    ClawbackDetected, ClawbackReported, CollateralIn, CollateralOut, PositionFrozen,
    RedemptionSettled, Repay, SentToRedemption, Supply, SurplusClaimed, WithdrawSupply,
};
use crate::types::{
    Account, Auction, Config, MarketState, Position, PositionStatus, RateModel, Redemption,
};

/// Shares minted to the market itself on the first supply, so the share
/// price can't be inflated by donating to an empty vault (ERC-4626 trick).
const DEAD_SHARES: i128 = 1_000;

#[contract]
pub struct CreditMarket;

#[contractimpl]
impl CreditMarket {
    /// `collateral` = tTBILL SAC, `debt` = tUSDC SAC.
    pub fn __constructor(
        e: &Env,
        owner: Address,
        collateral: Address,
        debt: Address,
        oracle: Address,
        registry: Address,
        rate: RateModel,
    ) {
        ownable::set_owner(e, &owner);
        // The market is also the mkUSDC share token (like ERC-4626).
        Base::set_metadata(
            e,
            moku_types::TOKEN_DECIMALS,
            String::from_str(e, "Moku tUSDC Supply"),
            String::from_str(e, "mkUSDC"),
        );
        if let Err(err) = interest::validate(&rate) {
            panic_with_error!(e, err);
        }
        storage::set_config(
            e,
            &Config {
                collateral,
                debt,
                oracle,
                registry,
            },
        );
        storage::set_rate(e, &rate);
        storage::set_state(
            e,
            &MarketState {
                total_debt_shares: 0,
                borrow_index: INDEX_SCALE,
                cash: 0,
                reserves: 0,
                booked_collateral: 0,
                in_redemption: 0,
                last_accrual: e.ledger().timestamp(),
            },
        );
        storage::bump_instance(e);
    }

    #[only_owner]
    pub fn set_rate_model(e: &Env, rate: RateModel) {
        if let Err(err) = interest::validate(&rate) {
            panic_with_error!(e, err);
        }
        Self::accrue_now(e); // old rate up to now, new rate from now on
        storage::set_rate(e, &rate);
    }

    /// Blocks new supply and new borrows. Repay, withdrawals and collateral
    /// moves keep working.
    #[only_owner]
    pub fn set_paused(e: &Env, paused: bool) {
        storage::bump_instance(e);
        storage::set_paused(e, paused);
    }

    /// Sends protocol reserves (a share of interest) to `to`.
    #[only_owner]
    pub fn claim_reserves(e: &Env, to: Address, amount: i128) {
        let mut s = Self::accrue_now(e);
        if amount <= 0 || amount > s.reserves {
            panic_with_error!(e, MarketError::InvalidAmount);
        }
        if amount > s.cash {
            panic_with_error!(e, MarketError::InsufficientLiquidity);
        }
        s.reserves -= amount;
        s.cash -= amount;
        storage::set_state(e, &s);
        let cfg = storage::config(e);
        Self::debt_token(e, &cfg).transfer(&e.current_contract_address(), &to, &amount);
    }

    /// Lends `amount` tUSDC; mints mkUSDC shares to `from` and returns them.
    pub fn supply(e: &Env, from: Address, amount: i128) -> Result<i128, MarketError> {
        from.require_auth();
        if storage::paused(e) {
            return Err(MarketError::Paused);
        }
        if amount <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        let mut s = Self::accrue_now(e);

        let supply = total_supply::total_supply(e);
        let shares = if supply == 0 {
            if amount <= DEAD_SHARES {
                return Err(MarketError::InvalidAmount);
            }
            total_supply::mint(e, &e.current_contract_address(), DEAD_SHARES);
            amount - DEAD_SHARES
        } else {
            let assets = interest::total_assets(&s);
            if assets <= 0 {
                return Err(MarketError::InvalidAmount);
            }
            mul_div_floor(amount, supply, assets) // round down: against the supplier
        };
        if shares <= 0 {
            return Err(MarketError::InvalidAmount);
        }

        let cfg = storage::config(e);
        Self::debt_token(e, &cfg).transfer(&from, e.current_contract_address(), &amount);
        s.cash += amount;
        storage::set_state(e, &s);
        total_supply::mint(e, &from, shares);

        Supply {
            from,
            amount,
            shares,
        }
        .publish(e);
        Ok(shares)
    }

    /// Burns `shares` mkUSDC of `to` and pays out their tUSDC value.
    /// Limited by idle cash (lent-out tUSDC comes back as borrowers repay).
    pub fn withdraw_supply(e: &Env, to: Address, shares: i128) -> Result<i128, MarketError> {
        to.require_auth();
        if shares <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        let mut s = Self::accrue_now(e);

        let supply = total_supply::total_supply(e);
        if supply == 0 {
            return Err(MarketError::InvalidAmount);
        }
        let amount = mul_div_floor(shares, interest::total_assets(&s), supply);
        if amount <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        if amount > interest::available_cash(&s) {
            return Err(MarketError::InsufficientLiquidity);
        }

        Base::update(e, Some(&to), None, shares);
        total_supply::decrease_total_supply(e, shares);
        emit_burn(e, &to, shares);

        s.cash -= amount;
        storage::set_state(e, &s);
        let cfg = storage::config(e);
        Self::debt_token(e, &cfg).transfer(&e.current_contract_address(), &to, &amount);

        WithdrawSupply { to, amount, shares }.publish(e);
        Ok(amount)
    }

    /// tUSDC per 1 mkUSDC, 1e12 scale. Grows as interest accrues.
    pub fn share_price(e: &Env) -> i128 {
        let supply = total_supply::total_supply(e);
        if supply == 0 {
            return INDEX_SCALE;
        }
        mul_div_floor(
            interest::total_assets(&Self::current_state(e)),
            INDEX_SCALE,
            supply,
        )
    }

    /// Locks `amount` tTBILL as collateral for `from`.
    pub fn deposit_collateral(e: &Env, from: Address, amount: i128) -> Result<(), MarketError> {
        from.require_auth();
        if amount <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        let mut s = Self::accrue_now(e);
        let cfg = storage::config(e);
        let mut pos = storage::position(e, &from);
        if pos.status == PositionStatus::Closed {
            // reopen a fully settled position; an issuer freeze stays
            pos = Position {
                frozen: pos.frozen,
                ..Position::empty()
            };
        }

        guards::not_frozen(e, &cfg, &from, &pos)?;
        guards::active(&pos)?;
        guards::bond_ok(e, &cfg)?;

        Self::collateral_token(e, &cfg).transfer(&from, e.current_contract_address(), &amount);
        pos.collateral += amount;
        s.booked_collateral += amount;
        storage::set_position(e, &from, &pos);
        storage::set_state(e, &s);

        CollateralIn {
            borrower: from,
            amount,
        }
        .publish(e);
        Ok(())
    }

    /// Takes collateral back. With open debt the health factor must stay >= 1.
    pub fn withdraw_collateral(e: &Env, to: Address, amount: i128) -> Result<(), MarketError> {
        to.require_auth();
        if amount <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        let mut s = Self::accrue_now(e);
        let cfg = storage::config(e);
        let mut pos = storage::position(e, &to);

        guards::not_frozen(e, &cfg, &to, &pos)?;
        guards::active(&pos)?;
        guards::no_shortfall(e, &cfg, &s)?;
        if amount > pos.collateral {
            return Err(MarketError::InvalidAmount);
        }

        let remaining = pos.collateral - amount;
        let debt = health::debt(&pos, &s);
        if debt > 0 {
            let params = guards::risk_params(e, &cfg);
            let price = guards::price(e, &cfg)?;
            if !health::is_healthy(remaining, price, params.liq_threshold_bps, debt) {
                return Err(MarketError::HealthFactorTooLow);
            }
        }

        pos.collateral = remaining;
        s.booked_collateral -= amount;
        storage::set_position(e, &to, &pos);
        storage::set_state(e, &s);
        Self::collateral_token(e, &cfg).transfer(&e.current_contract_address(), &to, &amount);

        CollateralOut {
            borrower: to,
            amount,
        }
        .publish(e);
        Ok(())
    }

    /// Borrows `amount` tUSDC against the borrower's collateral, up to the
    /// issuer's max LTV at the guard-oracle price.
    pub fn borrow(e: &Env, borrower: Address, amount: i128) -> Result<(), MarketError> {
        borrower.require_auth();
        if storage::paused(e) {
            return Err(MarketError::Paused);
        }
        if amount <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        let mut s = Self::accrue_now(e);
        let cfg = storage::config(e);
        let mut pos = storage::position(e, &borrower);

        guards::not_frozen(e, &cfg, &borrower, &pos)?;
        guards::active(&pos)?;
        guards::bond_ok(e, &cfg)?;
        let params = guards::risk_params(e, &cfg);
        let price = guards::price(e, &cfg)?;

        let value = health::collateral_value(pos.collateral, price);
        let debt_after = health::debt(&pos, &s).saturating_add(amount);
        if debt_after > health::borrow_limit(value, params.max_ltv_bps) {
            return Err(MarketError::ExceedsBorrowLimit);
        }
        if interest::total_debt(&s)
            .saturating_add(s.in_redemption)
            .saturating_add(amount)
            > params.borrow_cap
        {
            return Err(MarketError::BorrowCapReached);
        }
        if amount > interest::available_cash(&s) {
            return Err(MarketError::InsufficientLiquidity);
        }

        // more shares for the same amount when rounding: against the borrower
        let shares = mul_div_ceil(amount, INDEX_SCALE, s.borrow_index);
        pos.debt_shares += shares;
        s.total_debt_shares += shares;
        s.cash -= amount;
        storage::set_position(e, &borrower, &pos);
        storage::set_state(e, &s);
        Self::debt_token(e, &cfg).transfer(&e.current_contract_address(), &borrower, &amount);

        let debt_after = health::debt(&pos, &s);
        let hf_after = health::health_factor(value, params.liq_threshold_bps, debt_after);
        Borrow {
            borrower,
            amount,
            debt_after,
            hf_after,
        }
        .publish(e);
        Ok(())
    }

    /// Repays up to `amount` tUSDC of `on_behalf`'s debt (excess refunded); never blocked by pause or freeze.
    pub fn repay(
        e: &Env,
        from: Address,
        on_behalf: Address,
        amount: i128,
    ) -> Result<i128, MarketError> {
        from.require_auth();
        if amount <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        let mut s = Self::accrue_now(e);
        let mut pos = storage::position(e, &on_behalf);
        let debt = health::debt(&pos, &s);
        if debt == 0 {
            return Err(MarketError::NoDebt);
        }

        let cfg = storage::config(e);
        let repaid = amount.min(debt);
        Self::apply_repay(e, &cfg, &from, (amount, repaid), debt, &mut pos, &mut s)?;
        storage::set_position(e, &on_behalf, &pos);
        storage::set_state(e, &s);

        let debt_after = health::debt(&pos, &s);
        Repay {
            borrower: on_behalf,
            payer: from,
            amount: repaid,
            debt_after,
        }
        .publish(e);
        Ok(repaid)
    }

    /// Issuer freezes or unfreezes one borrower's position (e.g. a sanctions
    /// hit). A frozen position can't borrow, withdraw or be auctioned, but can
    /// always repay. Freezing ends a running auction. No unfreeze while a
    /// clawback waits for `reconcile`.
    pub fn set_position_frozen(
        e: &Env,
        borrower: Address,
        frozen: bool,
    ) -> Result<(), MarketError> {
        storage::bump_instance(e);
        let cfg = storage::config(e);
        guards::issuer_info(e, &cfg).issuer.require_auth();
        let mut pos = storage::position(e, &borrower);
        if !frozen {
            guards::no_shortfall(e, &cfg, &storage::state(e))?;
            pos.frozen_at = 0;
        } else if !pos.frozen {
            pos.frozen_at = e.ledger().timestamp();
        }
        if frozen {
            Self::cancel_auction(e, &borrower, &mut pos);
        }
        pos.frozen = frozen;
        storage::set_position(e, &borrower, &pos);
        PositionFrozen { borrower, frozen }.publish(e);
        Ok(())
    }

    /// Anyone may report that the issuer clawed back collateral; this starts the
    /// `force_reconcile` deadline. Returns the unreconciled tTBILL.
    pub fn report_clawback(e: &Env) -> i128 {
        storage::bump_instance(e);
        let shortfall = Self::clawback_shortfall(e);
        if shortfall == 0 {
            storage::clear_shortfall_since(e);
        } else if storage::shortfall_since(e).is_none() {
            storage::set_shortfall_since(e, e.ledger().timestamp());
            ClawbackReported { shortfall }.publish(e);
        }
        shortfall
    }

    /// Reconciles an issuer SAC clawback against a frozen `borrower` and covers proportional debt from the issuer bond.
    pub fn reconcile(e: &Env, borrower: Address) -> Result<i128, MarketError> {
        let cfg = storage::config(e);
        guards::issuer_info(e, &cfg).issuer.require_auth();
        let pos = storage::position(e, &borrower);
        if !guards::is_frozen(e, &cfg, &borrower, &pos) {
            return Err(MarketError::BorrowerNotFrozen);
        }
        Self::book_clawback(e, &cfg, borrower, pos)
    }

    /// `reconcile` by anyone, once `settle_deadline_secs` passed since
    /// `report_clawback`. Only for a position the issuer froze before the report.
    pub fn force_reconcile(e: &Env, borrower: Address) -> Result<i128, MarketError> {
        let cfg = storage::config(e);
        let since = storage::shortfall_since(e).ok_or(MarketError::NoShortfall)?;
        let deadline = since + guards::risk_params(e, &cfg).settle_deadline_secs;
        if e.ledger().timestamp() < deadline {
            return Err(MarketError::DeadlineNotReached);
        }
        let pos = storage::position(e, &borrower);
        if !pos.frozen || pos.frozen_at > since {
            return Err(MarketError::BorrowerNotFrozen);
        }
        Self::book_clawback(e, &cfg, borrower, pos)
    }

    /// Starts a Dutch auction for an unhealthy position (HF < 1).
    pub fn start_auction(
        e: &Env,
        keeper: Address,
        borrower: Address,
    ) -> Result<Auction, MarketError> {
        keeper.require_auth();
        let s = Self::accrue_now(e);
        let cfg = storage::config(e);
        let mut pos = storage::position(e, &borrower);
        if pos.status == PositionStatus::InAuction {
            return Err(MarketError::AuctionActive);
        }
        guards::active(&pos)?;
        guards::not_frozen_for_liquidation(e, &cfg, &pos)?;
        guards::no_shortfall(e, &cfg, &s)?;

        let debt = health::debt(&pos, &s);
        let params = guards::risk_params(e, &cfg);
        let price = guards::price(e, &cfg)?;
        if health::is_healthy(pos.collateral, price, params.liq_threshold_bps, debt) {
            return Err(MarketError::PositionHealthy);
        }

        let now = e.ledger().timestamp();
        let auction = Auction {
            start: now,
            end: now + params.auction_window_secs,
            max_repay: mul_div_floor(debt, params.close_factor_bps as i128, BPS).max(1),
            repaid: 0,
            paused: false,
        };
        pos.status = PositionStatus::InAuction;
        storage::set_position(e, &borrower, &pos);
        storage::set_auction(e, &borrower, &auction);

        AuctionStarted {
            borrower,
            keeper,
            debt,
            max_repay: auction.max_repay,
            end: auction.end,
        }
        .publish(e);
        Ok(auction)
    }

    /// Anyone may stop the clock while nobody can bid (no safe price, market
    /// frozen on the SAC, unreconciled clawback).
    pub fn pause_auction(e: &Env, borrower: Address) -> Result<(), MarketError> {
        storage::bump_instance(e);
        let cfg = storage::config(e);
        let mut a = storage::auction(e, &borrower).ok_or(MarketError::NoAuction)?;
        if a.paused {
            return Err(MarketError::AuctionPaused);
        }
        let pos = storage::position(e, &borrower);
        if guards::bidding_open(e, &cfg, &pos, &storage::state(e)).is_ok() {
            return Err(MarketError::BiddingOpen);
        }
        a.paused = true;
        storage::set_auction(e, &borrower, &a);
        AuctionPaused { borrower }.publish(e);
        Ok(())
    }

    /// Restarts a paused auction with a full window once bids are possible again.
    pub fn resume_auction(e: &Env, borrower: Address) -> Result<Auction, MarketError> {
        storage::bump_instance(e);
        let cfg = storage::config(e);
        let mut a = storage::auction(e, &borrower).ok_or(MarketError::NoAuction)?;
        if !a.paused {
            return Err(MarketError::AuctionActive);
        }
        let pos = storage::position(e, &borrower);
        guards::bidding_open(e, &cfg, &pos, &storage::state(e))?;
        a.start = e.ledger().timestamp();
        a.end = a.start + guards::risk_params(e, &cfg).auction_window_secs;
        a.paused = false;
        storage::set_auction(e, &borrower, &a);
        AuctionResumed {
            borrower,
            end: a.end,
        }
        .publish(e);
        Ok(a)
    }

    /// The bonus a bid gets right now, in bps.
    pub fn current_bonus_bps(e: &Env, borrower: Address) -> Result<u32, MarketError> {
        let a = storage::auction(e, &borrower).ok_or(MarketError::NoAuction)?;
        if a.paused {
            return Err(MarketError::AuctionPaused);
        }
        let params = guards::risk_params(e, &storage::config(e));
        Ok(health::bonus_bps(
            params.max_bonus_bps,
            a.start,
            a.end,
            e.ledger().timestamp(),
        ))
    }

    /// Approved liquidator repays up to `repay` tUSDC for collateral + Dutch auction bonus.
    pub fn bid(
        e: &Env,
        liquidator: Address,
        borrower: Address,
        repay: i128,
    ) -> Result<i128, MarketError> {
        liquidator.require_auth();
        if repay <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        let mut s = Self::accrue_now(e);
        let cfg = storage::config(e);
        let mut pos = storage::position(e, &borrower);
        let mut a = storage::auction(e, &borrower).ok_or(MarketError::NoAuction)?;

        guards::not_frozen_for_liquidation(e, &cfg, &pos)?;
        guards::no_shortfall(e, &cfg, &s)?;
        let registry = RegistryClient::new(e, &cfg.registry);
        if !registry.is_liquidator(&cfg.collateral, &liquidator) {
            return Err(MarketError::NotApprovedLiquidator);
        }
        // checked here for a clear error; the SAC would refuse the transfer (#11)
        if !guards::is_authorized(e, &cfg.collateral, &liquidator) {
            return Err(MarketError::LiquidatorNotAuthorized);
        }
        if a.paused {
            return Err(MarketError::AuctionPaused);
        }
        if repay > a.max_repay - a.repaid {
            return Err(MarketError::RepayExceedsCloseFactor);
        }

        let debt = health::debt(&pos, &s);
        let params = registry.risk_params(&cfg.collateral);
        let price = guards::liquidation_price(e, &cfg)?;
        if health::is_healthy(pos.collateral, price.safe, params.liq_threshold_bps, debt) {
            return Err(MarketError::PositionHealthy);
        }
        let bonus = health::bonus_bps(params.max_bonus_bps, a.start, a.end, e.ledger().timestamp());

        let requested = repay;
        let mut repay = repay.min(debt);
        let mut out = health::collateral_for_repay(repay, bonus, price.fair);
        if out > pos.collateral {
            // not enough collateral for repay + bonus: take all, pay less
            out = pos.collateral;
            repay = health::repay_for_collateral(out, bonus, price.fair).min(repay);
        }
        if repay <= 0 || out <= 0 {
            return Err(MarketError::InvalidAmount);
        }

        let debt_after = if out == pos.collateral {
            Self::collect_repay(e, &cfg, &liquidator, requested, repay);
            s.cash += repay;
            s.total_debt_shares -= pos.debt_shares;
            pos.debt_shares = 0;
            if debt > repay {
                Self::record_bad_debt(e, &mut s, &borrower, debt - repay);
            }
            0
        } else {
            Self::apply_repay(
                e,
                &cfg,
                &liquidator,
                (requested, repay),
                debt,
                &mut pos,
                &mut s,
            )?;
            health::debt(&pos, &s)
        };
        pos.collateral -= out;
        s.booked_collateral -= out;
        a.repaid += repay;
        let closed = pos.collateral == 0
            || a.repaid >= a.max_repay
            || health::is_healthy(
                pos.collateral,
                price.safe,
                params.liq_threshold_bps,
                debt_after,
            );
        if closed {
            pos.status = PositionStatus::Active;
            storage::remove_auction(e, &borrower);
        } else {
            storage::set_auction(e, &borrower, &a);
        }
        storage::set_position(e, &borrower, &pos);
        storage::set_state(e, &s);
        Self::collateral_token(e, &cfg).transfer(&e.current_contract_address(), &liquidator, &out);

        Bid {
            borrower: borrower.clone(),
            liquidator,
            repay,
            collateral_out: out,
            bonus_bps: bonus,
        }
        .publish(e);
        if closed {
            AuctionClosed {
                borrower,
                repaid_total: a.repaid,
            }
            .publish(e);
        }
        Ok(out)
    }

    /// Closes a recovered/emptied auction (returning 0), or after `end` sends remaining collateral to the redemption queue.
    pub fn expire_auction(e: &Env, borrower: Address) -> Result<u64, MarketError> {
        let mut s = Self::accrue_now(e);
        let cfg = storage::config(e);
        let mut pos = storage::position(e, &borrower);
        let a = storage::auction(e, &borrower).ok_or(MarketError::NoAuction)?;
        let ended = e.ledger().timestamp() >= a.end;

        let debt = health::debt(&pos, &s);
        let emptied = pos.collateral == 0;
        let recovered = !emptied
            && (debt == 0 || {
                let params = guards::risk_params(e, &cfg);
                match guards::price(e, &cfg) {
                    Ok(price) => {
                        health::is_healthy(pos.collateral, price, params.liq_threshold_bps, debt)
                    }
                    Err(err) => {
                        guards::not_frozen_for_liquidation(e, &cfg, &pos)?;
                        return Err(if ended {
                            err
                        } else {
                            MarketError::AuctionNotEnded
                        });
                    }
                }
            });
        if recovered || emptied {
            storage::remove_auction(e, &borrower);
            if debt > 0 && emptied {
                s.total_debt_shares -= pos.debt_shares;
                pos.debt_shares = 0;
                Self::record_bad_debt(e, &mut s, &borrower, debt);
                storage::set_state(e, &s);
            }
            pos.status = PositionStatus::Active;
            storage::set_position(e, &borrower, &pos);
            AuctionClosed {
                borrower,
                repaid_total: a.repaid,
            }
            .publish(e);
            return Ok(0);
        }

        guards::not_frozen_for_liquidation(e, &cfg, &pos)?;
        guards::no_shortfall(e, &cfg, &s)?;
        if a.paused {
            return Err(MarketError::AuctionPaused);
        }
        if !ended {
            return Err(MarketError::AuctionNotEnded);
        }
        storage::remove_auction(e, &borrower);

        // debt leaves the interest-bearing pool and waits for the queue
        let collateral = pos.collateral;
        s.total_debt_shares -= pos.debt_shares;
        s.in_redemption += debt;
        s.booked_collateral -= collateral;

        let market = e.current_contract_address();
        let queue = guards::issuer_info(e, &cfg).redemption_queue;
        Self::collateral_token(e, &cfg).transfer(&market, &queue, &collateral);
        let claim_id = QueueClient::new(e, &queue).enqueue(
            &market,
            &borrower,
            &cfg.collateral,
            &collateral,
            &debt,
        );
        if storage::redemption(e, claim_id).is_some() {
            return Err(MarketError::ClaimIdTaken);
        }

        storage::set_redemption(
            e,
            &Redemption {
                claim_id,
                borrower: borrower.clone(),
                queue,
                collateral,
                debt,
            },
        );
        pos.collateral = 0;
        pos.debt_shares = 0;
        pos.status = PositionStatus::InRedemption;
        pos.claim_id = claim_id;
        storage::set_position(e, &borrower, &pos);
        storage::set_state(e, &s);

        SentToRedemption {
            borrower,
            collateral,
            debt,
            claim_id,
        }
        .publish(e);
        Ok(claim_id)
    }

    /// Called by the redemption queue once a claim is paid; the queue has
    /// already sent `usdc_amount` tUSDC here. Repays the frozen debt; a
    /// surplus goes to the borrower, a shortfall is drawn from the issuer
    /// bond, and only what the bond can't cover is bad debt. While
    /// `collateral_left` > 0 the rest of the debt keeps waiting for the queue.
    pub fn on_redemption_settled(
        e: &Env,
        claim_id: u64,
        usdc_amount: i128,
        collateral_left: i128,
    ) -> Result<(), MarketError> {
        let mut r = storage::redemption(e, claim_id).ok_or(MarketError::UnknownClaim)?;
        r.queue.require_auth();
        if usdc_amount < 0 || !(0..=r.collateral).contains(&collateral_left) {
            return Err(MarketError::InvalidAmount);
        }
        let mut s = Self::accrue_now(e);
        let cfg = storage::config(e);

        let kept = usdc_amount.min(r.debt);
        let surplus = usdc_amount - kept;
        s.in_redemption -= kept;
        s.cash += kept;
        r.debt -= kept;

        let mut pos = storage::position(e, &r.borrower);
        let mut shortfall = 0;
        if collateral_left > 0 {
            r.collateral = collateral_left;
            storage::set_redemption(e, &r);
        } else {
            shortfall = r.debt;
            s.in_redemption -= shortfall;
            if shortfall > 0 {
                s.cash += Self::cover_from_bond(e, &cfg, &r.borrower, shortfall, &mut s);
            }
            pos.status = PositionStatus::Closed;
            storage::set_position(e, &r.borrower, &pos);
            storage::remove_redemption(e, claim_id);
        }
        storage::set_state(e, &s);
        if surplus > 0 {
            Self::pay_surplus(e, &cfg, &r.borrower, &pos, surplus);
        }

        RedemptionSettled {
            borrower: r.borrower,
            usdc: usdc_amount,
            surplus,
            shortfall,
            collateral_left,
        }
        .publish(e);
        Ok(())
    }

    /// Takes tUSDC a surplus transfer could not deliver (e.g. the borrower
    /// was frozen or had no tUSDC trustline when the redemption settled).
    pub fn claim_surplus(e: &Env, to: Address) -> Result<i128, MarketError> {
        to.require_auth();
        storage::bump_instance(e);
        let amount = storage::unclaimed(e, &to);
        if amount <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        let cfg = storage::config(e);
        if guards::is_frozen(e, &cfg, &to, &storage::position(e, &to)) {
            return Err(MarketError::AccountFrozen);
        }
        storage::set_unclaimed(e, &to, 0);
        Self::debt_token(e, &cfg).transfer(&e.current_contract_address(), &to, &amount);
        SurplusClaimed {
            borrower: to,
            amount,
        }
        .publish(e);
        Ok(amount)
    }

    /// Accrues interest up to now. Every state-changing call does this first.
    pub fn accrue(e: &Env) {
        Self::accrue_now(e);
    }

    /// A borrower's position with interest up to now, valued at the oracle
    /// price. Fails with `OracleUnavailable` when there is no safe price.
    pub fn account(e: &Env, who: Address) -> Account {
        let s = Self::current_state(e);
        let cfg = storage::config(e);
        let pos = storage::position(e, &who);
        let debt = Self::position_debt(e, &pos, &s);

        let (value, limit, hf, liq_px) = if pos.collateral == 0 {
            (0, 0, if debt == 0 { i128::MAX } else { 0 }, 0)
        } else {
            let params = guards::risk_params(e, &cfg);
            let price = guards::price(e, &cfg).unwrap_or_else(|err| panic_with_error!(e, err));
            let value = health::collateral_value(pos.collateral, price);
            (
                value,
                health::borrow_limit(value, params.max_ltv_bps),
                health::health_factor(value, params.liq_threshold_bps, debt),
                health::liquidation_price(pos.collateral, debt, params.liq_threshold_bps),
            )
        };

        Account {
            collateral: pos.collateral,
            debt,
            collateral_value: value,
            borrow_limit: limit,
            health_factor: hf,
            liquidation_price: liq_px,
            status: pos.status,
            frozen: pos.frozen,
        }
    }

    /// Debt with interest up to now (or the frozen debt while in
    /// redemption); needs no price (unlike `account`).
    pub fn debt_of(e: &Env, who: Address) -> i128 {
        Self::position_debt(e, &storage::position(e, &who), &Self::current_state(e))
    }

    pub fn auction(e: &Env, borrower: Address) -> Option<Auction> {
        storage::auction(e, &borrower)
    }

    pub fn redemption(e: &Env, claim_id: u64) -> Option<Redemption> {
        storage::redemption(e, claim_id)
    }

    /// tUSDC waiting in `claim_surplus` for `who`.
    pub fn unclaimed(e: &Env, who: Address) -> i128 {
        storage::unclaimed(e, &who)
    }

    /// Clawed-back tTBILL still waiting for `reconcile`.
    pub fn clawback_shortfall(e: &Env) -> i128 {
        guards::shortfall(e, &storage::config(e), &storage::state(e))
    }

    pub fn position(e: &Env, who: Address) -> Position {
        storage::position(e, &who)
    }

    pub fn config(e: &Env) -> Config {
        storage::config(e)
    }

    pub fn rate_model(e: &Env) -> RateModel {
        storage::rate(e)
    }

    pub fn paused(e: &Env) -> bool {
        storage::paused(e)
    }

    /// Market state with interest accrued up to now (not stored).
    pub fn state(e: &Env) -> MarketState {
        Self::current_state(e)
    }

    pub fn total_debt(e: &Env) -> i128 {
        interest::total_debt(&Self::current_state(e))
    }

    pub fn utilization_bps(e: &Env) -> u32 {
        interest::utilization_bps(&Self::current_state(e))
    }

    /// (borrow APR bps, supply APR bps) at the current utilization.
    pub fn rates(e: &Env) -> (u32, u32) {
        let r = storage::rate(e);
        let s = Self::current_state(e);
        let borrow = interest::borrow_apr_bps(&r, interest::utilization_bps(&s));
        let supply = interest::supply_apr_bps(&r, borrow, interest::earning_utilization_bps(&s));
        (borrow, supply)
    }
}

impl CreditMarket {
    fn debt_token<'a>(e: &'a Env, cfg: &Config) -> TokenClient<'a> {
        TokenClient::new(e, &cfg.debt)
    }

    fn collateral_token<'a>(e: &'a Env, cfg: &Config) -> TokenClient<'a> {
        TokenClient::new(e, &cfg.collateral)
    }

    // Transfers `signed` (exact simulated auth amount) and refunds `signed - repaid`
    // so interest accrued between simulation and execution never invalidates auth.
    fn collect_repay(e: &Env, cfg: &Config, payer: &Address, signed: i128, repaid: i128) {
        let market = e.current_contract_address();
        let token = Self::debt_token(e, cfg);
        token.transfer(payer, &market, &signed);
        if signed > repaid {
            token.transfer(&market, payer, &(signed - repaid));
        }
    }

    /// Takes `signed` tUSDC from `payer`, refunds `signed - repaid`, and burns
    /// matching debt shares (rounded down against the borrower on partial repays).
    fn apply_repay(
        e: &Env,
        cfg: &Config,
        payer: &Address,
        (signed, repaid): (i128, i128),
        debt: i128,
        pos: &mut Position,
        s: &mut MarketState,
    ) -> Result<(), MarketError> {
        let shares = if repaid == debt {
            pos.debt_shares
        } else {
            mul_div_floor(repaid, INDEX_SCALE, s.borrow_index)
        };
        if shares == 0 {
            return Err(MarketError::InvalidAmount);
        }
        Self::collect_repay(e, cfg, payer, signed, repaid);
        pos.debt_shares -= shares;
        s.total_debt_shares -= shares;
        s.cash += repaid;
        Ok(())
    }

    /// Interest-bearing debt, or the frozen debt while `InRedemption`.
    fn position_debt(e: &Env, pos: &Position, s: &MarketState) -> i128 {
        if pos.status == PositionStatus::InRedemption {
            storage::redemption(e, pos.claim_id).map_or(0, |r| r.debt)
        } else {
            health::debt(pos, s)
        }
    }

    fn cancel_auction(e: &Env, borrower: &Address, pos: &mut Position) {
        if pos.status != PositionStatus::InAuction {
            return;
        }
        pos.status = PositionStatus::Active;
        if let Some(a) = storage::auction(e, borrower) {
            storage::remove_auction(e, borrower);
            AuctionClosed {
                borrower: borrower.clone(),
                repaid_total: a.repaid,
            }
            .publish(e);
        }
    }

    fn book_clawback(
        e: &Env,
        cfg: &Config,
        borrower: Address,
        mut pos: Position,
    ) -> Result<i128, MarketError> {
        let mut s = Self::accrue_now(e);
        if !matches!(
            pos.status,
            PositionStatus::Active | PositionStatus::InAuction
        ) {
            return Err(MarketError::WrongStatus);
        }

        let shortfall = guards::shortfall(e, cfg, &s);
        let taken = shortfall.min(pos.collateral);
        if taken <= 0 {
            return Err(MarketError::NoShortfall);
        }
        Self::cancel_auction(e, &borrower, &mut pos);

        // The issuer took the collateral, so its bond repays the debt that
        // collateral backed: its share of the debt shares, rounded down
        // (against the borrower), or all of them when nothing is left.
        let debt = health::debt(&pos, &s);
        let cleared = if taken == pos.collateral {
            pos.debt_shares
        } else {
            mul_div_floor(pos.debt_shares, taken, pos.collateral)
        };
        pos.collateral -= taken;
        s.booked_collateral -= taken;
        pos.debt_shares -= cleared;
        s.total_debt_shares -= cleared;
        let repaid = debt - health::debt(&pos, &s);
        let covered = if repaid > 0 {
            Self::cover_from_bond(e, cfg, &borrower, repaid, &mut s)
        } else {
            0
        };
        s.cash += covered;

        if pos.collateral == 0 {
            pos.status = PositionStatus::Closed;
        }
        storage::set_position(e, &borrower, &pos);
        storage::set_state(e, &s);
        if taken == shortfall {
            storage::clear_shortfall_since(e);
        }

        ClawbackDetected {
            borrower,
            taken,
            debt_covered_by_bond: covered,
        }
        .publish(e);
        Ok(taken)
    }

    fn cover_from_bond(
        e: &Env,
        cfg: &Config,
        borrower: &Address,
        amount: i128,
        s: &mut MarketState,
    ) -> i128 {
        let market = e.current_contract_address();
        let paid = RegistryClient::new(e, &cfg.registry).draw_bond(
            &market,
            &cfg.collateral,
            &amount,
            &market,
        );
        if paid < amount {
            Self::record_bad_debt(e, s, borrower, amount - paid);
        }
        paid
    }

    /// Absorbs realized bad debt from protocol reserves first so uncollected
    /// interest reserves never push `total_assets` negative or let
    /// `claim_reserves` drain suppliers' remaining cash.
    fn record_bad_debt(e: &Env, s: &mut MarketState, borrower: &Address, amount: i128) {
        s.reserves -= amount.min(s.reserves);
        BadDebt {
            borrower: borrower.clone(),
            amount,
        }
        .publish(e);
    }

    /// Sends a redemption surplus to the borrower. If the borrower is frozen
    /// or the transfer fails (no trustline, deauthorized), it is kept for
    /// `claim_surplus`, so one borrower can't block the issuer's settle.
    fn pay_surplus(e: &Env, cfg: &Config, borrower: &Address, pos: &Position, amount: i128) {
        let sent = !guards::is_frozen(e, cfg, borrower, pos)
            && matches!(
                Self::debt_token(e, cfg).try_transfer(
                    &e.current_contract_address(),
                    borrower,
                    &amount
                ),
                Ok(Ok(()))
            );
        if !sent {
            storage::set_unclaimed(e, borrower, storage::unclaimed(e, borrower) + amount);
        }
    }

    fn current_state(e: &Env) -> MarketState {
        interest::accrued(
            &storage::state(e),
            &storage::rate(e),
            e.ledger().timestamp(),
        )
    }

    /// Accrue, store and return the fresh state.
    ///
    /// The state is written even when nothing accrued. Otherwise a call
    /// simulated in the same second as the last accrual would only read the
    /// instance, and fail when it runs a ledger later and does write it
    /// ("access outside the footprint").
    fn accrue_now(e: &Env) -> MarketState {
        storage::bump_instance(e);
        let before = storage::state(e);
        let s = interest::accrued(&before, &storage::rate(e), e.ledger().timestamp());
        storage::set_state(e, &s);
        if s.borrow_index != before.borrow_index {
            Accrued {
                borrow_index: s.borrow_index,
                reserves: s.reserves,
            }
            .publish(e);
        }
        s
    }
}

/// mkUSDC: standard SEP-41 surface (balance, transfer, approve, decimals,
/// name, symbol ...). Shares are freely transferable; they are only minted
/// and burned by `supply` / `withdraw_supply`.
#[contractimpl(contracttrait)]
impl FungibleToken for CreditMarket {
    type ContractType = Compose<(TotalSupply,)>;
}

#[contractimpl(contracttrait)]
impl FungibleTotalSupply for CreditMarket {}

#[contractimpl(contracttrait)]
impl Ownable for CreditMarket {}

#[cfg(test)]
mod test;
