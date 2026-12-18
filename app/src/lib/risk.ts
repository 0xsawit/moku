import { BPS, HF_SCALE, I128_MAX, PRICE_SCALE, valueAt } from "./units"

/**
 * Client-side copies of the credit-market formulas (contracts-spec section 4)
 * so the action panel can preview a position before the user signs. The
 * contract recomputes everything; these only drive the preview.
 */

export interface RiskInputs {
	collateral: bigint // tTBILL, 7 dp
	debt: bigint // tUSDC, 7 dp
	price: bigint // tTBILL in USDC, 14 dp
	maxLtvBps: number
	liqThresholdBps: number
}

export interface PositionView {
	collateralValue: bigint
	borrowLimit: bigint
	available: bigint
	/** 1e7 scale; I128_MAX without debt */
	healthFactor: bigint
	/** debt / collateral value, 0..1 */
	ltv: number
	/** share of the borrow limit in use, 0..1 */
	limitUsed: number
	/** 14 dp; 0 without debt */
	liquidationPrice: bigint
}

export const viewPosition = (p: RiskInputs): PositionView => {
	const collateralValue = valueAt(p.collateral, p.price)
	const borrowLimit = (collateralValue * BigInt(p.maxLtvBps)) / BPS
	const available = borrowLimit > p.debt ? borrowLimit - p.debt : 0n
	const healthFactor =
		p.debt > 0n
			? (((collateralValue * BigInt(p.liqThresholdBps)) / BPS) * HF_SCALE) /
				p.debt
			: I128_MAX
	const liquidationPrice =
		p.debt > 0n && p.collateral > 0n
			? (p.debt * PRICE_SCALE * BPS) /
				(p.collateral * BigInt(p.liqThresholdBps))
			: 0n
	return {
		collateralValue,
		borrowLimit,
		available,
		healthFactor,
		ltv: collateralValue > 0n ? Number(p.debt) / Number(collateralValue) : 0,
		limitUsed: borrowLimit > 0n ? Number(p.debt) / Number(borrowLimit) : 0,
		liquidationPrice,
	}
}

/**
 * The most collateral that can leave while `debt` stays within `limitBps` of
 * the remaining collateral's value. With the liquidation threshold that is
 * what `withdraw_collateral` allows (health factor >= 1); the UI offers the
 * max LTV instead, so a withdrawal never leaves a position over its limit.
 */
export const freeCollateral = (
	p: RiskInputs,
	limitBps: number = p.liqThresholdBps,
): bigint => {
	if (p.debt === 0n) return p.collateral
	if (p.price === 0n) return 0n
	// collateral * price * limit >= debt * 1e14 * 1e4, rounded up
	const scale = p.price * BigInt(limitBps)
	const needed = (p.debt * PRICE_SCALE * BPS + scale - 1n) / scale
	return p.collateral > needed ? p.collateral - needed : 0n
}

export type HealthTone = "ok" | "warn" | "bad" | "none"

/** Words for a health factor band. */
export const HEALTH_LABEL: Record<HealthTone, string> = {
	ok: "Safe",
	warn: "At risk",
	bad: "Liquidatable",
	none: "No debt",
}

export const HEALTH_COLOR: Record<HealthTone, string> = {
	ok: "var(--ok)",
	warn: "var(--warn)",
	bad: "var(--bad)",
	none: "var(--tx3)",
}

/** Colour band for a health factor: below 1 liquidatable, below 1.15 close. */
export const healthTone = (hf: bigint): HealthTone => {
	if (hf >= I128_MAX / 2n) return "none"
	if (hf < HF_SCALE) return "bad"
	if (hf < (HF_SCALE * 115n) / 100n) return "warn"
	return "ok"
}

/** Map a health factor to a 0..1 slider position (1.0 at 25%, 2.0+ full). */
export const healthMeter = (hf: bigint): number => {
	if (hf >= I128_MAX / 2n) return 1
	const v = Number(hf) / Number(HF_SCALE)
	return Math.max(0, Math.min(1, (v - 0.75) / 1.25))
}
