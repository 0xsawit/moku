import { memo, useState } from "react"
import { ClockIcon } from "../../components/icons"
import { MarketBar } from "../../components/shell/MarketBar"
import { HeroStat, Money } from "../../components/ui/Stats"
import { AddressChip } from "../../components/ui/Token"
import { keys } from "../../data/protocol"
import { useTx } from "../../data/useTx"
import { useNow } from "../../hooks/useNow"
import { useReveal } from "../../hooks/useReveal"
import { auctionPrice } from "../../lib/auction"
import {
	formatBps,
	formatDuration,
	formatHealth,
	formatPrice,
	formatToken,
	formatUsd,
	shortAddr,
} from "../../lib/format"
import { formatSpan } from "../../lib/oracle"
import { healthTone } from "../../lib/risk"
import { HF_SCALE } from "../../lib/units"
import { AuctionChart } from "./AuctionChart"
import { BidActions } from "./BidActions"
import styles from "./Liquidate.module.css"
import {
	type Liquidator,
	type Watch,
	type WatchRow,
	useLiquidator,
} from "./useLiquidator"

const dash = "—"

const BADGE: Record<Watch, string> = {
	"In auction": "b-gold",
	"In redemption": "b-info",
	Frozen: "b-info",
	Liquidatable: "b-bad",
	Watch: "b-warn",
	Healthy: "b-ok",
}

const marketStats = (l: Liquidator) => {
	const p = l.params
	return [
		{
			label: "Oracle price",
			value: l.priceOk ? `${formatPrice(l.price)} USDC` : "Unavailable",
			tone: l.priceOk ? undefined : ("bad" as const),
		},
		{
			label: "Liq. threshold",
			value: p ? formatBps(p.liq_threshold_bps, 0) : dash,
		},
		{
			label: "Bonus ramp",
			value: p ? `0 – ${formatBps(p.max_bonus_bps, 0)}` : dash,
		},
		{
			label: "Auction window",
			value: p ? formatSpan(Number(p.auction_window_secs)) : dash,
		},
	]
}

