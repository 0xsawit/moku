import {
	HF_SCALE,
	I128_MAX,
	PRICE_SCALE,
	TOKEN_DECIMALS,
	toNumber,
} from "./units"

const numberFormat = (min: number, max: number) =>
	new Intl.NumberFormat("en-US", {
		minimumFractionDigits: min,
		maximumFractionDigits: max,
	})

const fixed = new Map<string, Intl.NumberFormat>()
const fmt = (min: number, max = min) => {
	const key = `${min}-${max}`
	let f = fixed.get(key)
	if (!f) {
		f = numberFormat(min, max)
		fixed.set(key, f)
	}
	return f
}

/** 10,000.00 */
export const formatNumber = (value: number, digits = 2): string =>
	fmt(digits).format(value)

/** A 7-decimal token amount: "10,000.00". */
export const formatToken = (value: bigint, digits = 2): string =>
	formatNumber(toNumber(value, TOKEN_DECIMALS), digits)

/** A 7-decimal token amount without decimals: "43,690". */
export const formatTokenWhole = (value: bigint): string =>
	fmt(0).format(Math.floor(toNumber(value)))

/** USD from a 7-decimal USDC amount: "$10,412.00". */
export const formatUsd = (value: bigint, digits = 2): string =>
	`$${formatToken(value, digits)}`

/** A 14-decimal price: "1.0412". */
export const formatPrice = (price: bigint, digits = 4): string =>
	formatNumber(Number(price) / Number(PRICE_SCALE), digits)

/** Basis points as a percentage: 616 -> "6.16%". */
export const formatBps = (bps: number | bigint, digits = 2): string =>
	`${formatNumber(Number(bps) / 100, digits)}%`

/** A ratio (0..1) as a percentage: 0.688 -> "68.8%". */
export const formatRatio = (ratio: number, digits = 1): string =>
	`${formatNumber(ratio * 100, digits)}%`

/** Health factor (1e7 scale); a position without debt has no limit. */
export const formatHealth = (hf: bigint): string =>
	hf >= I128_MAX / 2n ? "∞" : formatNumber(Number(hf) / Number(HF_SCALE), 2)

/** GCFX…Q7MK */
export const shortAddr = (address: string): string =>
	`${address.slice(0, 4)}…${address.slice(-4)}`

/** "12s ago", "6m ago", "3h ago", "2d ago" from a unix time in seconds. */
export const timeAgo = (unixSeconds: number, now = Date.now() / 1000) => {
	const s = Math.max(0, Math.round(now - unixSeconds))
	if (s < 60) return `${s}s ago`
	if (s < 3600) return `${Math.floor(s / 60)}m ago`
	if (s < 86_400) return `${Math.floor(s / 3600)}h ago`
	return `${Math.floor(s / 86_400)}d ago`
}

/** Seconds as a compact duration: "16:12", "1h 05m". */
export const formatDuration = (seconds: number): string => {
	const s = Math.max(0, Math.round(seconds))
	const h = Math.floor(s / 3600)
	const m = Math.floor((s % 3600) / 60)
	const sec = s % 60
	if (h > 0) return `${h}h ${String(m).padStart(2, "0")}m`
	return `${m}:${String(sec).padStart(2, "0")}`
}

/** Age in hours or minutes for oracle readings: "17m", "3h". */
export const formatAge = (unixSeconds: number, now = Date.now() / 1000) =>
	timeAgo(unixSeconds, now).replace(" ago", "")
