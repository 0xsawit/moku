use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum MarketError {
    Paused = 1,
    InvalidAmount = 2,
    /// The market address itself is deauthorized on tTBILL (SAC freeze).
    MarketFrozen = 3,
    /// Position frozen by the issuer, or the borrower's account deauthorized.
    AccountFrozen = 4,
    BondInsufficient = 5,
    OracleUnavailable = 6,
    ExceedsBorrowLimit = 7,
    BorrowCapReached = 8,
    InsufficientLiquidity = 9,
    /// Withdrawing would push the health factor below 1.
    HealthFactorTooLow = 10,
    PositionHealthy = 11,
    AuctionActive = 12,
    NoAuction = 13,
    AuctionNotEnded = 14,
    NotApprovedLiquidator = 15,
    LiquidatorNotAuthorized = 16,
    RepayExceedsCloseFactor = 17,
    WrongStatus = 18,
    NoShortfall = 19,
    BorrowerNotFrozen = 20,
    NotQueue = 21,
    UnknownClaim = 22,
    NoDebt = 23,
    InvalidRateModel = 24,
    /// The queue returned a claim id the market already holds a redemption
    /// for (see issuer-registry `set_redemption_queue`).
    ClaimIdTaken = 25,
    /// A clawback is not reconciled yet, so no collateral may leave.
    ClawbackPending = 26,
    /// `force_reconcile` before the issuer's deadline.
    DeadlineNotReached = 27,
    /// Bids were blocked; `resume_auction` restarts the window.
    AuctionPaused = 28,
    /// `pause_auction` while bids are possible.
    BiddingOpen = 29,
}
