import { useState } from "react"
import {
	PlusIcon,
	ShieldIcon,
	SnowflakeIcon,
	UndoIcon,
} from "../../components/icons"
import { MarketBar } from "../../components/shell/MarketBar"
import { AddressPrompt } from "../../components/ui/AddressPrompt"
import { HeroStat, Money } from "../../components/ui/Stats"
import { AddressChip } from "../../components/ui/Token"
import { deployment, TTBILL } from "../../config/deployment"
import { type PositionData } from "../../data/account"
import { keys } from "../../data/protocol"
import { useTx } from "../../data/useTx"
import { useNotification } from "../../hooks/useNotification"
import { useNow } from "../../hooks/useNow"
import {
	formatBps,
	formatDuration,
	formatHealth,
	formatPrice,
	formatRatio,
	formatToken,
	formatTokenWhole,
	formatUsd,
	timeAgo,
} from "../../lib/format"
import { navSource } from "../../lib/oracle"
import { healthTone } from "../../lib/risk"
import { fetchWalletAssets, setTrustlineAuthorized } from "../../lib/stellar"
import { ClawbackModal } from "./ClawbackModal"
import styles from "./Issuer.module.css"
import { IssuerActions } from "./IssuerActions"
import { type HolderRow, type IssuerDesk, useIssuerDesk } from "./useIssuerDesk"

const dash = "—"

const marketStats = (d: IssuerDesk) => {
	const cfg = d.oracle?.cfg
	const source = cfg && navSource(cfg)
	const nav = d.oracle?.detail.readings.find((r) => r.id === source?.id)
	let allowlisted = 0
	let frozen = 0
	for (const r of d.rows) {
		if (r.holder?.authorized) allowlisted++
		if (r.position?.frozen) frozen++
	}
	return [
		{
			label: "NAV / share",
			value:
				nav?.price !== undefined
					? `${formatPrice(nav.price)} · ${timeAgo(Number(nav.timestamp))}`
					: dash,
		},
		{
			label: "tTBILL in Moku",
			value: d.market
				? formatTokenWhole(d.market.state.booked_collateral)
				: dash,
		},
		{
			label: "Borrowed against it",
			value: d.market ? `${formatTokenWhole(d.market.totalDebt)} USDC` : dash,
		},
		{
			label: "Supply APR",
			value: d.market ? formatBps(d.market.supplyAprBps) : dash,
		},
		{
			label: "Allowlisted",
			value: `${allowlisted} wallet${allowlisted === 1 ? "" : "s"}`,
		},
		{
			label: "Frozen",
			value: `${frozen} wallet${frozen === 1 ? "" : "s"}`,
			tone: frozen > 0 ? ("warn" as const) : undefined,
		},
	]
}

const BondHero = ({ d }: { d: IssuerDesk }) => {
	const bond = d.issuer?.bond ?? 0n
	const debt = d.market?.totalDebt ?? 0n
	return (
		<section className={`glass ${styles.hero}`}>
			<HeroStat
				label="Bond balance"
				tone={d.issuer && !d.issuer.bondOk ? "bad" : undefined}
				value={d.issuer ? <Money text={formatUsd(bond)} /> : dash}
			/>
			<HeroStat
				label="Debt against tTBILL"
				value={d.market ? <Money text={formatUsd(debt)} /> : dash}
			/>
			<HeroStat
				label="Debt covered by bond"
				tone="gold"
				value={
					!d.issuer || !d.market
						? dash
						: debt === 0n
							? "100%"
							: formatRatio(Math.min(1, Number(bond) / Number(debt)))
				}
			/>
			<div className={`inset ${styles.heroNote}`}>
				<span className="gold">
					<ShieldIcon />
				</span>
				<span>
					After a clawback, the bond repays the borrower's debt so USDC
					suppliers lose nothing. Minimum bond:{" "}
					{d.issuer ? formatTokenWhole(d.issuer.params.min_bond) : dash} USDC.
					tTBILL flags: AUTH_REQUIRED · AUTH_REVOCABLE · CLAWBACK_ENABLED.
				</span>
			</div>
		</section>
	)
}

const statusOf = (row: HolderRow): { label: string; badge: string } => {
	if (row.position?.frozen) return { label: "Frozen", badge: "b-info" }
	if (!row.holder) return { label: "No trustline", badge: "b-dim" }
	if (row.holder.authorized) return { label: "Allowlisted", badge: "b-ok" }
	if ((row.position?.collateral ?? 0n) > 0n)
		return { label: "Deauthorized", badge: "b-bad" }
	return { label: "Requested", badge: "b-warn" }
}

