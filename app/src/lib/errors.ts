import { StrKey, scValToNative, type xdr } from "@stellar/stellar-sdk"
import { errorMessage } from "@stellar-scaffold/app-lib/format"
import { CONTRACT_LABEL } from "./contracts"

/**
 * Turns contract and wallet failures into one readable sentence.
 *
 * A failed simulation only says `Error(Contract, #10)`, and the generated
 * clients map that number with the *called* contract's error enum. When the
 * failure came from a contract further down (say the USDC SAC refusing a
 * transfer inside `supply`), that names the wrong error. The diagnostic
 * events say which contract raised the code, so we look it up there.
 */

const MARKET: Record<number, string> = {
	1: "The market is paused. Repaying still works.",
	2: "Enter a valid amount.",
	3: "The issuer froze the market's tTBILL, so collateral can't move right now.",
	4: "The issuer froze this position. Repaying still works.",
	5: "The issuer's bond is below the minimum, so new deposits and borrows are paused.",
	6: "There is no safe tTBILL price right now (the oracle quorum isn't met).",
	7: "That goes over the borrow limit.",
	8: "The market's borrow cap is reached.",
	9: "There isn't enough USDC in the pool right now.",
	10: "That would push the health factor below 1.",
	11: "This position is healthy, so it can't be liquidated.",
	12: "An auction is already running for this position.",
	13: "There's no auction for this position.",
	14: "The auction window hasn't ended yet.",
	15: "This wallet isn't an issuer-approved liquidator.",
	16: "Your tTBILL trustline isn't authorized by the issuer.",
	17: "That's more than the auction lets you repay (close factor).",
	18: "This position can't do that in its current state.",
	19: "There's no clawed-back collateral to reconcile.",
	20: "Freeze the borrower before reconciling a clawback.",
	21: "Only the redemption queue can do that.",
	22: "Unknown redemption claim.",
	23: "There's no debt to repay.",
	24: "Invalid rate model.",
	25: "The redemption queue reused a claim id that is still open.",
	26: "The issuer clawed back collateral that isn't reconciled yet, so collateral can't move.",
	27: "The issuer still has time to reconcile this clawback.",
	28: "The auction is paused. Resume it once bids are possible again.",
	29: "Bids are possible right now, so the auction can't be paused.",
	100: "Not enough mkUSDC.",
	101: "The mkUSDC allowance is too low.",
}

const ORACLE: Record<number, string> = {
	1: "The oracle doesn't price this asset.",
	2: "The oracle quorum isn't met.",
	3: "The issuer NAV is stale.",
	4: "This wallet isn't the publisher for that source.",
	5: "The price must be above zero.",
	6: "The timestamp is in the future.",
	7: "A newer price is already published for this source.",
	8: "Unknown price source.",
	9: "Invalid oracle config.",
	10: "The issuer NAV is too far from the other publishers' prices.",
}

const REGISTRY: Record<number, string> = {
	1: "This asset is already registered.",
	2: "This asset isn't registered.",
	3: "Only the asset's issuer can do that.",
	4: "The bond would fall below the minimum.",
	5: "Invalid risk parameters.",
	6: "Only the market can do that.",
	7: "The bond is too small for that.",
	8: "The issuer is inactive.",
	9: "Raising risk limits needs the admin.",
	10: "Enter a valid amount.",
	11: "That redemption queue isn't approved.",
	12: "The bond can only pay the market.",
	13: "The current redemption queue still has pending claims.",
	14: "Reconcile the clawback before withdrawing bond.",
	15: "The current market still has open loans.",
}

const QUEUE: Record<number, string> = {
	1: "Only the market can open claims.",
	2: "Unknown redemption claim.",
	3: "This claim is already settled.",
	4: "There's no issuer NAV to quote the claim.",
	5: "Only the issuer can settle a claim.",
	6: "The settle deadline hasn't passed yet.",
	7: "Enter a valid amount.",
	8: "The issuer bond is empty, so it can't pay for this claim.",
	9: "The bond has to repay the debt of the other claims first.",
}

/** Stellar Asset Contract errors (soroban-env `ContractError`). */
const sac = (asset: string): Record<number, string> => ({
	4: `This wallet isn't allowed to move ${asset}.`,
	6: "That account doesn't exist yet.",
	8: "Enter a valid amount.",
	9: `The ${asset} allowance is too low.`,
	10: `Not enough ${asset} in this wallet.`,
	11: `The issuer hasn't authorized this wallet's ${asset} trustline.`,
	13: `Add a ${asset} trustline first.`,
})

const BY_CONTRACT: Record<string, Record<number, string>> = {
	market: MARKET,
	oracle: ORACLE,
	registry: REGISTRY,
	queue: QUEUE,
	tTBILL: sac("tTBILL"),
	USDC: sac("USDC"),
}

export class TxError extends Error {
	constructor(
		message: string,
		readonly code?: number,
		readonly contract?: string,
	) {
		super(message)
		this.name = "TxError"
	}
}

const CODE = /Error\(Contract, #(\d+)\)/

const errorTopic = (
	topic: xdr.ScVal | undefined,
): { code: number } | undefined => {
	if (!topic) return
	try {
		const value: unknown = scValToNative(topic)
		if (
			value &&
			typeof value === "object" &&
			"type" in value &&
			value.type === "contract" &&
			"code" in value
		)
			return { code: Number(value.code) }
	} catch {
		return
	}
}

/**
 * The contract that first raised `code`, from a simulation's diagnostic
 * events (oldest first). Errors that a contract caught with `try_` and
 * replaced show up too, so we match the code the call finally failed with.
 */
const originOf = (
	events: xdr.DiagnosticEvent[] | undefined,
	code: number,
): string | undefined => {
	for (const diag of events ?? []) {
		const event = diag.event()
		const id = event.contractId()
		if (!id) continue
		const topics = event.body().v0().topics()
		if (topics[0]?.switch().name !== "scvSymbol") continue
		if (topics[0].sym().toString() !== "error") continue
		if (errorTopic(topics[1])?.code !== code) continue
		return CONTRACT_LABEL[StrKey.encodeContract(id)]
	}
}

/**
 * A readable error for a failed simulation, given the label of the contract
 * that was called (used when the events don't name the origin).
 */
export const simulationError = (
	simulation: { error: string; events?: xdr.DiagnosticEvent[] },
	called: string,
): TxError => {
	const match = CODE.exec(simulation.error)
	if (!match) {
		if (/Error\(Auth/.test(simulation.error))
			return new TxError("This wallet isn't allowed to do that.")
		if (/trustline entry is missing/i.test(simulation.error))
			return new TxError("Add the trustline for this asset first.")
		return new TxError(errorMessage(simulation.error))
	}
	const code = Number(match[1])
	const origin = originOf(simulation.events, code) ?? called
	const message = BY_CONTRACT[origin]?.[code]
	return new TxError(
		message ?? `The ${origin} contract refused this (error #${code}).`,
		code,
		origin,
	)
}

/** One line for anything a wallet, RPC or contract threw. */
export const describeError = (error: unknown): string => {
	if (error instanceof TxError) return error.message
	const text = errorMessage(error)
	if (/declin|reject|denied|cancel/i.test(text))
		return "You declined the request in your wallet."
	if (/not.*found.*account|account not found/i.test(text))
		return "This wallet has no XLM yet. Fund it on testnet first."
	return text
}
