/**
 * On-chain fixed-point units (docs/contracts-spec.md section 1) and the
 * conversions the UI needs. Contract values arrive as bigint; math that must
 * match the contract stays in bigint, display math may use numbers.
 */

/** tTBILL and tUSDC are classic assets: 7 decimals. */
export const TOKEN_DECIMALS = 7
export const TOKEN_SCALE = 10n ** 7n
/** Prices: USD (or USDC) per whole token, 14 decimals, like Reflector. */
export const PRICE_SCALE = 10n ** 14n
/** Health factor: 1e7 scale. */
export const HF_SCALE = 10n ** 7n
/** mkUSDC share price: tUSDC per share, 1e12 scale. */
export const SHARE_PRICE_SCALE = 10n ** 12n
/** Borrow index (debt per debt share), 1e12 scale. */
export const INDEX_SCALE = 10n ** 12n
/** Ratios: basis points. */
export const BPS = 10_000n
/** What `account()` reports as the health factor of a position with no debt. */
export const I128_MAX = (1n << 127n) - 1n

export const SECONDS_PER_YEAR = 31_536_000

/** Convert a fixed-point bigint to a JS number (for display and charts). */
export const toNumber = (value: bigint, decimals = TOKEN_DECIMALS): number =>
	Number(value) / 10 ** decimals

/**
 * Parse what a user typed ("1,250.5") into a 7-decimal token amount.
 * Returns undefined for anything that isn't a positive decimal number.
 */
export const parseAmount = (
	input: string,
	decimals = TOKEN_DECIMALS,
): bigint | undefined => {
	const clean = input.replace(/[,_\s]/g, "")
	if (!/^\d*\.?\d*$/.test(clean) || clean === "" || clean === ".") return
	const [whole = "0", frac = ""] = clean.split(".")
	if (frac.length > decimals) return
	const value =
		BigInt(whole || "0") * 10n ** BigInt(decimals) +
		BigInt(frac.padEnd(decimals, "0") || "0")
	return value > 0n ? value : undefined
}

/** Write a token amount back as plain text for an input field ("1250.5"). */
export const amountToInput = (
	value: bigint,
	decimals = TOKEN_DECIMALS,
	maxFraction = 2,
): string => {
	const scale = 10n ** BigInt(decimals)
	const whole = value / scale
	const frac = (value % scale)
		.toString()
		.padStart(decimals, "0")
		.slice(0, maxFraction)
		.replace(/0+$/, "")
	return frac ? `${whole}.${frac}` : whole.toString()
}

/** Token value in USDC (7 dp) of an amount at a 14 dp price, rounded down. */
export const valueAt = (amount: bigint, price: bigint): bigint =>
	(amount * price) / PRICE_SCALE

/** a * bps / 10_000 */
export const applyBps = (value: bigint, bps: number | bigint): bigint =>
	(value * BigInt(bps)) / BPS

export const minBig = (a: bigint, b: bigint) => (a < b ? a : b)
export const maxBig = (a: bigint, b: bigint) => (a > b ? a : b)
