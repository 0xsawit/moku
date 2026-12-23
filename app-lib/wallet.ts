import {
	KitEventType,
	type Networks,
	StellarWalletsKit,
} from "@creit.tech/stellar-wallets-kit"
import {
	GHOSTSIG_ID,
	GhostsigModule,
} from "@creit.tech/stellar-wallets-kit/modules/ghostsig"
import { defaultModules } from "@creit.tech/stellar-wallets-kit/modules/utils"
import { Keypair, rpc, xdr } from "@stellar/stellar-sdk"
import { allowHttp, networkPassphrase, rpcUrl, stellarNetwork } from "./env"

// These wallets work on Local and Futurenet while the rest enforce or fail on
// any networks beside Testnet and Mainnet. Filter below based on dApp config.
// Freighter is called Varial since Wallets Kit 2.8.
const CUSTOM_NETWORK_WALLETS = new Set(["varial", "xbull", "hana"])

// Wallets that can't sign for any network but Mainnet, so there is nothing the
// user could switch. MetaMask: https://github.com/MetaMask/connect-stellar#supported-network
const MAINNET_ONLY_WALLETS = new Set(["metamask"])

let initialized = false

const ensureWalletKit = () => {
	if (initialized) return
	initialized = true
	StellarWalletsKit.init({
		network: networkPassphrase as Networks,
		modules:
			stellarNetwork === "LOCAL" || stellarNetwork === "FUTURENET"
				? defaultModules({
						filterBy: (m) => CUSTOM_NETWORK_WALLETS.has(m.productId),
					})
				: [
						...defaultModules({ filterBy: (m) => m.productId !== GHOSTSIG_ID }),
						// Reports the network it was created with, Mainnet by default
						new GhostsigModule({ network: networkPassphrase }),
					],
	})
}

/** Open the built-in wallet-selection modal; resolves once a wallet is connected. */
export const connectWallet = () => {
	ensureWalletKit()
	return StellarWalletsKit.authModal()
}

/** Open the built-in profile modal (shows the connected account + disconnect). */
export const profileModal = () => {
	ensureWalletKit()
	return StellarWalletsKit.profileModal()
}

/** Disconnect the active wallet. The kit clears its own persisted state. */
export const disconnectWallet = () => {
	ensureWalletKit()
	return StellarWalletsKit.disconnect()
}

/** Sign a transaction with the active wallet. Passed to generated contract clients. */
export const signTransaction: typeof StellarWalletsKit.signTransaction = (
	...args
) => {
	ensureWalletKit()
	return StellarWalletsKit.signTransaction(...args)
}

/**
 * Use the wallet's reported network if it supports it, otherwise flag the
 * wallet as unsupported. Note that even if a wallet is `unsupported`, this
 * only means it does not support the `getNetwork` function. It *may* still
 * support passing `networkPassphrase` to `signTransaction`. For the wallets
 * that do not support the `networkPassphrase` argument to `signTransaction`,
 * you can fall back to error parsing to determine if `signTransaction`
 * failures were due to network mismatch.
 */
export const getWalletNetwork = async (): Promise<{
	supported: boolean
	networkPassphrase?: string
}> => {
	ensureWalletKit()
	try {
		const { networkPassphrase } = await StellarWalletsKit.getNetwork()
		return { supported: true, networkPassphrase }
	} catch {
		return { supported: false }
	}
}

/** Longest wait for a wallet to answer. Varial's own limit is 2 s. */
const ANSWER_TIMEOUT = 2500

/**
 * Whether the connected wallet answers this page. The kit restores the last
 * address from localStorage without asking the wallet, so having an address
 * doesn't mean there is a wallet to sign with. A browser extension that is
 * updated stops answering the tabs that are already open until they reload, and
 * browsers like to update extensions right after they start.
 */
export const walletAnswers = async (): Promise<boolean> => {
	ensureWalletKit()
	let timer: ReturnType<typeof setTimeout> | undefined
	try {
		return Boolean(
			await Promise.race([
				StellarWalletsKit.selectedModule.isAvailable(),
				new Promise<false>((resolve) => {
					timer = setTimeout(() => resolve(false), ANSWER_TIMEOUT)
				}),
			]),
		)
	} catch {
		return false
	} finally {
		clearTimeout(timer)
	}
}

export interface ConnectedWallet {
	id: string
	/** The wallet's product name, e.g. "Varial" */
	name: string
	/** It can't sign for any other network, so it can't be switched either */
	mainnetOnly: boolean
}

/** The wallet the user picked, if the kit (still) knows it. */
const connectedWallet = (): ConnectedWallet | undefined => {
	try {
		const { productId, productName } = StellarWalletsKit.selectedModule
		return {
			id: productId,
			name: productName,
			mainnetOnly: MAINNET_ONLY_WALLETS.has(productId),
		}
	} catch {
		return undefined
	}
}

