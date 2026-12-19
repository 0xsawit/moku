import { connectWallet } from "@stellar-scaffold/app-lib/wallet"
import { useState } from "react"
import { Link } from "react-router-dom"
import { GetStarted } from "../../components/onboarding/GetStarted"
import { MarketBar } from "../../components/shell/MarketBar"
import { AssetRow } from "../../components/ui/AssetRow"
import { Meter } from "../../components/ui/Meter"
import { Notice } from "../../components/ui/Notice"
import { HeroStat, Money } from "../../components/ui/Stats"
import { MOCK_FUND_YIELD_BPS } from "../../config/deployment"
import { keys } from "../../data/protocol"
import { useTx } from "../../data/useTx"
import {
	formatBps,
	formatHealth,
	formatPrice,
	formatRatio,
	formatToken,
	formatTokenWhole,
	formatUsd,
	timeAgo,
} from "../../lib/format"
import { describeOracle } from "../../lib/oracle"
import { HEALTH_COLOR, healthMeter, healthTone } from "../../lib/risk"
import { BPS, valueAt } from "../../lib/units"
import styles from "./Borrow.module.css"
import { BorrowActions, type BorrowTab } from "./BorrowActions"
import { useBorrower, type Borrower } from "./useBorrower"

const dash = "—"

const marketStats = (b: Borrower) => [
	{
		label: "Oracle price",
		value: b.oracle ? (b.priceOk ? formatPrice(b.price) : "Unavailable") : dash,
		tone: b.oracle && !b.priceOk ? ("bad" as const) : undefined,
	},
	{
		label: "tTBILL yield",
		value: `${formatBps(MOCK_FUND_YIELD_BPS)} mock`,
		tone: "ok" as const,
	},
	{
		label: "Borrow APR",
		value: b.market ? formatBps(b.market.borrowAprBps) : dash,
	},
	{
		label: "Utilization",
		value: b.market ? formatBps(b.market.utilizationBps, 1) : dash,
	},
	{
		label: "Available",
		value: b.market ? `${formatTokenWhole(b.market.available)} USDC` : dash,
	},
	{
		label: "Max LTV",
		value: b.params ? formatBps(b.params.max_ltv_bps, 0) : dash,
	},
]

/** Fund yield on the collateral minus interest on the debt, per year. */
const netRate = (b: Borrower) => {
	if (!b.view || !b.market) return undefined
	const earn = (b.view.collateralValue * BigInt(MOCK_FUND_YIELD_BPS)) / BPS
	const pay = ((b.position?.debt ?? 0n) * BigInt(b.market.borrowAprBps)) / BPS
	return earn - pay
}

const Hero = ({ b }: { b: Borrower }) => {
	const v = b.view
	const debt = b.position?.debt ?? 0n
	const connected = Boolean(b.address)
	const tone = v ? healthTone(v.healthFactor) : "none"
	const net = netRate(b)
	const priced = b.priceOk || (b.position?.collateral ?? 0n) === 0n
	return (
		<section className={`glass ${styles.hero}`}>
			<HeroStat
				label="Your collateral"
				value={
					connected && v && priced ? (
						<Money text={formatUsd(v.collateralValue)} />
					) : (
						dash
					)
				}
			/>
			<HeroStat
				label="Your debt"
				value={connected ? <Money text={formatUsd(debt)} /> : dash}
			/>
			<HeroStat
				label="Available to borrow"
				tone="gold"
				value={
					connected && v && priced ? (
						<Money text={formatUsd(v.available)} />
					) : (
						dash
					)
				}
			/>
			<div className="divider" />
			<Meter
				label="Borrow limit used"
				note={
					v && connected
						? `${formatTokenWhole(debt)} / ${formatTokenWhole(v.borrowLimit)}`
						: undefined
				}
				value={v && connected ? formatRatio(v.limitUsed) : dash}
				fill={v ? v.limitUsed : 0}
			/>
			<Meter
				label="Health factor"
				note={tone === "bad" ? "Below 1.00: liquidatable" : "Safe above 1.00"}
				noteTone={tone === "bad" ? "bad" : tone === "warn" ? "warn" : "ok"}
				value={v && connected ? formatHealth(v.healthFactor) : dash}
				fill={v && connected ? healthMeter(v.healthFactor) : 0}
				color={HEALTH_COLOR[tone]}
			/>
			<div className={styles.netRate}>
				<span className="cap">Net rate on your position</span>
				<div className={`inset ${styles.netPill}`}>
					<span
						className={`mono ${net !== undefined && net < 0n ? "bad" : "ok"}`}
					>
						{net === undefined || !connected
							? dash
							: `${net < 0n ? "−" : "+"}${formatUsd(net < 0n ? -net : net, 0)} / yr`}
					</span>
					<span className="mono small dim">
						{formatBps(MOCK_FUND_YIELD_BPS)} yield −{" "}
						{b.market ? formatBps(b.market.borrowAprBps) : dash} APR
					</span>
				</div>
			</div>
		</section>
	)
}

