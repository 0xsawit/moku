import { useMemo } from "react"
import { TUSDC, deployment } from "../../config/deployment"
import { useSupplier, useWalletAssets } from "../../data/account"
import { useEvents } from "../../data/activity"
import { useIssuer, useMarket } from "../../data/protocol"
import { useWallet } from "../../hooks/useWallet"
import { SHARE_PRICE_SCALE } from "../../lib/units"

/**
 * Net tUSDC a lender put in (supplied minus withdrawn), from the market's
 * events. Undefined when there are none, e.g. mkUSDC received by transfer.
 */
const useNetDeposited = (address: string | undefined) => {
	const events = useEvents(Boolean(address))
	return useMemo(() => {
		if (!address || !events.data) return undefined
		let net = 0n
		let seen = false
		for (const e of events.data) {
			if (e.contractId !== deployment.market || e.topics[0] !== address)
				continue
			if (e.name === "supply") {
				net += BigInt(e.data.amount as bigint)
				seen = true
			} else if (e.name === "withdraw_supply") {
				net -= BigInt(e.data.amount as bigint)
				seen = true
			}
		}
		return seen ? net : undefined
	}, [address, events.data])
}

/** Everything the Lend workspace reads, combined. */
export const useLender = () => {
	const { address, watching } = useWallet()
	const market = useMarket()
	const issuer = useIssuer()
	const supplier = useSupplier(address)
	const wallet = useWalletAssets(address)
	const netDeposited = useNetDeposited(address)

	const m = market.data
	const shares = supplier.data?.shares ?? 0n
	const value =
		m && m.totalShares > 0n ? (shares * m.totalAssets) / m.totalShares : 0n
	const earned =
		netDeposited !== undefined && shares > 0n ? value - netDeposited : undefined

	return {
		address,
		watching,
		market: m,
		issuer: issuer.data,
		usdc: wallet.data?.trustlines[TUSDC.code],
		/** mkUSDC held */
		shares,
		/** Their tUSDC value now */
		value,
		earned,
		sharePrice: m?.sharePrice ?? SHARE_PRICE_SCALE,
	}
}

export type Lender = ReturnType<typeof useLender>