const Holders = ({
	d,
	onClawback,
}: {
	d: IssuerDesk
	onClawback: (p: PositionData) => void
}) => {
	const { run, track, busy } = useTx()
	const { addNotification } = useNotification()
	const [adding, setAdding] = useState(false)
	const inMoku = d.rows.filter((r) => r.position).length

	const authorize = (trustor: string) =>
		track(
			`Allowlist ${trustor.slice(0, 4)}…`,
			async (issuer, sign) => ({
				value: undefined,
				hash: await setTrustlineAuthorized(issuer, TTBILL, trustor, true, sign),
			}),
			[keys.holders, keys.wallet(trustor)],
		)

	const setFrozen = (borrower: string, frozen: boolean) =>
		run({
			label: `${frozen ? "Freeze" : "Unfreeze"} ${borrower.slice(0, 4)}…`,
			contract: "market",
			build: ({ market }) => market.set_position_frozen({ borrower, frozen }),
			invalidate: [keys.position(borrower)],
		})

	const addToAllowlist = async (trustor: string) => {
		const assets = await fetchWalletAssets(trustor, [TTBILL])
		if (!assets.trustlines[TTBILL.code]?.exists) {
			addNotification(
				"That wallet has no tTBILL trustline yet. It has to add one first (the faucet does this).",
				"warning",
			)
			return false
		}
		return (await authorize(trustor)).ok
	}

	return (
		<section className="glass panel-table">
			<div className="panel-head">
				<h2 className="panel-title">
					tTBILL holders · {inMoku} in Moku of {d.rows.length}
				</h2>
				{d.isIssuer && (
					<button
						type="button"
						className="btn btn-md"
						onClick={() => setAdding(true)}
					>
						<PlusIcon />
						Add to allowlist
					</button>
				)}
			</div>
			<div className="table-scroll">
				<table className="tbl">
					<thead>
						<tr>
							<th className="cap">Wallet</th>
							<th className="cap">Status</th>
							<th className="cap r">Collateral</th>
							<th className="cap r">Debt</th>
							<th className="cap r">Health</th>
							<th className="cap r">Actions</th>
						</tr>
					</thead>
					<tbody>
						{d.rows.length === 0 && (
							<tr>
								<td colSpan={6} className="empty">
									{d.rowsLoading
										? "Loading holders…"
										: "No tTBILL holders yet."}
								</td>
							</tr>
						)}
						{d.rows.map((row) => {
							const status = statusOf(row)
							const p = row.position
							const hf = row.healthFactor
							return (
								<tr key={row.address}>
									<td>
										<AddressChip address={row.address} />
									</td>
									<td>
										<span className={`badge ${status.badge}`}>
											{status.label}
										</span>
									</td>
									<td className="mono r">
										{p ? formatToken(p.collateral) : dash}
									</td>
									<td className="mono r">{p ? formatToken(p.debt) : dash}</td>
									<td
										className={`mono r ${hf !== undefined ? healthTone(hf) : ""}`}
									>
										{hf !== undefined
											? formatHealth(hf)
											: p?.collateral
												? "∞"
												: dash}
									</td>
									<td className="r">
										{d.isIssuer ? (
											<span className={styles.actions}>
												{row.holder && !row.holder.authorized && !p?.frozen && (
													<button
														type="button"
														className="btn btn-sm"
														disabled={busy}
														onClick={() => void authorize(row.address)}
													>
														Approve
													</button>
												)}
												{p && !p.frozen && (
													<button
														type="button"
														className="btn btn-sm"
														disabled={busy}
														onClick={() => void setFrozen(row.address, true)}
													>
														<SnowflakeIcon size={14} />
														Freeze
													</button>
												)}
												{p?.frozen && (
													<>
														<button
															type="button"
															className="btn btn-sm"
															disabled={busy}
															onClick={() => void setFrozen(row.address, false)}
														>
															Unfreeze
														</button>
														{p.collateral > 0n && (
															<button
																type="button"
																className="btn btn-sm btn-danger-outline"
																disabled={busy}
																onClick={() => onClawback(p)}
															>
																<UndoIcon size={14} />
																Clawback
															</button>
														)}
													</>
												)}
											</span>
										) : (
											<span className="dim">{dash}</span>
										)}
									</td>
								</tr>
							)
						})}
					</tbody>
				</table>
			</div>
			<AddressPrompt
				open={adding}
				title="Add to allowlist"
				description="Authorizes the wallet's tTBILL trustline, so it can hold and post tTBILL in Moku. The wallet must have added the trustline already."
				confirmLabel="Allowlist wallet"
				busy={busy}
				onConfirm={addToAllowlist}
				onClose={() => setAdding(false)}
			/>
		</section>
	)
}

