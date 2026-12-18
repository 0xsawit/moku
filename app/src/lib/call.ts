import { rpc } from "@stellar/stellar-sdk"
import {
	type AssembledTransaction,
	type Result,
} from "@stellar/stellar-sdk/contract"
import { simulationError, TxError } from "./errors"
import { type SignTransaction } from "./stellar"

/** `Result<T>` → `T`; anything else unchanged. */
export type Unwrapped<T> = T extends Result<infer U> ? U : T

const isResult = (value: unknown): value is Result<unknown> =>
	typeof value === "object" &&
	value !== null &&
	"isErr" in value &&
	typeof value.isErr === "function"

const unwrap = <T>(value: T, contract: string): Unwrapped<T> => {
	if (!isResult(value)) return value as Unwrapped<T>
	if (value.isErr()) {
		throw new TxError(
			`The ${contract} contract refused this (${value.unwrapErr().message}).`,
		)
	}
	return value.unwrap() as Unwrapped<T>
}

/** Fails with a readable error if the simulation failed. */
const checkSimulation = (
	tx: AssembledTransaction<unknown>,
	contract: string,
) => {
	const sim = tx.simulation
	if (sim && rpc.Api.isSimulationError(sim))
		throw simulationError(sim, contract)
}

/**
 * A contract read: the simulated return value, with `Result`s unwrapped and
 * contract errors turned into a `TxError`.
 */
export const view = async <T>(
	pending: Promise<AssembledTransaction<T>>,
	contract: string,
): Promise<Unwrapped<T>> => {
	const tx = await pending
	checkSimulation(tx, contract)
	return unwrap(tx.result, contract)
}

export interface Sent<T> {
	value: Unwrapped<T>
	hash: string
}

/**
 * Signs and submits a contract call built by a client whose `publicKey` is
 * the wallet. Refuses before asking for a signature when the simulation
 * already failed, so the wallet only pops up for calls that will go through.
 */
export const send = async <T>(
	pending: Promise<AssembledTransaction<T>>,
	contract: string,
	signTransaction: SignTransaction,
): Promise<Sent<T>> => {
	const tx = await pending
	checkSimulation(tx, contract)
	unwrap(tx.result, contract)
	const sent = await tx.signAndSend({ signTransaction })
	return {
		value: unwrap(sent.result, contract),
		hash: sent.sendTransactionResponse?.hash ?? "",
	}
}
