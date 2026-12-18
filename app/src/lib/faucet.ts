import { TxError } from "./errors"

const FRIENDBOT = "https://friendbot.stellar.org"

/** Funds a new testnet account with XLM from Friendbot. */
export const fundWithFriendbot = async (address: string): Promise<void> => {
	const res = await fetch(`${FRIENDBOT}/?addr=${encodeURIComponent(address)}`)
	if (!res.ok)
		throw new TxError(
			"Friendbot couldn't fund this account right now. Try again in a minute.",
		)
}

export interface FaucetResponse {
	hash?: string
	sent: { tbill: string; usdc: string }
	authorized: boolean
}

/**
 * Asks the app's serverless faucet to allowlist the wallet for tTBILL and
 * top up its tTBILL and tUSDC (see app/server/faucet.ts).
 */
export const requestTestTokens = async (
	address: string,
): Promise<FaucetResponse> => {
	let res: Response
	try {
		res = await fetch("/api/faucet", {
			method: "POST",
			headers: { "content-type": "application/json" },
			body: JSON.stringify({ address }),
		})
	} catch {
		throw new TxError("Couldn't reach the faucet.")
	}
	const body = (await res.json().catch(() => ({}))) as Partial<
		FaucetResponse & { error: string }
	>
	if (!res.ok)
		throw new TxError(
			body.error ??
				(res.status === 404
					? "This deployment has no faucet."
					: `The faucet answered ${res.status}.`),
		)
	return body as FaucetResponse
}
