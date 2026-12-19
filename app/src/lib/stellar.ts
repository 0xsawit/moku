import {
	Asset,
	BASE_FEE,
	Keypair,
	Operation,
	TransactionBuilder,
	rpc,
	scValToNative,
	xdr,
	type FeeBumpTransaction,
	type Transaction,
} from "@stellar/stellar-sdk"
import {
	allowHttp,
	networkPassphrase,
	rpcUrl,
} from "@stellar-scaffold/app-lib/env"
import { type signTransaction as kitSignTransaction } from "@stellar-scaffold/app-lib/wallet"
import { type ClassicAsset } from "../config/deployment"
import { simulationError, TxError } from "./errors"

/** Plain RPC and Horizon access for what the contract clients don't cover. */
export const server = new rpc.Server(rpcUrl, { allowHttp })

export const HORIZON_URL = "https://horizon-testnet.stellar.org"
export const EXPLORER_URL = "https://stellar.expert/explorer/testnet"

export type SignTransaction = typeof kitSignTransaction

// ------------------------------------------------------------ balances

export interface TrustlineState {
	exists: boolean
	balance: bigint
	limit: bigint
	/** The issuer authorized it (always true for assets without AUTH_REQUIRED) */
	authorized: boolean
}

export interface WalletAssets {
	/** The account exists on the network (has been funded) */
	funded: boolean
	/** Native balance in stroops */
	xlm: bigint
	trustlines: Record<string, TrustlineState>
}

const NO_TRUSTLINE: TrustlineState = {
	exists: false,
	balance: 0n,
	limit: 0n,
	authorized: false,
}

const AUTHORIZED_FLAG = 1

const accountKey = (address: string) =>
	xdr.LedgerKey.account(
		new xdr.LedgerKeyAccount({
			accountId: Keypair.fromPublicKey(address).xdrAccountId(),
		}),
	)

const trustlineKey = (address: string, asset: ClassicAsset) =>
	xdr.LedgerKey.trustline(
		new xdr.LedgerKeyTrustLine({
			accountId: Keypair.fromPublicKey(address).xdrAccountId(),
			asset: new Asset(asset.code, asset.issuer).toTrustLineXDRObject(),
		}),
	)

const assetCode = (asset: xdr.TrustLineAsset): string => {
	switch (asset.switch().name) {
		case "assetTypeCreditAlphanum4":
			return asset.alphaNum4().assetCode().toString().replace(/\0/g, "")
		case "assetTypeCreditAlphanum12":
			return asset.alphaNum12().assetCode().toString().replace(/\0/g, "")
		default:
			return ""
	}
}

/**
 * XLM balance and the given trustlines of one account, in a single RPC call.
 * Trustlines are keyed by asset code.
 */
export const fetchWalletAssets = async (
	address: string,
	assets: ClassicAsset[],
): Promise<WalletAssets> => {
	const keys = [
		accountKey(address),
		...assets.map((a) => trustlineKey(address, a)),
	]
	const { entries } = await server.getLedgerEntries(...keys)
	const result: WalletAssets = {
		funded: false,
		xlm: 0n,
		trustlines: Object.fromEntries(assets.map((a) => [a.code, NO_TRUSTLINE])),
	}
	for (const entry of entries) {
		const data = entry.val
		if (data.switch().name === "account") {
			result.funded = true
			result.xlm = data.account().balance().toBigInt()
		} else if (data.switch().name === "trustline") {
			const line = data.trustLine()
			result.trustlines[assetCode(line.asset())] = {
				exists: true,
				balance: line.balance().toBigInt(),
				limit: line.limit().toBigInt(),
				authorized: (line.flags() & AUTHORIZED_FLAG) !== 0,
			}
		}
	}
	return result
}

// ------------------------------------------------------------ classic transactions

