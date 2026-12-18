import { type RateModel } from "credit-market"

/**
 * The kinked interest curve from credit-market (contracts-spec section 4):
 *   borrow(u) = base + slope1 * min(u, kink) / kink
 *             + slope2 * max(u - kink, 0) / (10_000 - kink)
 *   supply(u) = borrow(u) * u * (10_000 - reserve_factor) / 10_000^2
 * All values in basis points, rounded down per term like the contract, so
 * the same functions give the live pair and draw the chart.
 */

export const borrowAprBps = (utilBps: number, m: RateModel): number => {
	const u = Math.max(0, Math.min(10_000, utilBps))
	const below = Math.min(u, m.kink_bps)
	const above = Math.max(u - m.kink_bps, 0)
	return (
		m.base_bps +
		Math.floor((m.slope1_bps * below) / m.kink_bps) +
		Math.floor((m.slope2_bps * above) / (10_000 - m.kink_bps))
	)
}

export const supplyAprBps = (utilBps: number, m: RateModel): number =>
	Math.floor(
		(borrowAprBps(utilBps, m) * utilBps * (10_000 - m.reserve_factor_bps)) /
			100_000_000,
	)
