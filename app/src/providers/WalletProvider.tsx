import { StrKey } from "@stellar/stellar-sdk"
import { stellarNetwork } from "@stellar-scaffold/app-lib/env"
import { errorMessage, networkStatus } from "@stellar-scaffold/app-lib/format"
import {
	type ConnectedWallet,
	connectWallet,
	disconnectWallet,
	onWalletChange,
	signTransaction,
	type WalletState,
} from "@stellar-scaffold/app-lib/wallet"
import {
	createContext,
	useCallback,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react"
import { useNotification } from "../hooks/useNotification"
import { describeError } from "../lib/errors"

/** What the network dialog is for: just the wallet, or an action that waits. */
export type NetworkPrompt = "wallet" | "action"

export interface WalletContextType {
	/** The connected wallet, or the watched account in watch mode */
	address?: string
	/** Read-only: `?watch=G…` shows that account without a wallet */
	watching: boolean
	isPending: boolean
	/** Which wallet is connected */
	wallet?: ConnectedWallet
	/** The app's network next to the one the wallet reports */
	network: ReturnType<typeof networkStatus>
	/** The connected wallet can't sign for the app's network as it is now */
	wrongNetwork: boolean
	/** Set while the user should be told about the wrong network */
	networkPrompt?: NetworkPrompt
	/** The kit's wallet list is open */
	choosing: boolean
	/** Opens the wallet list, then checks the network of the picked wallet. */
	connect: () => Promise<void>
	/** Drops the connected wallet and opens the wallet list. */
	switchWallet: () => Promise<void>
	/**
	 * Resolves true once the wallet is on the app's network, asking the user to
	 * switch if it isn't, or false if they give up. Call it before signing.
	 */
	ensureNetwork: () => Promise<boolean>
	/** Explains how to fix the wrong network. */
	showNetworkPrompt: () => void
	dismissNetworkPrompt: () => void
	signTransaction: typeof signTransaction
}

const NOBODY: WalletState = {
	address: undefined,
	networkPassphrase: undefined,
	wallet: undefined,
}

export const WalletContext = createContext<WalletContextType>({
	isPending: true,
	watching: false,
	network: networkStatus(undefined, undefined),
	wrongNetwork: false,
	choosing: false,
	connect: () => Promise.resolve(),
	switchWallet: () => Promise.resolve(),
	ensureNetwork: () => Promise.resolve(true),
	showNetworkPrompt: () => undefined,
	dismissNetworkPrompt: () => undefined,
	signTransaction,
})

/** What the kit rejects with when the user closes the wallet list. */
const LIST_CLOSED = "The user closed the modal."

const isWrongNetwork = (state: WalletState): boolean => {
	if (!state.address) return false
	if (state.wallet?.mainnetOnly && stellarNetwork !== "PUBLIC") return true
	return (
		networkStatus(state.address, state.networkPassphrase).state === "mismatch"
	)
}

/**
 * `?watch=G…` opens the app as that account, read-only, so anyone can look
 * at a demo position without a wallet. A connected wallet always wins.
 */
const watchedAddress = (): string | undefined => {
	const watch = new URLSearchParams(window.location.search).get("watch")
	return watch && StrKey.isValidEd25519PublicKey(watch) ? watch : undefined
}

export const WalletProvider = ({ children }: { children: React.ReactNode }) => {
	const [state, setState] = useState(NOBODY)
	const [isPending, setIsPending] = useState(true)
	const [networkPrompt, setNetworkPrompt] = useState<NetworkPrompt>()
	const [choosing, setChoosing] = useState(false)
	const [watch] = useState(watchedAddress)
	const { addNotification } = useNotification()

	/** The latest wallet state, for callbacks that outlive a render */
	const latest = useRef(NOBODY)
	/** Actions waiting for the wallet to reach the right network */
	const waiting = useRef<((ready: boolean) => void)[]>([])

	const settle = useCallback((ready: boolean) => {
		const resolvers = waiting.current
		waiting.current = []
		for (const resolve of resolvers) resolve(ready)
	}, [])

	// Subscribe to wallet state. Gets values immediately and on every subsequent
	// change: connect, disconnect, and the wallet switching networks.
	useEffect(() => {
		return onWalletChange((next) => {
			const previous = latest.current
			const sameWallet =
				next.address === previous.address &&
				next.wallet?.id === previous.wallet?.id
			const wasWrong = isWrongNetwork(previous)
			// The wallet didn't answer this time (locked, or the extension is
			// restarting): that doesn't mean it switched, so keep what we know.
			if (sameWallet && wasWrong && !next.networkPassphrase) return

			latest.current = next
			setState(next)
			setIsPending(false)
			// a waiting action was prepared for the previous account
			if (!sameWallet) settle(false)
			if (!next.address || isWrongNetwork(next)) return
			setNetworkPrompt(undefined)
			settle(true)
			if (sameWallet && wasWrong) {
				const { appNetwork } = networkStatus(
					next.address,
					next.networkPassphrase,
				)
				addNotification(
					`${next.wallet?.name ?? "Your wallet"} is on ${appNetwork} now.`,
					"success",
				)
			}
		})
	}, [addNotification, settle])

	const connect = useCallback(async () => {
		// Set first: the wallet's network can arrive before the list closes.
		setNetworkPrompt("wallet")
		setChoosing(true)
		try {
			await connectWallet()
		} catch (err) {
			setNetworkPrompt(undefined)
			if (errorMessage(err) !== LIST_CLOSED)
				addNotification(describeError(err), "warning")
		} finally {
			setChoosing(false)
		}
	}, [addNotification])

	const showNetworkPrompt = useCallback(() => setNetworkPrompt("wallet"), [])

	const dismissNetworkPrompt = useCallback(() => {
		setNetworkPrompt(undefined)
		settle(false)
	}, [settle])

	const switchWallet = useCallback(async () => {
		dismissNetworkPrompt()
		await disconnectWallet()
		await connect()
	}, [dismissNetworkPrompt, connect])

	const ensureNetwork = useCallback((): Promise<boolean> => {
		if (!isWrongNetwork(latest.current)) return Promise.resolve(true)
		setNetworkPrompt("action")
		return new Promise((resolve) => waiting.current.push(resolve))
	}, [])

	const contextValue = useMemo(
		() => ({
			address: state.address ?? watch,
			watching: !state.address && Boolean(watch),
			isPending,
			wallet: state.wallet,
			network: networkStatus(state.address, state.networkPassphrase),
			wrongNetwork: isWrongNetwork(state),
			networkPrompt,
			choosing,
			connect,
			switchWallet,
			ensureNetwork,
			showNetworkPrompt,
			dismissNetworkPrompt,
			signTransaction,
		}),
		[
			state,
			watch,
			isPending,
			networkPrompt,
			choosing,
			connect,
			switchWallet,
			ensureNetwork,
			showNetworkPrompt,
			dismissNetworkPrompt,
		],
	)

	return <WalletContext value={contextValue}>{children}</WalletContext>
}
