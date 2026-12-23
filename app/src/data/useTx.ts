import { type AssembledTransaction } from "@stellar/stellar-sdk/contract"
import { type QueryKey, useQueryClient } from "@tanstack/react-query"
import { useCallback, useState } from "react"
import { useNotification } from "../hooks/useNotification"
import { useWallet } from "../hooks/useWallet"
import { send, type Unwrapped } from "../lib/call"
import { clientsFor, type Clients } from "../lib/contracts"
import { describeError } from "../lib/errors"
import { EXPLORER_URL, type SignTransaction } from "../lib/stellar"

export type TxOutcome<T> =
	{ ok: true; value: T; hash: string } | { ok: false; error: string }

export interface ContractTx<T> {
	/** Shown while signing and in the confirmation toast: "Borrow 500 USDC" */
	label: string
	/** Which contract is called, for error messages */
	contract: string
	build: (clients: Clients) => Promise<AssembledTransaction<T>>
	/** Query keys to invalidate on success (defaults to all queries). */
	invalidate?: readonly QueryKey[]
}

/**
 * Runs wallet transactions: signs, submits, reports the outcome as a toast
 * with an explorer link, and refreshes affected queries once it lands. One
 * transaction at a time; `pending` names the one in flight.
 */
export const useTx = () => {
	const { address, signTransaction, watching, ensureWallet } = useWallet()
	const { addNotification } = useNotification()
	const queryClient = useQueryClient()
	const [pending, setPending] = useState<string>()

	/** Any wallet task that ends in a transaction hash. */
	const track = useCallback(
		async <T>(
			label: string,
			task: (
				address: string,
				sign: SignTransaction,
			) => Promise<{ value: T; hash: string }>,
			invalidate?: readonly QueryKey[],
		): Promise<TxOutcome<T>> => {
			if (!address || watching) {
				const error = watching
					? "You're watching this account. Connect a wallet to sign."
					: "Connect a wallet first."
				addNotification(error, "warning")
				return { ok: false, error }
			}
			setPending(label)
			try {
				// tells the user if the wallet can't sign yet, then carries on
				if (!(await ensureWallet()))
					return { ok: false, error: "The wallet isn't ready to sign." }
				const { value, hash } = await task(address, signTransaction)
				addNotification(
					`${label}: confirmed.`,
					"success",
					hash
						? { href: `${EXPLORER_URL}/tx/${hash}`, label: "View" }
						: undefined,
				)
				if (invalidate) {
					void Promise.all(
						invalidate.map((queryKey) =>
							queryClient.invalidateQueries({ queryKey }),
						),
					)
				} else {
					void queryClient.invalidateQueries()
				}
				return { ok: true, value, hash }
			} catch (err) {
				const error = describeError(err)
				addNotification(error, "error")
				return { ok: false, error }
			} finally {
				setPending(undefined)
			}
		},
		[
			address,
			watching,
			signTransaction,
			ensureWallet,
			addNotification,
			queryClient,
		],
	)

	/** A contract call built with clients whose source account is the wallet. */
	const run = useCallback(
		<T>(tx: ContractTx<T>): Promise<TxOutcome<Unwrapped<T>>> =>
			track(
				tx.label,
				(from, sign) => send(tx.build(clientsFor(from)), tx.contract, sign),
				tx.invalidate,
			),
		[track],
	)

	return {
		address,
		watching,
		pending,
		busy: pending !== undefined,
		run,
		track,
	}
}