/**
 * Watch what the wallet itself reports: its network, and whether it answers at
 * all. Extensions emit no event when the user switches networks, so this polls
 * `getNetwork` — the only available signal — and asks again as soon as the user
 * comes back to the page, which is when they just changed something in the
 * wallet. The callback fires after every poll, changed or not; the passphrase
 * is `undefined` when the wallet can't report one.
 *
 * Returns a cleanup function that stops polling. Only used in `onWalletChange`
 */
const pollWallet = (
	cb: (state: Omit<WalletState, "address">) => void,
	pollInterval = 3000,
): (() => void) => {
	let timeoutId: ReturnType<typeof setTimeout> | null = null
	let polling = false
	let stopped = false

	const poll = async () => {
		if (polling) return
		polling = true
		if (timeoutId != null) clearTimeout(timeoutId)
		const [{ networkPassphrase }, responding] = await Promise.all([
			getWalletNetwork(),
			walletAnswers(),
		])
		polling = false
		if (stopped) return
		cb({ networkPassphrase, wallet: connectedWallet(), responding })
		timeoutId = setTimeout(() => void poll(), pollInterval)
	}
	const pollNow = () => {
		if (document.visibilityState === "visible") void poll()
	}
	void poll()
	window.addEventListener("focus", pollNow)
	document.addEventListener("visibilitychange", pollNow)

	return () => {
		stopped = true
		if (timeoutId != null) clearTimeout(timeoutId)
		window.removeEventListener("focus", pollNow)
		document.removeEventListener("visibilitychange", pollNow)
	}
}

export interface WalletState {
	address: string | undefined
	networkPassphrase: string | undefined
	wallet: ConnectedWallet | undefined
	/** The wallet answers this page, see `walletAnswers`. True without a wallet. */
	responding: boolean
}

export const DISCONNECTED: WalletState = {
	address: undefined,
	networkPassphrase: undefined,
	wallet: undefined,
	responding: true,
}

/**
 * Subscribe to full wallet state: connected address, network, and whether the
 * wallet answers. Fires immediately with the current state on subscribe
 * (covering reload restore), on connect and disconnect, and after every poll of
 * a connected wallet (see `pollWallet`), so compare it with what you have.
 *
 * Returns an framework-agnostic unsubscribe function.
 */
export const onWalletChange = (
	cb: (state: WalletState) => void,
): (() => void) => {
	ensureWalletKit()
	let stopPoll: (() => void) | undefined

	const stopState = StellarWalletsKit.on(
		KitEventType.STATE_UPDATED,
		(event) => {
			stopPoll?.()
			stopPoll = undefined
			// NOTE: `event.networkPassphrase` is the app's configured network, not
			// the wallet's connected network. Disregard it and start our own polling
			// logic below if we have an address.
			const { address } = event.payload
			if (address) {
				stopPoll = pollWallet((state) => cb({ address, ...state }))
			} else {
				cb(DISCONNECTED)
			}
		},
	)

	const stopDisconnect = StellarWalletsKit.on(KitEventType.DISCONNECT, () => {
		stopPoll?.()
		stopPoll = undefined
		cb(DISCONNECTED)
	})

	return () => {
		stopState()
		stopDisconnect()
		stopPoll?.()
	}
}

// Server is configured from the generated clients' options, which don't change at runtime
const server = new rpc.Server(rpcUrl, { allowHttp })

const formatter = new Intl.NumberFormat()

/** One stroop is 10^-7 XLM. */
const STROOPS_PER_XLM = 10_000_000n

/**
 * Format a stroop amount as XLM. Splits the integer and fractional parts in
 * bigint so large balances don't lose stroops before formatting.
 */
const formatStroops = (stroops: bigint): string => {
	const whole = stroops / STROOPS_PER_XLM
	const fraction = (stroops % STROOPS_PER_XLM).toString().padStart(7, "0")
	return formatter.format(Number(`${whole}.${fraction}`))
}

/**
 * Balances keyed by asset. Only native XLM (`xlm`) is fetched: RPC reads
 * ledger entries by key and can't list an account's trustlines.
 */
export type MappedBalances = { xlm?: { balance: string } }

/**
 * Fetch the account's native XLM balance over RPC. An unfunded account has no
 * ledger entry, so it resolves to `{}` and consumers see no `xlm` key. RPC
 * failures are logged and also resolve to `{}`.
 */
export const fetchBalances = async (
	address: string,
): Promise<MappedBalances> => {
	try {
		const key = xdr.LedgerKey.account(
			new xdr.LedgerKeyAccount({
				accountId: Keypair.fromPublicKey(address).xdrPublicKey(),
			}),
		)
		// `getLedgerEntries` rather than `getAccountEntry`, which reports every
		// failure (including RPC outages) as "Account not found"
		const { entries } = await server.getLedgerEntries(key)
		const account = entries[0]?.val.account()
		if (!account) return {}
		return { xlm: { balance: formatStroops(account.balance().toBigInt()) } }
	} catch (err) {
		console.error(err)
		return {}
	}
}

// The kit itself, for templates that need `on(...)` subscriptions or `setWallet`.
export const wallet = StellarWalletsKit
