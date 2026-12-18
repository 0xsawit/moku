import { type AssetCfg, type SourceCfg, type SourceReading } from "guard-oracle"
import { deployment } from "../config/deployment"
import { type OracleData } from "../data/protocol"
import { shortAddr } from "./format"

/** guard-oracle `OracleError` codes, as `price_detail` reports them. */
export const ORACLE_ERROR: Record<number, string> = {
	1: "asset not supported",
	2: "quorum not met",
	3: "issuer NAV stale",
	5: "invalid price",
	9: "invalid config",
	10: "issuer NAV too far from the publishers",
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

/** "15 min", "26 h", "1h 30m" for config ages. */
export const formatSpan = (secs: number): string => {
	if (secs < 3600) return `${Math.round(secs / 60)} min`
	if (secs % 3600 === 0) return `${secs / 3600} h`
	return `${Math.floor(secs / 3600)}h ${Math.round((secs % 3600) / 60)}m`
}

/** A source's display name and what kind of feed it is. */
export const sourceLabel = (src: SourceCfg): { name: string; kind: string } => {
	switch (src.kind.tag) {
		case "Sep40":
			return { name: "Reflector", kind: "SEP-40 feed" }
		case "RedStone":
			return { name: "RedStone", kind: "Adapter feed" }
		case "Chainlink":
			return { name: "Chainlink", kind: "Price proxy" }
		case "Push": {
			const p = src.kind.values[0]
			if (p.is_nav) return { name: "Issuer NAV", kind: "Posted by issuer" }
			if (p.publisher === deployment.publisher_a)
				return { name: "Publisher A", kind: "Push feed (mock)" }
			if (p.publisher === deployment.publisher_b)
				return { name: "Publisher B", kind: "Push feed (mock)" }
			return { name: shortAddr(p.publisher), kind: "Push feed" }
		}
	}
}

export const isNav = (src: SourceCfg) =>
	src.kind.tag === "Push" && src.kind.values[0].is_nav

/** Median of the readings the oracle used, in USD (14 dp). */
export const usedMedian = (readings: SourceReading[]): bigint | undefined => {
	const used = readings
		.filter((r) => r.status.tag === "Used" && r.price !== undefined)
		.map((r) => r.price as bigint)
		.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))
	const mid = Math.floor(used.length / 2)
	const hi = used[mid]
	if (hi === undefined) return undefined
	const lo = used[mid - 1]
	// even count: mean of the two middle values, rounded down like the contract
	return used.length % 2 || lo === undefined ? hi : (lo + hi) / 2n
}

/** Signed distance from the median, in bps. */
export const bpsFrom = (price: bigint, median: bigint): number =>
	Number(((price - median) * 10_000n) / median)