/** Submits a signed transaction and waits until it is in a ledger. */
export const sendAndWait = async (
	tx: Transaction | FeeBumpTransaction,
): Promise<string> => {
	const sent = await server.sendTransaction(tx)
	if (sent.status === "ERROR") {
		throw new TxError(
			`The network rejected the transaction (${sent.errorResult?.result().switch().name ?? "error"}).`,
		)
	}
	const final = await server.pollTransaction(sent.hash, { attempts: 30 })
	if (final.status !== rpc.Api.GetTransactionStatus.SUCCESS) {
		throw new TxError("The transaction failed on-chain.")
	}
	return sent.hash
}

/** Adds trustlines for the given assets in one transaction the wallet signs. */
export const addTrustlines = async (
	address: string,
	assets: ClassicAsset[],
	signTransaction: SignTransaction,
): Promise<string> => {
	const account = await server.getAccount(address)
	const builder = new TransactionBuilder(account, {
		fee: BASE_FEE,
		networkPassphrase,
	})
	for (const asset of assets) {
		builder.addOperation(
			Operation.changeTrust({ asset: new Asset(asset.code, asset.issuer) }),
		)
	}
	return signAndSubmit(
		builder.setTimeout(180).build(),
		address,
		signTransaction,
	)
}

/** Signs a classic transaction with the wallet and submits it. */
const signAndSubmit = async (
	tx: Transaction,
	address: string,
	signTransaction: SignTransaction,
): Promise<string> => {
	const { signedTxXdr } = await signTransaction(tx.toXDR(), {
		networkPassphrase,
		address,
	})
	return sendAndWait(TransactionBuilder.fromXDR(signedTxXdr, networkPassphrase))
}

/**
 * Issuer: sets or clears the AUTHORIZED flag on a holder's trustline
 * (allowlist / deauthorize).
 */
export const setTrustlineAuthorized = async (
	issuer: string,
	asset: ClassicAsset,
	trustor: string,
	authorized: boolean,
	signTransaction: SignTransaction,
): Promise<string> => {
	const account = await server.getAccount(issuer)
	const tx = new TransactionBuilder(account, {
		fee: BASE_FEE,
		networkPassphrase,
	})
		.addOperation(
			Operation.setTrustLineFlags({
				trustor,
				asset: new Asset(asset.code, asset.issuer),
				flags: { authorized },
			}),
		)
		.setTimeout(180)
		.build()
	return signAndSubmit(tx, issuer, signTransaction)
}

/**
 * Calls a contract without a generated client (the Stellar Asset Contracts):
 * simulate, assemble, sign with the wallet, submit.
 */
export const invokeContract = async (
	address: string,
	contractId: string,
	method: string,
	args: xdr.ScVal[],
	label: string,
	signTransaction: SignTransaction,
): Promise<string> => {
	const account = await server.getAccount(address)
	const tx = new TransactionBuilder(account, {
		fee: BASE_FEE,
		networkPassphrase,
	})
		.addOperation(
			Operation.invokeContractFunction({
				contract: contractId,
				function: method,
				args,
			}),
		)
		.setTimeout(180)
		.build()
	const sim = await server.simulateTransaction(tx)
	if (rpc.Api.isSimulationError(sim)) throw simulationError(sim, label)
	return signAndSubmit(
		rpc.assembleTransaction(tx, sim).build(),
		address,
		signTransaction,
	)
}

// ------------------------------------------------------------ events

export interface ContractEvent {
	id: string
	ledger: number
	/** ISO time of the ledger close */
	at: string
	txHash: string
	contractId: string
	/** Topic 0: the snake_case event name */
	name: string
	/** The remaining topics, decoded */
	topics: unknown[]
	/** The data map, decoded */
	data: Record<string, unknown>
}

const PAGE = 1000
/** Testnet closes a ledger every ~5 s; assume faster to start early enough. */
const SECONDS_PER_LEDGER = 4

const decode = (value: xdr.ScVal): unknown => {
	try {
		return scValToNative(value)
	} catch {
		return undefined
	}
}

