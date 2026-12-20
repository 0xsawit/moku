import { useMemo } from "react"
import { TTBILL, TUSDC } from "../../config/deployment"
import {
	type PositionData,
	useIsLiquidator,
	useWalletAssets,
} from "../../data/account"
import { type ClaimData, useClaims, usePositions } from "../../data/activity"
import {
	useCollateralPrice,
	useFairPrice,
	useIssuer,
	useMarket,
} from "../../data/protocol"
import { useWallet } from "../../hooks/useWallet"
import { viewPosition } from "../../lib/risk"
import { HF_SCALE } from "../../lib/units"

/** Below this health factor (1e7 scale) a position is worth watching. */
export const WATCH_HF = (HF_SCALE * 115n) / 100n

export type Watch =
	| "In auction"
	| "In redemption"
	| "Frozen"
	| "Liquidatable"
	| "Watch"
	| "Healthy"

export interface WatchRow {
	position: PositionData
	healthFactor?: bigint
	watch: Watch
}

const RANK: Record<Watch, number> = {
	"In auction": 0,
	Liquidatable: 1,
	Watch: 2,
	Frozen: 3,
	"In redemption": 4,
	Healthy: 5,
}

const EMPTY_CLAIMS: ClaimData[] = []

const cmpBigAsc = (a: bigint, b: bigint) => (a < b ? -1 : a > b ? 1 : 0)

/** Everything the Liquidate workspace reads, combined. */
export const useLiquidator = () => {
	const { address, watching } = useWallet()
	const market = useMarket()
	const issuer = useIssuer()
	const oracle = useCollateralPrice()
	const fair = useFairPrice()
	const positions = usePositions()
	const claims = useClaims()
	const approved = useIsLiquidator(address)
	const wallet = useWalletAssets(address)
	const params = issuer.data?.params
	const price = oracle.price

	const rows = useMemo((): WatchRow[] => {
		const list = (positions.data ?? [])
			.filter((p) => p.debt > 0n || p.status !== "Active")
			.map((position): WatchRow => {
				const healthFactor =
					params && price > 0n
						? viewPosition({
								collateral: position.collateral,
								debt: position.debt,
								price,
								maxLtvBps: params.max_ltv_bps,
								liqThresholdBps: params.liq_threshold_bps,
							}).healthFactor
						: undefined
				const watch: Watch =
					position.status === "InAuction"
						? "In auction"
						: position.status === "InRedemption"
							? "In redemption"
							: position.frozen
								? "Frozen"
								: healthFactor !== undefined && healthFactor < HF_SCALE
									? "Liquidatable"
									: healthFactor !== undefined && healthFactor < WATCH_HF
										? "Watch"
										: "Healthy"
				return { position, healthFactor, watch }
			})
		return list.sort(
			(a, b) =>
				RANK[a.watch] - RANK[b.watch] ||
				cmpBigAsc(a.healthFactor ?? 0n, b.healthFactor ?? 0n),
		)
	}, [positions.data, params, price])

	const auctions = useMemo(() => rows.filter((r) => r.position.auction), [rows])

	return {
		address,
		watching,
		market: market.data,
		params,
		price,
		fairPrice: price > 0n ? (fair.data ?? price) : 0n,
		priceOk: price > 0n,
		rows,
		rowsLoading: positions.isPending,
		auctions,
		claims: claims.data ?? EMPTY_CLAIMS,
		isLiquidator: approved.data === true,
		usdc: wallet.data?.trustlines[TUSDC.code],
		tbill: wallet.data?.trustlines[TTBILL.code],
	}
}

export type Liquidator = ReturnType<typeof useLiquidator>
