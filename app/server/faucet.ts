/**
 * Testnet faucet, run server-side (see api/faucet.ts and the dev middleware
 * in vite.config.ts). It holds the two issuer keys a visitor can't: it
 * authorizes the visitor's tTBILL trustline (tTBILL is AUTH_REQUIRED) and
 * tops their tTBILL and tUSDC up to a fixed balance, in one transaction.
 *
 * The assets are the ones these keys issue, so the keys must be the
 * deployment's (deployments/testnet.json: issuer, usdc_issuer).
 *
 * Secrets come from the environment and never reach the browser:
 *   FAUCET_TBILL_ISSUER_SECRET  secret key of the tTBILL issuer (moku-issuer)
 *   FAUCET_USDC_ISSUER_SECRET   secret key of the tUSDC issuer (moku-usdc)
 *   FAUCET_RPC_URL              optional, defaults to the public testnet RPC
 */
import {
	Asset,
	BASE_FEE,
	Keypair,
	Networks,
	Operation,
	rpc,
	StrKey,
	TransactionBuilder,
	xdr,
} from "@stellar/stellar-sdk"

/** Balances a visitor is topped up to (7 dp). */
const TARGET = {
	tbill: 1_000n * 10_000_000n,
	usdc: 5_000n * 10_000_000n,
}

export interface FaucetEnv {
	FAUCET_TBILL_ISSUER_SECRET?: string
	FAUCET_USDC_ISSUER_SECRET?: string
	FAUCET_RPC_URL?: string
}

export interface FaucetResult {
	hash?: string
	/** What was sent, 7 dp as strings */
	sent: { tbill: string; usdc: string }
	authorized: boolean
}

/** An error whose message is safe to show the visitor. */
export class FaucetError extends Error {
	readonly status: number
	constructor(message: string, status: number) {
		super(message)
		this.status = status
	}
}

const keypair = (secret: string | undefined, name: string) => {
	if (!secret)
		throw new FaucetError(
			"The faucet isn't configured on this deployment.",
			501,
		)
	try {
		return Keypair.fromSecret(secret)
	} catch {
		throw new FaucetError(`The faucet's ${name} key is invalid.`, 500)
	}
}

const toAmount = (raw: bigint) => {
	const whole = raw / 10_000_000n
	const frac = (raw % 10_000_000n).toString().padStart(7, "0")
	return `${whole}.${frac}`
}

/** Authorize the tTBILL trustline and top up tTBILL and tUSDC for `address`. */
export const runFaucet = async (
	address: string,
	env: FaucetEnv,
): Promise<FaucetResult> => {
	if (!StrKey.isValidEd25519PublicKey(address))
		throw new FaucetError("That isn't a Stellar account (G…).", 400)

	const tbillIssuer = keypair(env.FAUCET_TBILL_ISSUER_SECRET, "tTBILL issuer")
	const usdcIssuer = keypair(env.FAUCET_USDC_ISSUER_SECRET, "tUSDC issuer")
	// the assets are whatever these keys issue: the issuer of record for
	// TBILL and USDC on this deployment
	const TBILL = new Asset("TBILL", tbillIssuer.publicKey())
	const USDC = new Asset("USDC", usdcIssuer.publicKey())
	const server = new rpc.Server(
		env.FAUCET_RPC_URL ?? "https://soroban-testnet.stellar.org",
	)

	// Start issuer account lookup in parallel with the visitor's trustline read
	// so the common path avoids an extra RPC round-trip.
	const sourcePromise = server.getAccount(tbillIssuer.publicKey()).then(
		(account) => ({ ok: true as const, account }),
		(err: unknown) => ({ ok: false as const, err }),
	)

	// the visitor's trustlines, straight from the ledger
	const lines = await server
		.getLedgerEntries(
			...[TBILL, USDC].map((asset) => xdrTrustlineKey(address, asset)),
		)
		.catch(() => {
			throw new FaucetError("Couldn't reach the Stellar testnet RPC.", 502)
		})
	const found = new Map<string, { balance: bigint; authorized: boolean }>()
	for (const entry of lines.entries) {
		const tl = entry.val.trustLine()
		const asset = tl.asset()
		const code =
			asset.switch().name === "assetTypeCreditAlphanum4"
				? asset.alphaNum4().assetCode().toString().replace(/\0/g, "")
				: asset.alphaNum12().assetCode().toString().replace(/\0/g, "")
		found.set(code, {
			balance: BigInt(tl.balance().toString()),
			authorized: (tl.flags() & 1) === 1,
		})
	}
	const tbill = found.get("TBILL")
	const usdc = found.get("USDC")
	if (!tbill || !usdc)
		throw new FaucetError(
			"Add the tTBILL and USDC trustlines first, then ask again.",
			409,
		)

	const sendTbill =
		tbill.balance < TARGET.tbill ? TARGET.tbill - tbill.balance : 0n
	const sendUsdc = usdc.balance < TARGET.usdc ? TARGET.usdc - usdc.balance : 0n
	if (tbill.authorized && sendTbill === 0n && sendUsdc === 0n)
		return { sent: { tbill: "0", usdc: "0" }, authorized: true }

	const sourceResult = await sourcePromise
	if ("err" in sourceResult) throw sourceResult.err
	const source = sourceResult.account
	const builder = new TransactionBuilder(source, {
		fee: BASE_FEE,
		networkPassphrase: Networks.TESTNET,
	})
	if (!tbill.authorized)
		builder.addOperation(
			Operation.setTrustLineFlags({
				trustor: address,
				asset: TBILL,
				flags: { authorized: true },
			}),
		)
	if (sendTbill > 0n)
		builder.addOperation(
			Operation.payment({
				destination: address,
				asset: TBILL,
				amount: toAmount(sendTbill),
			}),
		)
	if (sendUsdc > 0n)
		builder.addOperation(
			Operation.payment({
				source: usdcIssuer.publicKey(),
				destination: address,
				asset: USDC,
				amount: toAmount(sendUsdc),
			}),
		)
	const tx = builder.setTimeout(60).build()
	tx.sign(tbillIssuer)
	if (sendUsdc > 0n) tx.sign(usdcIssuer)

	const sent = await server.sendTransaction(tx)
	if (sent.status === "ERROR")
		throw new FaucetError("The network refused the faucet transaction.", 502)
	for (let i = 0; i < 30; i++) {
		const res = await server.getTransaction(sent.hash)
		if (res.status === rpc.Api.GetTransactionStatus.SUCCESS)
			return {
				hash: sent.hash,
				sent: { tbill: toAmount(sendTbill), usdc: toAmount(sendUsdc) },
				authorized: true,
			}
		if (res.status === rpc.Api.GetTransactionStatus.FAILED)
			throw new FaucetError("The faucet transaction failed on-chain.", 502)
		await new Promise((r) => setTimeout(r, 1000))
	}
	throw new FaucetError(
		"The faucet transaction is still pending; check again shortly.",
		504,
	)
}

function xdrTrustlineKey(account: string, asset: Asset) {
	return xdr.LedgerKey.trustline(
		new xdr.LedgerKeyTrustLine({
			accountId: Keypair.fromPublicKey(account).xdrAccountId(),
			asset: asset.toTrustLineXDRObject(),
		}),
	)
}