const toEvent = (e: rpc.Api.EventResponse): ContractEvent => {
	const [name, ...topics] = e.topic.map(decode)
	const data = decode(e.value)
	return {
		id: e.id,
		ledger: e.ledger,
		at: e.ledgerClosedAt,
		txHash: e.txHash,
		contractId: e.contractId?.contractId() ?? "",
		name: typeof name === "string" ? name : "",
		topics,
		data:
			data && typeof data === "object" && !Array.isArray(data)
				? (data as Record<string, unknown>)
				: { value: data },
	}
}

/** "startLedger must be within the ledger range: 6192627 - 6313586" */
const RANGE = /range: (\d+)/

/** The ledger a `getEvents` cursor points at (its TOID's high 32 bits). */
const cursorLedger = (cursor: string): number =>
	Number(BigInt(cursor.split("-")[0] ?? "0") >> 32n)

/**
 * Every event the contracts emitted since `since` (an ISO time, usually the
 * deployment) or the start of the node's retention window (~7 days),
 * oldest first. The chain has no index of borrowers or price history, so the
 * app rebuilds those from here.
 *
 * RPC scans a limited ledger range per request, so an empty page doesn't
 * mean the end: we follow the cursor until it reaches the latest ledger.
 */
export const fetchContractEvents = async (
	contractIds: string[],
	since: string,
): Promise<ContractEvent[]> => {
	const filters: rpc.Api.EventFilter[] = [{ type: "contract", contractIds }]
	const { sequence } = await server.getLatestLedger()
	const elapsed = (Date.now() - Date.parse(since)) / 1000
	let startLedger = Math.max(
		1,
		Math.floor(sequence - elapsed / SECONDS_PER_LEDGER),
	)
	let page: rpc.Api.GetEventsResponse
	try {
		page = await server.getEvents({ startLedger, filters, limit: PAGE })
	} catch (err) {
		// the node keeps less than that: start at its oldest ledger
		const oldest = RANGE.exec(errorText(err))
		if (!oldest) throw err
		startLedger = Number(oldest[1]) + 1
		page = await server.getEvents({ startLedger, filters, limit: PAGE })
	}
	const events = page.events.map(toEvent)
	for (
		let pages = 1;
		pages < 60 && cursorLedger(page.cursor) < page.latestLedger;
		pages++
	) {
		page = await server.getEvents({ cursor: page.cursor, filters, limit: PAGE })
		events.push(...page.events.map(toEvent))
	}
	return events
}

/** RPC rejects with plain `{ code, message }` objects. */
const errorText = (err: unknown): string =>
	typeof err === "object" && err !== null && "message" in err
		? String(err.message)
		: String(err)

// ------------------------------------------------------------ Horizon

export interface Holder {
	address: string
	balance: bigint
	authorized: boolean
}

interface HorizonBalance {
	asset_code?: string
	asset_issuer?: string
	balance: string
	is_authorized?: boolean
}

interface HorizonAccounts {
	_embedded: { records: { id: string; balances: HorizonBalance[] }[] }
}

const stroops = (balance: string): bigint => {
	const [whole = "0", frac = ""] = balance.split(".")
	return BigInt(whole) * 10_000_000n + BigInt(frac.padEnd(7, "0").slice(0, 7))
}

/** Accounts holding a trustline to `asset` (Horizon, first 200). */
export const fetchHolders = async (asset: ClassicAsset): Promise<Holder[]> => {
	const url = `${HORIZON_URL}/accounts?asset=${asset.code}:${asset.issuer}&limit=200`
	const response = await fetch(url)
	if (!response.ok) throw new Error(`Horizon answered ${response.status}`)
	const body = (await response.json()) as HorizonAccounts
	return body._embedded.records.map((record) => {
		const line = record.balances.find(
			(b) => b.asset_code === asset.code && b.asset_issuer === asset.issuer,
		)
		return {
			address: record.id,
			balance: line ? stroops(line.balance) : 0n,
			authorized: line?.is_authorized ?? false,
		}
	})
}