const LiveAuction = ({
	l,
	row,
}: {
	l: Liquidator
	row: WatchRow | undefined
}) => {
	const { run, busy } = useTx()
	const p = row?.position
	const a = p?.auction
	const params = l.params
	const now = useNow(1000, Boolean(a))

	if (!p || !a || !params)
		return (
			<section className={`glass ${styles.section}`}>
				<div className={styles.head}>
					<h2 className="panel-title">Live auction</h2>
					<span className="badge b-dim">None running</span>
				</div>
				<p className="small muted">
					Start a Dutch auction from the table below when health drops under
					1.00. Only issuer-approved wallets can bid.
				</p>
			</section>
		)

	const end = Number(a.end)
	const left = end - now
	const recovered =
		row.healthFactor !== undefined && row.healthFactor >= HF_SCALE
	const floor = auctionPrice(l.fairPrice, params.max_bonus_bps)
	const stalled = a.paused || !l.priceOk
	const expire = () =>
		run({
			label: recovered ? "Close the auction" : "Send to redemption",
			contract: "market",
			build: ({ market }) => market.expire_auction({ borrower: p.address }),
			invalidate: [keys.position(p.address), keys.claims, keys.market],
		})
	const toggleClock = () =>
		run({
			label: a.paused ? "Resume the auction" : "Pause the auction",
			contract: "market",
			build: ({ market }) =>
				a.paused
					? market.resume_auction({ borrower: p.address })
					: market.pause_auction({ borrower: p.address }),
			invalidate: [keys.position(p.address)],
		})

	return (
		<section className={`glass ${styles.section}`}>
			<div className={styles.head}>
				<h2 className="panel-title">Live auction</h2>
				<span
					className={`badge ${a.paused ? "b-info" : left > 0 ? "b-gold" : "b-bad"}`}
				>
					<ClockIcon size={13} />
					{a.paused
						? "Paused"
						: left > 0
							? `${formatDuration(left)} left`
							: "Window ended"}
				</span>
			</div>
			<div className={styles.auction}>
				<AddressChip address={p.address} />
				<div className={styles.auctionStats}>
					<div>
						<div className="small dim">Health</div>
						<div
							className={`mono ${row.healthFactor !== undefined ? healthTone(row.healthFactor) : ""}`}
						>
							{row.healthFactor !== undefined
								? formatHealth(row.healthFactor)
								: dash}
						</div>
					</div>
					<div>
						<div className="small dim">Debt</div>
						<div className="mono">{formatToken(p.debt)} USDC</div>
					</div>
					<div>
						<div className="small dim">Collateral</div>
						<div className="mono">{formatToken(p.collateral)} tTBILL</div>
					</div>
					<div>
						<div className="small dim">
							Max repay ({formatBps(params.close_factor_bps, 0)})
						</div>
						<div className="mono">
							{formatToken(a.max_repay - a.repaid)} USDC
						</div>
					</div>
				</div>
			</div>
			{!stalled && (
				<div className={styles.chart}>
					<div className={styles.chartHead}>
						<span className="small muted">
							Price per tTBILL · Dutch auction
						</span>
						<span className="mono small">
							start {formatPrice(l.fairPrice)} → floor {formatPrice(floor)}
						</span>
					</div>
					<AuctionChart
						price={l.fairPrice}
						maxBonusBps={params.max_bonus_bps}
						start={Number(a.start)}
						end={end}
						now={now}
					/>
				</div>
			)}
			{stalled && !recovered && (
				<div className={styles.expire}>
					<span className="small muted">
						{!a.paused
							? "Nobody can bid without a safe price. Anyone can stop the clock."
							: l.priceOk
								? "Bids are possible again. Anyone can restart the auction with a full window."
								: "The auction waits for a safe price."}
					</span>
					<button
						type="button"
						className="btn btn-md"
						disabled={busy || (a.paused && !l.priceOk)}
						onClick={() => void toggleClock()}
					>
						{a.paused ? "Resume auction" : "Pause auction"}
					</button>
				</div>
			)}
			{(recovered || (left <= 0 && !stalled)) && (
				<div className={styles.expire}>
					<span className="small muted">
						{recovered
							? "The position is healthy again. Anyone can close the auction."
							: "Nobody filled the auction. Anyone can route collateral to the issuer redemption queue."}
					</span>
					<button
						type="button"
						className="btn btn-md"
						disabled={busy}
						onClick={() => void expire()}
					>
						{recovered ? "Close auction" : "Send to redemption"}
					</button>
				</div>
			)}
			<p className="small dim">
				Bonus ramps to {formatBps(params.max_bonus_bps, 0)} over{" "}
				{formatSpan(Number(params.auction_window_secs))}. Unfilled auctions move
				to the <a href="#queue">redemption queue</a>.
			</p>
		</section>
	)
}

const Positions = memo(
	({
		l,
		selected,
		onSelect,
	}: {
		l: Liquidator
		selected: string | undefined
		onSelect: (address: string) => void
	}) => {
		const { run, busy } = useTx()
		const revealRows = useReveal(!l.rowsLoading || l.rows.length > 0)
		const start = (borrower: string) =>
			run({
				label: `Start auction for ${shortAddr(borrower)}`,
				contract: "market",
				build: ({ market }) =>
					market.start_auction({ keeper: l.address ?? "", borrower }),
				invalidate: [keys.position(borrower)],
			}).then((outcome) => {
				if (outcome.ok) onSelect(borrower)
			})

		return (
			<section className="glass panel-table">
				<div className="panel-head">
					<h2 className="panel-title">Positions to watch</h2>
					<span className="small dim">Anyone can start an auction</span>
				</div>
				<div className="table-scroll">
					<table className="tbl">
						<thead>
							<tr>
								<th className="cap">Wallet</th>
								<th className="cap r">Health</th>
								<th className="cap r">Debt</th>
								<th className="cap r">Collateral</th>
								<th className="cap">Status</th>
								<th className="cap r">Action</th>
							</tr>
						</thead>
						<tbody className={revealRows}>
							{l.rows.length === 0 && (
								<tr>
									<td colSpan={6} className="empty">
										{l.rowsLoading ? "Loading positions…" : "No open borrows."}
									</td>
								</tr>
							)}
							{l.rows.map(({ position: p, healthFactor: hf, watch }) => (
								<tr
									key={p.address}
									className={
										selected === p.address ? styles.selected : undefined
									}
								>
									<td>
										<AddressChip address={p.address} />
									</td>
									<td
										className={`mono r ${hf !== undefined ? healthTone(hf) : ""}`}
									>
										{hf !== undefined ? formatHealth(hf) : dash}
									</td>
									<td className="mono r">{formatToken(p.debt)}</td>
									<td className="mono r">{formatToken(p.collateral)}</td>
									<td>
										<span className={`badge ${BADGE[watch]}`}>{watch}</span>
									</td>
									<td className="r">
										{watch === "In auction" ? (
											<button
												type="button"
												className="btn btn-sm"
												onClick={() => onSelect(p.address)}
											>
												View
											</button>
										) : watch === "Liquidatable" ? (
											<button
												type="button"
												className="btn btn-sm btn-gold"
												disabled={busy}
												onClick={() => void start(p.address)}
											>
												Start auction
											</button>
										) : (
											<span className="dim">{dash}</span>
										)}
									</td>
								</tr>
							))}
						</tbody>
					</table>
				</div>
			</section>
		)
	},
)

