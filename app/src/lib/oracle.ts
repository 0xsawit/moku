import { type AssetCfg } from "guard-oracle"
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

const hhmm = (secs: number) =>
	`${String(Math.floor(secs / 3600)).padStart(2, "0")}:${String(Math.floor((secs % 3600) / 60)).padStart(2, "0")}`

/** "Open · closes 20:00 UTC", "Closed · opens 13:30 UTC on weekdays"… */
export const marketHoursText = (
	cfg: AssetCfg,
	open: boolean,
): { text: string; open: boolean } => {
	if (cfg.hours.tag === "AlwaysOpen") return { text: "Always open", open: true }
	const h = cfg.hours.values[0]
	if (h.force_closed) return { text: "Closed by the issuer", open: false }
	return open
		? { text: `Open · closes ${hhmm(h.close_secs_utc)} UTC`, open }
		: { text: `Closed · opens ${hhmm(h.open_secs_utc)} UTC, Mon–Fri`, open }
}

/** The Push source flagged `is_nav` (the issuer's NAV), if any. */
export const navSource = (cfg: AssetCfg) => {
	for (const s of cfg.sources) {
		if (s.kind.tag === "Push" && s.kind.values[0].is_nav)
			return {
				id: s.id,
				publisher: s.kind.values[0].publisher,
				maxAge: s.max_age_secs,
			}
	}
}

/** While the market is closed the NAV alone prices the asset, up to 96 h old. */
export const CLOSED_NAV_MAX_AGE_SECS = 96 * 3600
