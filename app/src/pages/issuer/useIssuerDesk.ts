import { useMemo } from "react"
import { DEMO_ACCOUNTS, deployment, TUSDC } from "../../config/deployment"
import {
	type PositionData,
	useIsLiquidator,
	useWalletAssets,
} from "../../data/account"
import {
	approvedLiquidatorsIn,
	type ClaimData,
	useClaims,
	useEvents,
	useHolders,
	usePositions,
} from "../../data/activity"
import { useIssuer, useMarket, useOracle } from "../../data/protocol"
import { useWallet } from "../../hooks/useWallet"
import { viewPosition } from "../../lib/risk"
import { type Holder } from "../../lib/stellar"

export interface HolderRow {
	address: string
	holder?: Holder
	position?: PositionData
	/** 1e7 scale, undefined without a price */
	healthFactor?: bigint
}

const EMPTY_CLAIMS: ClaimData[] = []

const cmpBigDesc = (a: bigint, b: bigint) => (a > b ? -1 : a < b ? 1 : 0)

/** Everything the Issuer workspace reads, combined. */
export const useIssuerDesk = () => {
	const { address, watching } = useWallet()
	const issuer = useIssuer()
	const market = useMarket()
	const oracle = useOracle("ttbill")
	const positions = usePositions()
	const holders = useHolders()
	const events = useEvents()
	const claims = useClaims()
	const demoLiquidator = useIsLiquidator(DEMO_ACCOUNTS.liquidator)
	const wallet = useWalletAssets(address)

	const info = issuer.data?.info
	const params = issuer.data?.params
	const price = oracle.data?.ok ? oracle.data.detail.price : 0n

	const rows = useMemo((): HolderRow[] => {
		const byAddress = new Map<string, HolderRow>()
		for (const h of holders.data ?? []) {
			if (h.address === info?.issuer) continue
			byAddress.set(h.address, { address: h.address, holder: h })
		}
		for (const p of positions.data ?? []) {
			const row = byAddress.get(p.address) ?? { address: p.address }
			row.position = p
			byAddress.set(p.address, row)
		}
		for (const row of byAddress.values()) {
			const p = row.position
			if (p && params && price > 0n && p.debt > 0n) {
				row.healthFactor = viewPosition({
					collateral: p.collateral,
					debt: p.debt,
					price,
					maxLtvBps: params.max_ltv_bps,
					liqThresholdBps: params.liq_threshold_bps,
				}).healthFactor
			}
		}
		return [...byAddress.values()].sort(
			(a, b) =>
				cmpBigDesc(a.position?.debt ?? 0n, b.position?.debt ?? 0n) ||
				cmpBigDesc(
					a.position?.collateral ?? 0n,
					b.position?.collateral ?? 0n,
				) ||
				cmpBigDesc(a.holder?.balance ?? 0n, b.holder?.balance ?? 0n),
		)
	}, [holders.data, positions.data, info?.issuer, params, price])

	const liquidators = useMemo(() => {
		const list = new Set(approvedLiquidatorsIn(events.data ?? []))
		const demo = DEMO_ACCOUNTS.liquidator
		if (demo && demoLiquidator.data) list.add(demo)
		const fills = new Map<string, number>()
		for (const e of events.data ?? []) {
			if (e.contractId !== deployment.market || e.name !== "bid") continue
			const who = String(e.topics[1])
			fills.set(who, (fills.get(who) ?? 0) + 1)
		}
		return [...list].map((who) => ({
			address: who,
			fills: fills.get(who) ?? 0,
		}))
	}, [events.data, demoLiquidator.data])

	/** Times the bond paid a borrower's debt, and how much in total. */
	const bondDraws = useMemo(() => {
		let count = 0
		let total = 0n
		for (const e of events.data ?? []) {
			if (e.contractId !== deployment.registry || e.name !== "bond_drawn")
				continue
			count++
			total += BigInt(e.data.amount as bigint)
		}
		return { count, total }
	}, [events.data])

	return {
		address,
		watching,
		/** The connected wallet is the tTBILL issuer and can sign here */
		isIssuer: Boolean(address) && !watching && address === info?.issuer,
		issuer: issuer.data,
		market: market.data,
		oracle: oracle.data,
		price,
		rows,
		rowsLoading: holders.isPending || positions.isPending,
		liquidators,
		claims: claims.data ?? EMPTY_CLAIMS,
		bondDraws,
		usdc: wallet.data?.trustlines[TUSDC.code],
	}
}

export type IssuerDesk = ReturnType<typeof useIssuerDesk>