const Liquidators = ({ d }: { d: IssuerDesk }) => {
	const { run, busy } = useTx()
	const [adding, setAdding] = useState(false)
	const setAllowed = async (who: string, allowed: boolean) =>
		(
			await run({
				label: `${allowed ? "Approve" : "Revoke"} liquidator ${who.slice(0, 4)}…`,
				contract: "registry",
				build: ({ registry }) =>
					registry.set_liquidator({ asset: deployment.ttbill, who, allowed }),
				invalidate: [keys.events, keys.liquidator(who)],
			})
		).ok
	return (
		<section className={`glass ${styles.section}`}>
			<div className="panel-head" style={{ padding: 0 }}>
				<h2 className="panel-title">Approved liquidators</h2>
				{d.isIssuer && (
					<button
						type="button"
						className="btn btn-md"
						onClick={() => setAdding(true)}
					>
						<PlusIcon />
						Approve wallet
					</button>
				)}
			</div>
			<p className="small muted" style={{ margin: 0 }}>
				Only these wallets can buy collateral in a Moku auction. Anyone can
				start an auction.
			</p>
			<div className={styles.liquidators}>
				{d.liquidators.length === 0 && (
					<span className="small dim">No approved liquidators found.</span>
				)}
				{d.liquidators.map((l) => (
					<div key={l.address} className={`inset ${styles.liquidator}`}>
						<AddressChip address={l.address} />
						<span className="mono small dim">
							{l.fills} fill{l.fills === 1 ? "" : "s"}
						</span>
						{d.isIssuer && (
							<button
								type="button"
								className="btn btn-sm"
								disabled={busy}
								onClick={() => void setAllowed(l.address, false)}
							>
								Revoke
							</button>
						)}
					</div>
				))}
			</div>
			<AddressPrompt
				open={adding}
				title="Approve a liquidator"
				description="The wallet can then bid in Moku's Dutch auctions. It also needs an authorized tTBILL trustline to receive the collateral."
				confirmLabel="Approve liquidator"
				busy={busy}
				onConfirm={(who) => setAllowed(who, true)}
				onClose={() => setAdding(false)}
			/>
		</section>
	)
}

const Claims = ({ d }: { d: IssuerDesk }) => {
	const { run, busy } = useTx()
	const now = useNow(15_000, d.claims.length > 0)
	if (d.claims.length === 0) return null
	const deadline = Number(d.issuer?.params.settle_deadline_secs ?? 0n)
	return (
		<section className="glass panel-table">
			<div className="panel-head">
				<h2 className="panel-title">Redemption claims to settle</h2>
			</div>
			<div className="table-scroll">
				<table className="tbl">
					<thead>
						<tr>
							<th className="cap">Claim</th>
							<th className="cap">Borrower</th>
							<th className="cap r">tTBILL</th>
							<th className="cap r">You pay</th>
							<th className="cap r">Deadline</th>
							<th className="cap r">Action</th>
						</tr>
					</thead>
					<tbody>
						{d.claims.map(({ claim, quote }) => {
							const left = Number(claim.created) + deadline - now
							return (
								<tr key={String(claim.id)}>
									<td className="mono">#{String(claim.id)}</td>
									<td>
										<AddressChip address={claim.borrower} />
									</td>
									<td className="mono r">{formatToken(claim.amount)}</td>
									<td className="mono r">
										{quote !== undefined
											? `${formatToken(quote)} USDC`
											: "No NAV"}
									</td>
									<td className={`mono r ${left > 0 ? "" : "bad"}`}>
										{left > 0 ? formatDuration(left) : "Passed"}
									</td>
									<td className="r">
										<button
											type="button"
											className="btn btn-sm btn-gold"
											disabled={!d.isIssuer || busy || quote === undefined}
											onClick={() =>
												void run({
													label: `Settle claim #${claim.id}`,
													contract: "queue",
													build: ({ queue }) =>
														queue.settle({ claim_id: claim.id }),
													invalidate: [
														keys.claims,
														keys.market,
														keys.issuer,
														keys.positions,
														keys.allWallets,
													],
												})
											}
										>
											Settle
										</button>
									</td>
								</tr>
							)
						})}
					</tbody>
				</table>
			</div>
		</section>
	)
}

const IssuerPage = () => {
	const d = useIssuerDesk()
	const [clawback, setClawback] = useState<PositionData>()
	return (
		<>
			<MarketBar
				stats={marketStats(d)}
				subtitle={
					d.issuer ? `${d.issuer.info.name} · Issuer workspace` : undefined
				}
			/>
			<div className="columns">
				<div className="col-main">
					<BondHero d={d} />
					<Claims d={d} />
					<Holders d={d} onClawback={setClawback} />
					<Liquidators d={d} />
				</div>
				<IssuerActions d={d} />
			</div>
			<ClawbackModal
				position={clawback}
				bond={d.issuer?.bond ?? 0n}
				price={d.price}
				onClose={() => setClawback(undefined)}
			/>
		</>
	)
}

export default IssuerPage
