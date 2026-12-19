import { useQueries, useQuery } from "@tanstack/react-query"
import { type Redemption } from "credit-market"
import { useMemo } from "react"
import { type Claim } from "redemption-queue"
import { DEMO_ACCOUNTS, deployment, TTBILL } from "../config/deployment"
import { view } from "../lib/call"
import { reader } from "../lib/contracts"
import {
	fetchContractEvents,
	fetchHolders,
	type ContractEvent,
} from "../lib/stellar"
import { fetchPosition, type PositionData } from "./account"
import { keys, REFRESH } from "./protocol"

/**
 * Data the chain doesn't index: who has borrowed, which liquidators the
 * issuer approved, what prices were pushed. All of it is rebuilt from the
 * contracts' events (RPC keeps about a week) plus the demo accounts.
 */

export const useEvents = (enabled = true) =>
	useQuery({
		queryKey: keys.events,
		enabled,
		refetchInterval: REFRESH.slow,
		staleTime: REFRESH.normal,
		queryFn: () =>
			fetchContractEvents(
				[
					deployment.market,
					deployment.oracle,
					deployment.registry,
					deployment.queue,
				],
				deployment.deployed_at,
			),
	})

const isAccount = (value: unknown): value is string =>
	typeof value === "string" && value.startsWith("G")

/** Market events whose first topic is the borrower. */
const BORROWER_EVENTS = new Set([
	"collateral_in",
	"collateral_out",
	"borrow",
	"repay",
	"position_frozen",
	"auction_started",
	"bid",
	"auction_closed",
	"sent_to_redemption",
	"redemption_settled",
	"clawback_detected",
	"bad_debt",
])

export const borrowersIn = (events: ContractEvent[]): string[] => {
	const found = new Set<string>()
	for (const e of events) {
		if (e.contractId !== deployment.market || !BORROWER_EVENTS.has(e.name))
			continue
		if (isAccount(e.topics[0])) found.add(e.topics[0])
	}
	return [...found]
}

/** Liquidators the issuer approved and didn't revoke since. */
export const approvedLiquidatorsIn = (events: ContractEvent[]): string[] => {
	const allowed = new Map<string, boolean>()
	for (const e of events) {
		if (e.contractId !== deployment.registry || e.name !== "liquidator_set")
			continue
		const who = e.topics[1]
		if (isAccount(who)) allowed.set(who, e.data.allowed === true)
	}
	return [...allowed].filter(([, ok]) => ok).map(([who]) => who)
}

export interface PricePush {
	/** "ttbill" or "usdc" */
	asset: "ttbill" | "usdc" | "other"
	sourceId: number
	/** 14 dp, USD */
	price: bigint
	/** Unix seconds the publisher stamped */
	timestamp: number
	txHash: string
}

const assetKey = (value: unknown): PricePush["asset"] => {
	if (!Array.isArray(value)) return "other"
	if (value[0] === "Stellar" && value[1] === deployment.ttbill) return "ttbill"
	if (value[0] === "Other" && value[1] === "USDC") return "usdc"
	return "other"
}

/** Prices pushed by the issuer NAV and the push publishers, oldest first. */
export const pricePushesIn = (
	events: ContractEvent[],
	onlyAsset?: PricePush["asset"],
): PricePush[] => {
	const result: PricePush[] = []
	for (const e of events) {
		if (e.contractId !== deployment.oracle || e.name !== "price_pushed")
			continue
		const asset = assetKey(e.topics[0])
		if (onlyAsset && asset !== onlyAsset) continue
		result.push({
			asset,
			sourceId: Number(e.topics[1]),
			price: BigInt(e.data.price as bigint),
			timestamp: Number(e.data.timestamp),
			txHash: e.txHash,
		})
	}
	return result
}

// ------------------------------------------------------------ positions

const DEMO_BORROWERS = Object.entries(DEMO_ACCOUNTS)
	.filter(([name]) => name !== "liquidator")
	.map(([, address]) => address)

/**
 * Every position we know of that holds something or is mid-liquidation:
 * borrowers seen in events, the demo accounts and `extra` (the wallet).
 */
export const usePositions = (extra?: string) => {
	const events = useEvents()
	const candidates = useMemo(() => {
		const set = new Set([...DEMO_BORROWERS, ...borrowersIn(events.data ?? [])])
		if (extra) set.add(extra)
		return [...set].sort()
	}, [events.data, extra])

	return useQueries({
		queries: candidates.map((address) => ({
			queryKey: keys.position(address),
			refetchInterval: REFRESH.normal,
			queryFn: () => fetchPosition(address),
		})),
		combine: (results) => {
			const data: PositionData[] = []
			let anyPending = false
			let anySuccess = false
			for (const r of results) {
				if (r.isPending) anyPending = true
				if (r.isSuccess) anySuccess = true
				const p = r.data
				if (
					p &&
					(p.collateral > 0n ||
						p.debt > 0n ||
						p.status === "InAuction" ||
						p.status === "InRedemption")
				) {
					data.push(p)
				}
			}
			return {
				data,
				isPending: !anySuccess && anyPending,
			}
		},
	})
}

// ------------------------------------------------------------ redemption queue

export interface ClaimData {
	claim: Claim
	/** The market's record: debt the claim must cover */
	redemption?: Redemption
	/** tUSDC the issuer would pay now; undefined without a fresh NAV */
	quote?: bigint
}

export const useClaims = () =>
	useQuery({
		queryKey: keys.claims,
		refetchInterval: REFRESH.normal,
		queryFn: async (): Promise<ClaimData[]> => {
			const ids = await view(
				reader.queue.pending({ asset: deployment.ttbill }),
				"queue",
			)
			return Promise.all(
				ids.map(async (claim_id) => {
					const [claim, redemption, quote] = await Promise.all([
						view(reader.queue.claim({ claim_id }), "queue"),
						view(reader.market.redemption({ claim_id }), "market"),
						view(reader.queue.quote({ claim_id }), "queue").catch(
							() => undefined,
						),
					])
					return { claim, redemption, quote }
				}),
			)
		},
	})

// ------------------------------------------------------------ holders

/** tTBILL trustlines, from Horizon. */
export const useHolders = () =>
	useQuery({
		queryKey: keys.holders,
		refetchInterval: REFRESH.slow,
		queryFn: () => fetchHolders(TTBILL),
	})