const StatusNotice = ({ b }: { b: Borrower }) => {
	const { run, busy } = useTx()
	const p = b.position
	if (!p) return null
	const notices = []
	if (p.status === "InAuction" && p.auction) {
		notices.push(
			<Notice
				key="auction"
				tone="bad"
				title="Your position is in a Dutch auction"
			>
				Approved liquidators can repay up to{" "}
				{formatToken(p.auction.max_repay - p.auction.repaid)} USDC of your debt
				for tTBILL at a growing bonus until{" "}
				{new Date(Number(p.auction.end) * 1000).toLocaleTimeString()}. Repaying
				now stops it.
			</Notice>,
		)
	}
	if (p.status === "InRedemption") {
		notices.push(
			<Notice
				key="redemption"
				tone="warn"
				title={`Your collateral is in the issuer's redemption queue (claim #${p.claimId})`}
			>
				The issuer buys it back at NAV and the payout repays your debt. Any
				surplus comes back to you.
			</Notice>,
		)
	}
	if (p.frozen) {
		notices.push(
			<Notice key="frozen" tone="bad" title="The issuer froze this position">
				You can still repay. Borrowing, withdrawing and liquidation are paused
				until the issuer lifts the freeze.
			</Notice>,
		)
	}
	if (p.unclaimed > 0n && b.address) {
		const to = b.address
		notices.push(
			<Notice
				key="surplus"
				tone="ok"
				title={`${formatToken(p.unclaimed)} USDC surplus is waiting for you`}
				action={
					<button
						type="button"
						className="btn btn-md"
						disabled={busy}
						onClick={() =>
							void run({
								label: "Claim surplus",
								contract: "market",
								build: ({ market }) => market.claim_surplus({ to }),
								invalidate: [keys.market, keys.position(to), keys.wallet(to)],
							})
						}
					>
						Claim
					</button>
				}
			>
				Left over after the redemption repaid your debt.
			</Notice>,
		)
	}
	return notices.length ? <>{notices}</> : null
}