const Queue = ({ l }: { l: Liquidator }) => {
	const { run, busy } = useTx()
	const now = useNow(1000, l.claims.length > 0)
	const deadline = Number(l.params?.settle_deadline_secs ?? 0n)
	return (
		<section id="queue" className={`glass ${styles.section}`}>
			<div className={styles.head}>
				<h2 className="panel-title">Redemption queue</h2>
				<span className="small dim">
					NAV − {l.params ? formatBps(l.params.redemption_fee_bps, 1) : "0.5%"}{" "}
					· {formatSpan(deadline)} settle deadline
				</span>
			</div>
			{l.claims.length === 0 && (
				<span className="small muted">
					No collateral waiting for redemption. Overdue claims can be force
					settled from the issuer bond.
				</span>
			)}
			{l.claims.map(({ claim, quote }) => {
				const left = Number(claim.created) + deadline - now
				return (
					<div key={String(claim.id)} className={styles.claim}>
						<AddressChip address={claim.borrower} />
						<span className="mono">{formatToken(claim.remaining)} tTBILL</span>
						{quote !== undefined && (
							<span className="mono small dim">≈ {formatUsd(quote)}</span>
						)}
						{left > 0 ? (
							<span className="badge b-info">
								Redeeming · {formatDuration(left)} left
							</span>
						) : (
							<button
								type="button"
								className="btn btn-sm"
								disabled={busy || !l.address || l.watching}
								onClick={() =>
									void run({
										label: `Force settle claim #${claim.id}`,
										contract: "queue",
										build: ({ queue }) =>
											queue.force_settle({ claim_id: claim.id }),
										invalidate: [
											keys.claims,
											keys.market,
											keys.issuer,
											keys.positions,
										],
									})
								}
							>
								Force settle from bond
							</button>
						)}
					</div>
				)
			})}
		</section>
	)
}

const LiquidatePage = () => {
	const l = useLiquidator()
	const [picked, setPicked] = useState<string>()
	const selected =
		l.auctions.find((r) => r.position.address === picked) ?? l.auctions[0]
	let liquidatable = 0
	let near = 0
	for (const r of l.rows) {
		if (r.watch === "Liquidatable") liquidatable++
		else if (r.watch === "Watch") near++
	}

	return (
		<>
			<MarketBar stats={marketStats(l)} />
			<section className={`glass ${styles.hero}`}>
				<HeroStat
					label="Liquidatable now"
					tone={liquidatable > 0 ? "bad" : undefined}
					value={String(liquidatable + l.auctions.length)}
				/>
				<HeroStat
					label="Near threshold"
					tone={near > 0 ? "warn" : undefined}
					value={String(near)}
				/>
				<HeroStat
					label="Your USDC"
					value={
						l.address ? <Money text={formatUsd(l.usdc?.balance ?? 0n)} /> : dash
					}
				/>
			</section>
			<div className="columns">
				<div className="col-main">
					<LiveAuction l={l} row={selected} />
					<Positions
						l={l}
						selected={selected?.position.address}
						onSelect={setPicked}
					/>
					<Queue l={l} />
				</div>
				<BidActions key={selected?.position.address} l={l} row={selected} />
			</div>
		</>
	)
}

export default LiquidatePage
