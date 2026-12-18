import { type OracleData } from "../data/protocol"

/** guard-oracle `OracleError` codes, as `price_detail` reports them. */
export const ORACLE_ERROR: Record<number, string> = {
	1: "asset not supported",
	2: "quorum not met",
	3: "issuer NAV stale",
	5: "invalid price",
	9: "invalid config",
}

export type OracleState = "ok" | "closed" | "down" | "loading"

/**
 * One line on the guarded price: quorum met while the market is open, the
 * NAV minus the haircut while it's closed, or why there is no price.
 */
export const describeOracle = (
	oracle: OracleData | undefined,
): { state: OracleState; text: string } => {
	if (!oracle) return { state: "loading", text: "Checking the oracle…" }
	const total = oracle.cfg.sources.length
	if (!oracle.ok)
		return {
			state: "down",
			text: `No safe price: ${ORACLE_ERROR[oracle.detail.error] ?? `error ${oracle.detail.error}`}`,
		}
	if (!oracle.detail.market_open)
		return {
			state: "closed",
			text: `Market closed: NAV − ${oracle.cfg.closed_haircut_bps / 100}%`,
		}
	return {
		state: "ok",
		text: `Oracle ${oracle.detail.used} of ${total} fresh`,
	}
}
