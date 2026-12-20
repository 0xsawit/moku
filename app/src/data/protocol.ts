import { useQuery } from "@tanstack/react-query"
import { type MarketState, type RateModel } from "credit-market"
import { type AssetCfg, type PriceDetail } from "guard-oracle"
import { type IssuerInfo, type RiskParams } from "issuer-registry"
import { deployment, ORACLE_ASSET } from "../config/deployment"
import { view } from "../lib/call"
import { reader } from "../lib/contracts"
import { borrowAprBps, supplyAprBps } from "../lib/rates"
import { BPS, INDEX_SCALE, SHARE_PRICE_SCALE } from "../lib/units"

/** Query keys, so a transaction can refresh exactly what it changed. */
export const keys = {
	market: ["market"] as const,
	issuer: ["issuer"] as const,
	oracle: (asset: keyof typeof ORACLE_ASSET) => ["oracle", asset] as const,
	position: (address: string) => ["position", address] as const,
	supplier: (address: string) => ["supplier", address] as const,
	wallet: (address: string) => ["wallet", address] as const,
	allWallets: ["wallet"] as const,
	liquidator: (address: string) => ["liquidator", address] as const,
	positions: ["position"] as const,
	events: ["events"] as const,
	claims: ["claims"] as const,
	holders: ["holders"] as const,
}

/** How often live data refreshes on its own. */
export const REFRESH = { fast: 15_000, normal: 30_000, slow: 60_000 }

// ------------------------------------------------------------ market

export interface MarketData {
	state: MarketState
	rateModel: RateModel
	paused: boolean
	/** tUSDC borrowed, with interest up to now */
	totalDebt: bigint
	/** What suppliers own: cash + debt + debt in redemption - reserves */
	totalAssets: bigint
	/** tUSDC that can leave right now (cash - reserves) */
	available: bigint
	/** mkUSDC in circulation */
	totalShares: bigint
	/** tUSDC per mkUSDC, 1e12 scale */
	sharePrice: bigint
	utilizationBps: number
	borrowAprBps: number
	supplyAprBps: number
}

const ceilDiv = (a: bigint, b: bigint) => (a + b - 1n) / b

/**
 * The market's pool state. `state()` is already accrued to now; debt,
 * utilization and rates are derived here with the contract's own formulas
 * instead of four more simulations.
 */
export const useMarket = () =>
	useQuery({
		queryKey: keys.market,
		refetchInterval: REFRESH.fast,
		queryFn: async (): Promise<MarketData> => {
			const m = reader.market
			const [state, rateModel, paused, totalShares] = await Promise.all([
				view(m.state(), "market"),
				view(m.rate_model(), "market"),
				view(m.paused(), "market"),
				view(m.total_supply(), "market"),
			])
			const totalDebt = ceilDiv(
				state.total_debt_shares * state.borrow_index,
				INDEX_SCALE,
			)
			const totalAssets =
				state.cash + totalDebt + state.in_redemption - state.reserves
			const out = totalDebt + state.in_redemption
			const utilizationBps =
				totalAssets > 0n
					? Math.min(10_000, Number((out * BPS) / totalAssets))
					: 0
			return {
				state,
				rateModel,
				paused,
				totalDebt,
				totalAssets,
				available: state.cash - state.reserves,
				totalShares,
				sharePrice:
					totalShares > 0n
						? (totalAssets * SHARE_PRICE_SCALE) / totalShares
						: SHARE_PRICE_SCALE,
				utilizationBps,
				borrowAprBps: borrowAprBps(utilizationBps, rateModel),
				supplyAprBps: supplyAprBps(utilizationBps, rateModel),
			}
		},
	})

// ------------------------------------------------------------ issuer

export interface IssuerData {
	info: IssuerInfo
	params: RiskParams
	/** tUSDC in the issuer bond */
	bond: bigint
	/** Registered, active and bonded at least `min_bond` */
	bondOk: boolean
}

export const useIssuer = () =>
	useQuery({
		queryKey: keys.issuer,
		refetchInterval: REFRESH.normal,
		queryFn: async (): Promise<IssuerData> => {
			const r = reader.registry
			const asset = deployment.ttbill
			const [info, params, bond, bondOk] = await Promise.all([
				view(r.issuer_info({ asset }), "registry"),
				view(r.risk_params({ asset }), "registry"),
				view(r.bond_balance({ asset }), "registry"),
				view(r.bond_ok({ asset }), "registry"),
			])
			return { info, params, bond, bondOk }
		},
	})

// ------------------------------------------------------------ oracle

export interface OracleData {
	detail: PriceDetail
	cfg: AssetCfg
	/** The guarded price is usable (no error, above zero) */
	ok: boolean
}

/**
 * Everything behind one asset's guarded price. For tTBILL, `detail.price`
 * is the price in USDC the market uses; 0 with `detail.error` when refused.
 */
export const useOracle = (asset: keyof typeof ORACLE_ASSET) =>
	useQuery({
		queryKey: keys.oracle(asset),
		refetchInterval: REFRESH.fast,
		queryFn: async (): Promise<OracleData> => {
			const o = reader.oracle
			const key = ORACLE_ASSET[asset]
			const [detail, cfg] = await Promise.all([
				view(o.price_detail({ asset: key }), "oracle"),
				view(o.asset_cfg({ asset: key }), "oracle"),
			])
			return { detail, cfg, ok: detail.error === 0 && detail.price > 0n }
		},
	})

/** The tTBILL price the market uses (14 dp, in USDC), or 0n while refused. */
export const useCollateralPrice = () => {
	const oracle = useOracle("ttbill")
	return {
		...oracle,
		price: oracle.data?.ok ? oracle.data.detail.price : 0n,
	}
}

/** The price bids pay out at: the guarded price before the closed-market haircut. */
export const useFairPrice = () =>
	useQuery({
		queryKey: [...keys.oracle("ttbill"), "fair"],
		refetchInterval: REFRESH.fast,
		queryFn: async () =>
			(
				await view(
					reader.oracle.liquidation_price({ asset: ORACLE_ASSET.ttbill }),
					"oracle",
				)
			).fair,
	})
