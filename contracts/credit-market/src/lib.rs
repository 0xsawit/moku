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
    Accrued, AuctionClosed, AuctionStarted, BadDebt, Bid, Borrow, ClawbackDetected, CollateralIn,
    CollateralOut, PositionFrozen, RedemptionSettled, Repay, SentToRedemption, Supply,
    SurplusClaimed, WithdrawSupply,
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

        // burn (low-level: `to` already authorized above)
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

    /// `from` pays up to `amount` tUSDC of `on_behalf`'s debt; returns what
    /// was repaid (capped at the debt). Never blocked: not by pause, freeze
    /// or a missing oracle price.
    ///
    /// To repay everything, pass a bit more than `debt_of`: the market takes
    /// exactly `amount` and refunds what is left over. (The payer signs the
    /// exact transfer amount when the tx is simulated, and interest keeps
    /// accruing until it executes, so taking `min(amount, debt)` would make
    /// the signature stale.)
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
    /// always repay.
    pub fn set_position_frozen(e: &Env, borrower: Address, frozen: bool) {
        storage::bump_instance(e);
        let cfg = storage::config(e);
        guards::issuer_info(e, &cfg).issuer.require_auth();
        let mut pos = storage::position(e, &borrower);
        pos.frozen = frozen;
        storage::set_position(e, &borrower, &pos);
        PositionFrozen { borrower, frozen }.publish(e);
    }

    /// The issuer, after clawing back tTBILL from the market.
    ///
    /// Clawback from the market's single balance doesn't say whose collateral
    /// was taken, so the issuer names the borrower, who must be **frozen**:
    /// frozen in the market or deauthorized on the tTBILL SAC. Only the issuer
    /// knows whose tTBILL it took; anyone else could pin the shortfall on the
    /// wrong frozen borrower.
    /// `taken = min(shortfall, collateral)`.
    /// The issuer bond then repays the part of the debt that `taken` backed,
    /// `debt * taken / collateral` (so the position keeps its LTV); what the
    /// bond can't cover is bad debt. The rest of the debt and collateral stays
    /// with the borrower and moves normally once unfrozen. Returns the tTBILL
    /// taken.
    pub fn reconcile(e: &Env, borrower: Address) -> Result<i128, MarketError> {
        let mut s = Self::accrue_now(e);
        let cfg = storage::config(e);
        guards::issuer_info(e, &cfg).issuer.require_auth();
        let mut pos = storage::position(e, &borrower);
        if !guards::is_frozen(e, &cfg, &borrower, &pos) {
            return Err(MarketError::BorrowerNotFrozen);
        }
        if !matches!(
            pos.status,
            PositionStatus::Active | PositionStatus::InAuction
        ) {
            return Err(MarketError::WrongStatus);
        }

        let held = Self::collateral_token(e, &cfg).balance(&e.current_contract_address());
        let taken = (s.booked_collateral - held).min(pos.collateral);
        if taken <= 0 {
            return Err(MarketError::NoShortfall);
        }
        let cancelled_auction = if pos.status == PositionStatus::InAuction {
            let a = storage::auction(e, &borrower);
            storage::remove_auction(e, &borrower);
            a
        } else {
            None
        };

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
            Self::cover_from_bond(e, &cfg, &borrower, repaid, &mut s)
        } else {
            0
        };
        s.cash += covered;

        pos.status = if pos.collateral == 0 {
            PositionStatus::Closed
        } else {
            PositionStatus::Active
        };
        storage::set_position(e, &borrower, &pos);
        storage::set_state(e, &s);

        if let Some(a) = cancelled_auction {
            AuctionClosed {
                borrower: borrower.clone(),
                repaid_total: a.repaid,
            }
            .publish(e);
        }
        ClawbackDetected {
            borrower,
            taken,
            debt_covered_by_bond: covered,
        }
        .publish(e);
        Ok(taken)
    }

    /// Anyone (usually a keeper) starts the Dutch auction of a position whose
    /// health factor is below 1. Up to `close_factor` of the debt can then be
    /// repaid by approved liquidators at a bonus that grows from 0 to
    /// `max_bonus_bps` over `auction_window_secs`.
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

    /// The bonus a bid gets right now, in bps.
    pub fn current_bonus_bps(e: &Env, borrower: Address) -> Result<u32, MarketError> {
        let a = storage::auction(e, &borrower).ok_or(MarketError::NoAuction)?;
        let params = guards::risk_params(e, &storage::config(e));
        Ok(health::bonus_bps(
            params.max_bonus_bps,
            a.start,
            a.end,
            e.ledger().timestamp(),
        ))
    }

    /// An issuer-approved liquidator repays `repay` tUSDC of the borrower's
    /// debt and receives tTBILL worth `repay * (1 + bonus)`. Returns the
    /// tTBILL sent. If the collateral can't cover that, the liquidator gets
    /// all of it and pays proportionally less (the market takes `repay` and
    /// refunds the difference, see `repay`). The auction closes once
    /// `max_repay` is reached or the health factor is back to >= 1.
    ///
    /// Refused with `PositionHealthy` when the health factor is already >= 1
    /// (the price recovered or the borrower repaid during the auction);
    /// anyone can then close the auction with `expire_auction`.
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
        let registry = RegistryClient::new(e, &cfg.registry);
        if !registry.is_liquidator(&cfg.collateral, &liquidator) {
            return Err(MarketError::NotApprovedLiquidator);
        }
        // checked here for a clear error; the SAC would refuse the transfer (#11)
        if !guards::is_authorized(e, &cfg.collateral, &liquidator) {
            return Err(MarketError::LiquidatorNotAuthorized);
        }
        if repay > a.max_repay - a.repaid {
            return Err(MarketError::RepayExceedsCloseFactor);
        }

        let debt = health::debt(&pos, &s);
        let params = registry.risk_params(&cfg.collateral);
        let price = guards::price(e, &cfg)?;
        // only unhealthy positions can be liquidated, at bid time too
        if health::is_healthy(pos.collateral, price, params.liq_threshold_bps, debt) {
            return Err(MarketError::PositionHealthy);
        }
        let bonus = health::bonus_bps(params.max_bonus_bps, a.start, a.end, e.ledger().timestamp());

        let requested = repay;
        let mut repay = repay.min(debt);
        let mut out = health::collateral_for_repay(repay, bonus, price);
        if out > pos.collateral {
            // not enough collateral for repay + bonus: take all, pay less
            out = pos.collateral;
            repay = health::repay_for_collateral(out, bonus, price).min(repay);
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
            || health::is_healthy(pos.collateral, price, params.liq_threshold_bps, debt_after);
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

    /// Anyone, after the auction window: if the position is still unhealthy,
    /// all its collateral goes to the issuer's redemption queue and the debt
    /// is frozen until the issuer pays (status `InRedemption`). Returns the
    /// claim id. If the position recovered (price up, debt repaid), the
    /// auction just closes and 0 is returned; that is allowed before the
    /// window ends too, so a healthy borrower isn't stuck `InAuction`.
    /// Likewise when the bids took all the collateral: debt left over can't
    /// be repaid from anything any more, so it is written off as bad debt
    /// (suppliers absorb it) instead of accruing interest forever.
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
        // the market is the calling contract, so its auth for enqueue is implicit
        let claim_id =
            QueueClient::new(e, &queue).enqueue(&market, &borrower, &cfg.collateral, &collateral);
        // Never overwrite another claim's record: that claim could then never
        // settle and its debt would stay in `in_redemption` for good.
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
    /// bond, and only what the bond can't cover is bad debt.
    pub fn on_redemption_settled(
        e: &Env,
        claim_id: u64,
        usdc_amount: i128,
    ) -> Result<(), MarketError> {
        let r = storage::redemption(e, claim_id).ok_or(MarketError::UnknownClaim)?;
        r.queue.require_auth();
        if usdc_amount < 0 {
            return Err(MarketError::InvalidAmount);
        }
        let mut s = Self::accrue_now(e);
        let cfg = storage::config(e);

        let kept = usdc_amount.min(r.debt);
        let (surplus, shortfall) = (usdc_amount - kept, r.debt - kept);
        s.in_redemption -= r.debt;
        s.cash += kept;
        if shortfall > 0 {
            s.cash += Self::cover_from_bond(e, &cfg, &r.borrower, shortfall, &mut s);
        }

        let mut pos = storage::position(e, &r.borrower);
        pos.status = PositionStatus::Closed;
        storage::set_position(e, &r.borrower, &pos);
        storage::remove_redemption(e, claim_id);
        storage::set_state(e, &s);
        if surplus > 0 {
            Self::pay_surplus(e, &cfg, &r.borrower, surplus);
        }

        RedemptionSettled {
            borrower: r.borrower,
            usdc: usdc_amount,
            surplus,
            shortfall,
        }
        .publish(e);
        Ok(())
    }

    /// Takes tUSDC a surplus transfer could not deliver (e.g. the borrower
    /// had no tUSDC trustline when the redemption settled).
    pub fn claim_surplus(e: &Env, to: Address) -> Result<i128, MarketError> {
        to.require_auth();
        storage::bump_instance(e);
        let amount = storage::unclaimed(e, &to);
        if amount <= 0 {
            return Err(MarketError::InvalidAmount);
        }
        storage::set_unclaimed(e, &to, 0);
        let cfg = storage::config(e);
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

    /// Draws up to `amount` tUSDC from the issuer bond into the market and
    /// returns what was paid; the rest is bad debt (reserves absorb first,
    /// then suppliers).
    fn cover_from_bond(
        e: &Env,
        cfg: &Config,
        borrower: &Address,
        amount: i128,
        s: &mut MarketState,
    ) -> i128 {
        let market = e.current_contract_address();
        // the market is the calling contract, so its auth for draw_bond is implicit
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

    /// Sends a redemption surplus to the borrower. If the transfer fails
    /// (no trustline, deauthorized), it is kept for `claim_surplus`, so one
    /// borrower can't block the issuer's settle.
    fn pay_surplus(e: &Env, cfg: &Config, borrower: &Address, amount: i128) {
        let sent =
            Self::debt_token(e, cfg).try_transfer(&e.current_contract_address(), borrower, &amount);
        if !matches!(sent, Ok(Ok(()))) {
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
