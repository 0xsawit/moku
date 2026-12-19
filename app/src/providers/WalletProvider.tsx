import { StrKey } from "@stellar/stellar-sdk"
import {
	onWalletChange,
	signTransaction,
} from "@stellar-scaffold/app-lib/wallet"
import { createContext, useEffect, useMemo, useState } from "react"

export interface WalletContextType {
	/** The connected wallet, or the watched account in watch mode */
	address?: string
	/** Read-only: `?watch=G…` shows that account without a wallet */
	watching: boolean
	isPending: boolean
	networkPassphrase?: string
	signTransaction: typeof signTransaction
}

export const WalletContext = createContext<WalletContextType>({
	isPending: true,
	watching: false,
	signTransaction,
})

/**
 * `?watch=G…` opens the app as that account, read-only, so anyone can look
 * at a demo position without a wallet. A connected wallet always wins.
 */
const watchedAddress = (): string | undefined => {
	const watch = new URLSearchParams(window.location.search).get("watch")
	return watch && StrKey.isValidEd25519PublicKey(watch) ? watch : undefined
}

export const WalletProvider = ({ children }: { children: React.ReactNode }) => {
	const [address, setAddress] = useState<string>()
	const [networkPassphrase, setNetworkPassphrase] = useState<string>()
	const [isPending, setIsPending] = useState(true)
	const [watch] = useState(watchedAddress)

	// Subscribe to wallet state. Gets values immediately and on every subsequent
	// change: connect, disconnect, and the wallet switching networks.
	useEffect(() => {
		return onWalletChange((state) => {
			setAddress(state.address)
			setNetworkPassphrase(state.networkPassphrase)
			setIsPending(false)
		})
	}, [])

	const contextValue = useMemo(
		() => ({
			address: address ?? watch,
			watching: !address && Boolean(watch),
			networkPassphrase,
			isPending,
			signTransaction,
		}),
		[address, watch, networkPassphrase, isPending],
	)

	return <WalletContext value={contextValue}>{children}</WalletContext>
}
