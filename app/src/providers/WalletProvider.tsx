import { StrKey } from "@stellar/stellar-sdk"
import { stellarNetwork } from "@stellar-scaffold/app-lib/env"
import { errorMessage, networkStatus } from "@stellar-scaffold/app-lib/format"
import {
	type ConnectedWallet,
	connectWallet,
	DISCONNECTED,
	disconnectWallet,
	onWalletChange,
	signTransaction,
	walletAnswers,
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

/** What a wallet dialog is for: just the wallet, or an action that waits. */
export type WalletPrompt = "wallet" | "action"

/**
 * Why the connected wallet can't sign for the app right now: it doesn't answer
 * this page, or it is on another network.
 */
export type WalletProblem = "silent" | "network"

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
	/** Set while the connected wallet can't sign */
	problem?: WalletProblem
	/** Set while the user should be told about the problem */
	walletPrompt?: WalletPrompt
	/** The kit's wallet list is open */
	choosing: boolean
	/** Opens the wallet list, then checks the network of the picked wallet. */
	connect: () => Promise<void>
	/** Drops the connected wallet and opens the wallet list. */
	switchWallet: () => Promise<void>
	/**
	 * Resolves true once the wallet answers and is on the app's network, telling
	 * the user what to do if it isn't, or false if they give up. Call it before
	 * signing.
	 */
	ensureWallet: () => Promise<boolean>
	/** Explains how to fix the problem. */
	showWalletPrompt: () => void
	dismissWalletPrompt: () => void
	signTransaction: typeof signTransaction
}

export const WalletContext = createContext<WalletContextType>({
	isPending: true,
	watching: false,
	network: networkStatus(undefined, undefined),
	choosing: false,
	connect: () => Promise.resolve(),
	switchWallet: () => Promise.resolve(),
	ensureWallet: () => Promise.resolve(true),
	showWalletPrompt: () => undefined,
	dismissWalletPrompt: () => undefined,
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

const problemOf = (state: WalletState): WalletProblem | undefined => {
	if (state.address && !state.responding) return "silent"
	return isWrongNetwork(state) ? "network" : undefined
}

const isSameWallet = (a: WalletState, b: WalletState): boolean =>
	a.address === b.address && a.wallet?.id === b.wallet?.id

/**
 * `?watch=G…` opens the app as that account, read-only, so anyone can look
 * at a demo position without a wallet. A connected wallet always wins.
 */
const watchedAddress = (): string | undefined => {
	const watch = new URLSearchParams(window.location.search).get("watch")
	return watch && StrKey.isValidEd25519PublicKey(watch) ? watch : undefined
}

export const WalletProvider = ({ children }: { children: React.ReactNode }) => {
	const [state, setState] = useState(DISCONNECTED)
	const [isPending, setIsPending] = useState(true)
	const [walletPrompt, setWalletPrompt] = useState<WalletPrompt>()
	const [choosing, setChoosing] = useState(false)
	const [watch] = useState(watchedAddress)
	const { addNotification } = useNotification()

	/** The latest wallet state, for callbacks that outlive a render */
	const latest = useRef(DISCONNECTED)
	/** Actions waiting for the wallet to be able to sign */
	const waiting = useRef<((ready: boolean) => void)[]>([])

	const settle = useCallback((ready: boolean) => {
		const resolvers = waiting.current
		waiting.current = []
		for (const resolve of resolvers) resolve(ready)
	}, [])

	const receive = useCallback(
		(reported: WalletState) => {
			const previous = latest.current
			const sameWallet = isSameWallet(reported, previous)
			const wasWrong = isWrongNetwork(previous)
			// The wallet didn't tell its network this time (locked, or it doesn't
			// answer at all): that doesn't mean it switched, so keep what we know.
			const next =
				sameWallet && wasWrong && !reported.networkPassphrase
					? { ...reported, networkPassphrase: previous.networkPassphrase }
					: reported

			setIsPending(false)
			if (
				sameWallet &&
				next.networkPassphrase === previous.networkPassphrase &&
				next.responding === previous.responding
			)
				return

			latest.current = next
			setState(next)
			// a waiting action was prepared for the previous account
			if (!sameWallet) settle(false)
			if (!next.address || problemOf(next)) return
			setWalletPrompt(undefined)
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
		},
		[addNotification, settle],
	)

	// Subscribe to wallet state. Gets values immediately and on every subsequent
	// change: connect, disconnect, the wallet switching networks, and the wallet
	// going silent or answering again.
	useEffect(() => onWalletChange(receive), [receive])

	const connect = useCallback(async () => {
		// Set first: the wallet's network can arrive before the list closes.
		setWalletPrompt("wallet")
		setChoosing(true)
		try {
			await connectWallet()
		} catch (err) {
			setWalletPrompt(undefined)
			if (errorMessage(err) !== LIST_CLOSED)
				addNotification(describeError(err), "warning")
		} finally {
			setChoosing(false)
		}
	}, [addNotification])

	const showWalletPrompt = useCallback(() => setWalletPrompt("wallet"), [])

	const dismissWalletPrompt = useCallback(() => {
		setWalletPrompt(undefined)
		settle(false)
	}, [settle])

	const switchWallet = useCallback(async () => {
		dismissWalletPrompt()
		await disconnectWallet()
		await connect()
	}, [dismissWalletPrompt, connect])

	const ensureWallet = useCallback(async (): Promise<boolean> => {
		const asked = latest.current
		// Ask now: the last poll is seconds old, or minutes in a background tab.
		if (asked.address && asked.responding) {
			const responding = await walletAnswers()
			if (!isSameWallet(asked, latest.current)) return false
			receive({ ...latest.current, responding })
		}
		if (!problemOf(latest.current)) return true
		setWalletPrompt("action")
		return new Promise((resolve) => waiting.current.push(resolve))
	}, [receive])

	const contextValue = useMemo(
		() => ({
			address: state.address ?? watch,
			watching: !state.address && Boolean(watch),
			isPending,
			wallet: state.wallet,
			network: networkStatus(state.address, state.networkPassphrase),
			problem: problemOf(state),
			walletPrompt,
			choosing,
			connect,
			switchWallet,
			ensureWallet,
			showWalletPrompt,
			dismissWalletPrompt,
			signTransaction,
		}),
		[
			state,
			watch,
			isPending,
			walletPrompt,
			choosing,
			connect,
			switchWallet,
			ensureWallet,
			showWalletPrompt,
			dismissWalletPrompt,
		],
	)

	return <WalletContext value={contextValue}>{children}</WalletContext>
}
