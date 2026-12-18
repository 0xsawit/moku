import { BPS, PRICE_SCALE } from "./units"

/**
 * Dutch-auction math, mirroring the market contract (`health.rs`): the
 * bonus grows linearly from 0 to the max over the auction window, and a
 * liquidator gets `repay * (1 + bonus) / price` tTBILL.
 */

/** Bonus in bps at `now` (seconds). */
export const bonusAt = (
	maxBonusBps: number,
	start: number,
	end: number,
	now: number,
): number => {
	if (end <= start || now >= end) return maxBonusBps
	const elapsed = Math.max(0, now - start)
	return Math.floor((maxBonusBps * elapsed) / (end - start))
}

/** What a liquidator effectively pays per tTBILL: price / (1 + bonus), 14 dp. */
export const auctionPrice = (price: bigint, bonusBps: number): bigint =>
	(price * BPS) / (BPS + BigInt(bonusBps))

/** tTBILL received for `repay` tUSDC, rounded down like the contract. */
export const collateralForRepay = (
	repay: bigint,
	bonusBps: number,
	price: bigint,
): bigint => {
	if (price <= 0n) return 0n
	const withBonus = (repay * (BPS + BigInt(bonusBps))) / BPS
	return (withBonus * PRICE_SCALE) / price
}

const ceilDiv = (a: bigint, b: bigint) => (a + b - 1n) / b

/** tUSDC that buys exactly `collateral` tTBILL, rounded up like the contract. */
export const repayForCollateral = (
	collateral: bigint,
	bonusBps: number,
	price: bigint,
): bigint => {
	const value = ceilDiv(collateral * price, PRICE_SCALE)
	return ceilDiv(value * BPS, BPS + BigInt(bonusBps))
}