const Positions = ({
	b,
	onAction,
}: {
	b: Borrower
	onAction: (tab: BorrowTab) => void
}) => {
	const collateral = b.position?.collateral ?? 0n
	const debt = b.position?.debt ?? 0n
	return (
		<section className={`glass ${styles.positions}`}>
			<h2 className="panel-title">Your positions</h2>
			{!b.address ? (
				<Notice
					title="Connect a wallet to see your position"
					action={
						<button
							type="button"
							className="btn btn-gold btn-md"
							onClick={() => void connectWallet()}
						>
							Connect wallet
						</button>
					}
				>
					Moku reads your tTBILL collateral and USDC debt straight from the
					market contract.
				</Notice>
			) : (
				<>
					<AssetRow
						highlight
						token="tTBILL"
						label="Supplied collateral"
						amount={`${formatToken(collateral)} tTBILL`}
						usd={
							b.priceOk ? formatUsd(valueAt(collateral, b.price)) : undefined
						}
						metrics={[
							{
								label: "Fund yield (mock)",
								value: formatBps(MOCK_FUND_YIELD_BPS),
								tone: "ok",
							},
							{
								label: "Oracle price",
								value: b.priceOk ? formatPrice(b.price) : "Unavailable",
								tone: b.priceOk ? undefined : "bad",
							},
							{
								label: "Max LTV",
								value: b.params ? formatBps(b.params.max_ltv_bps, 0) : dash,
							},
						]}
						action={
							<button
								type="button"
								className="btn btn-md"
								onClick={() =>
									onAction(collateral > 0n ? "Withdraw" : "Deposit")
								}
							>
								{collateral > 0n ? "Withdraw" : "Deposit"}
							</button>
						}
					/>
					<AssetRow
						token="USDC"
						label="Borrowed"
						amount={`${formatToken(debt)} USDC`}
						usd={formatUsd(debt)}
						metrics={[
							{
								label: "Borrow APR",
								value: b.market ? formatBps(b.market.borrowAprBps) : dash,
							},
							{
								label: "Current LTV",
								value: b.view && debt > 0n ? formatRatio(b.view.ltv) : dash,
							},
							{
								label: "Liq. price",
								value:
									b.view && b.view.liquidationPrice > 0n
										? formatPrice(b.view.liquidationPrice)
										: dash,
								tone: "bad",
							},
						]}
						action={
							<button
								type="button"
								className="btn btn-md"
								onClick={() => onAction(debt > 0n ? "Repay" : "Borrow")}
							>
								{debt > 0n ? "Repay" : "Borrow"}
							</button>
						}
					/>
				</>
			)}
		</section>
	)
}

const Guards = ({ b }: { b: Borrower }) => {
	const oracle = describeOracle(b.oracle)
	const badge = (ok: boolean | undefined) =>
		ok === undefined ? "b-dim" : ok ? "b-ok" : "b-bad"
	return (
		<section className={`glass ${styles.guards}`}>
			<span className="small muted">Checked on every action:</span>
			<span
				className={`badge ${badge(b.address ? b.tbill?.authorized : undefined)}`}
			>
				Wallet allowlisted
			</span>
			<span
				className={`badge ${badge(b.address ? !b.position?.frozen : undefined)}`}
			>
				tTBILL not frozen
			</span>
			<span
				className={`badge ${oracle.state === "ok" ? "b-ok" : oracle.state === "down" ? "b-bad" : "b-warn"}`}
				title={oracle.text}
			>
				{oracle.state === "ok"
					? oracle.text
					: oracle.state === "closed"
						? oracle.text
						: "No safe price"}
			</span>
			<span
				className={`badge ${b.issuer?.bondOk === false ? "b-bad" : "b-gold"}`}
			>
				Issuer bond {b.issuer ? formatTokenWhole(b.issuer.bond) : dash} USDC
			</span>
			<Link to="/oracle" className={styles.guardsLink}>
				How prices are formed
			</Link>
		</section>
	)
}

const BorrowPage = () => {
	const b = useBorrower()
	const [tab, setTab] = useState<BorrowTab>("Deposit")
	const priceAge = b.oracle?.detail.timestamp
	return (
		<>
			<MarketBar
				stats={marketStats(b)}
				subtitle={
					priceAge && b.priceOk
						? `Isolated market · Issuer verified · Price ${timeAgo(Number(priceAge))}`
						: undefined
				}
			/>
			<GetStarted />
			<div className="columns">
				<div className="col-main">
					<Hero b={b} />
					<StatusNotice b={b} />
					<Positions b={b} onAction={setTab} />
					<Guards b={b} />
				</div>
				<BorrowActions b={b} tab={tab} onTab={setTab} />
			</div>
		</>
	)
}

export default BorrowPage
