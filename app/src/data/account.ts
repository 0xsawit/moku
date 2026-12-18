import { useQuery } from "@tanstack/react-query"
import { type Auction, type PositionStatus } from "credit-market"
import { deployment, TTBILL, TUSDC } from "../config/deployment"
import { view } from "../lib/call"
import { reader } from "../lib/contracts"
import { fetchWalletAssets } from "../lib/stellar"
import { keys, REFRESH } from "./protocol"

// ------------------------------------------------------------ borrower

export interface PositionData {
	address: string
	/** tTBILL locked */
	collateral: bigint
	/** tUSDC owed with interest up to now (frozen debt while in redemption) */
	debt: bigint
	status: PositionStatus["tag"]
	frozen: boolean
	claimId: bigint
	/** Set while the position is in a Dutch auction */
	auction?: Auction
	/** tUSDC surplus waiting in `claim_surplus` */
	unclaimed: bigint
}

/**
 * One borrower's position. Uses `position` + `debt_of` rather than
 * `account`, which fails whenever the oracle refuses a price; the risk
 * numbers are derived from the price in the UI (lib/risk.ts).
 */
export const fetchPosition = async (address: string): Promise<PositionData> => {
	const m = reader.market
	const [position, debt, unclaimed] = await Promise.all([
		view(m.position({ who: address }), "market"),
		view(m.debt_of({ who: address }), "market"),
		view(m.unclaimed({ who: address }), "market"),
	])
	const auction =
		position.status.tag === "InAuction"
			? await view(m.auction({ borrower: address }), "market")
			: undefined
	return {
		address,
		collateral: position.collateral,
		debt,
		status: position.status.tag,
		frozen: position.frozen,
		claimId: position.claim_id,
		auction,
		unclaimed,
	}
}

export const usePosition = (address: string | undefined) =>
	useQuery({
		queryKey: keys.position(address ?? ""),
		enabled: Boolean(address),
		refetchInterval: REFRESH.fast,
		queryFn: () => fetchPosition(address ?? ""),
	})

// ------------------------------------------------------------ wallet

/** XLM, tTBILL and USDC of a wallet, with trustline state. */
export const useWalletAssets = (address: string | undefined) =>
	useQuery({
		queryKey: keys.wallet(address ?? ""),
		enabled: Boolean(address),
		refetchInterval: REFRESH.normal,
		queryFn: () => fetchWalletAssets(address ?? "", [TTBILL, TUSDC]),
	})

// ------------------------------------------------------------ lender

export interface SupplierData {
	/** mkUSDC held */
	shares: bigint
}

export const useSupplier = (address: string | undefined) =>
	useQuery({
		queryKey: keys.supplier(address ?? ""),
		enabled: Boolean(address),
		refetchInterval: REFRESH.fast,
		queryFn: async (): Promise<SupplierData> => ({
			shares: await view(
				reader.market.balance({ account: address ?? "" }),
				"market",
			),
		}),
	})

// ------------------------------------------------------------ liquidator

/** Whether the issuer approved `address` to bid in auctions. */
export const useIsLiquidator = (address: string | undefined) =>
	useQuery({
		queryKey: keys.liquidator(address ?? ""),
		enabled: Boolean(address),
		refetchInterval: REFRESH.slow,
		queryFn: () =>
			view(
				reader.registry.is_liquidator({
					asset: deployment.ttbill,
					who: address ?? "",
				}),
				"registry",
			),
	})
