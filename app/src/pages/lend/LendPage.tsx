import { GetStarted } from "../../components/onboarding/GetStarted"
import { MarketBar } from "../../components/shell/MarketBar"
import { HeroStat, Money } from "../../components/ui/Stats"
import {
	formatBps,
	formatToken,
	formatTokenWhole,
	formatUsd,
} from "../../lib/format"
import styles from "./Lend.module.css"
import { LendActions } from "./LendActions"
import { RateChart } from "./RateChart"
import { useLender, type Lender } from "./useLender"

const dash = "—"

const marketStats = (l: Lender) => {
	const m = l.market
	return [
		{
			label: "Supply APR",
			value: m ? formatBps(m.supplyAprBps) : dash,
			tone: "gold" as const,
		},
		{ label: "Borrow APR", value: m ? formatBps(m.borrowAprBps) : dash },
		{ label: "Utilization", value: m ? formatBps(m.utilizationBps, 1) : dash },
		{
			label: "Total supplied",
			value: m ? `${formatTokenWhole(m.totalAssets)} USDC` : dash,
		},
		{
			label: "Available",
			value: m ? `${formatTokenWhole(m.available)} USDC` : dash,
		},
		{
			label: "Issuer bond",
			value: l.issuer ? `${formatTokenWhole(l.issuer.bond)} USDC` : dash,
		},
	]
}

const Totals = ({ l }: { l: Lender }) => {
	const m = l.market
	const boxes = [
		["Total supplied", m ? `${formatTokenWhole(m.totalAssets)} USDC` : dash],
		[
			"Borrowed",
			m
				? `${formatTokenWhole(m.totalDebt + m.state.in_redemption)} USDC`
				: dash,
		],
		["Available", m ? `${formatTokenWhole(m.available)} USDC` : dash],
		["Reserve factor", m ? formatBps(m.rateModel.reserve_factor_bps, 0) : dash],
	]
	return (
		<div className="row">
			{boxes.map(([label, value]) => (
				<div key={label} className={`inset ${styles.total}`}>
					<div className="cap">{label}</div>
					<div className={`num ${styles.totalValue}`}>{value}</div>
				</div>
			))}
		</div>
	)
}

const Protection = ({ l }: { l: Lender }) => {
	const p = l.issuer?.params
	const cards = [
		{
			title: "Over-collateralized",
			text: p
				? `Borrowers can draw at most ${formatBps(p.max_ltv_bps, 0)} of their tTBILL value. Liquidation starts at ${formatBps(p.liq_threshold_bps, 0)}.`
				: "Borrowers can only draw part of their tTBILL value.",
		},
		{
			title: "Compliant liquidation",
			text: "Issuer-approved liquidators buy the collateral in a Dutch auction. If nobody bids, the issuer redeems it at NAV.",
		},
		{
			title: "Issuer bond",
			text: l.issuer
				? `If the issuer claws back collateral, its ${formatTokenWhole(l.issuer.bond)} USDC bond repays the debt first.`
				: "If the issuer claws back collateral, its bond repays the debt first.",
		},
	]
	return (
		<section className={`glass ${styles.section}`}>
			<h2 className="panel-title">How your USDC is protected</h2>
			<div className="row">
				{cards.map((c, i) => (
					<div key={c.title} className={`inset ${styles.card}`}>
						<span className="mono small gold">
							{String(i + 1).padStart(2, "0")}
						</span>
						<span className={styles.cardTitle}>{c.title}</span>
						<span className="small muted">{c.text}</span>
					</div>
				))}
			</div>
		</section>
	)
}

const LendPage = () => {
	const l = useLender()
	const m = l.market
	const connected = Boolean(l.address)
	return (
		<>
			<MarketBar stats={marketStats(l)} />
			<GetStarted />
			<div className="columns">
				<div className="col-main">
					<section className={`glass ${styles.hero}`}>
						<HeroStat
							label="Your supply"
							value={connected ? <Money text={formatUsd(l.value)} /> : dash}
						/>
						<HeroStat
							label="Earned so far"
							tone="ok"
							value={
								connected && l.earned !== undefined ? (
									<Money text={formatUsd(l.earned > 0n ? l.earned : 0n)} />
								) : (
									dash
								)
							}
						/>
						<HeroStat
							label="Supply APR"
							tone="gold"
							value={m ? formatBps(m.supplyAprBps) : dash}
						/>
						{connected && l.shares > 0n && (
							<div className={`small dim ${styles.shares}`}>
								{formatToken(l.shares)} mkUSDC · 1 mkUSDC ={" "}
								{(Number(l.sharePrice) / 1e12).toFixed(6)} USDC
							</div>
						)}
					</section>
					<section className={`glass ${styles.section}`}>
						<div className={styles.chartHead}>
							<h2 className="panel-title">Interest rate model</h2>
							<span className={styles.legend}>
								<span className={styles.legendItem}>
									<span
										className={styles.swatch}
										style={{ background: "var(--goldt)" }}
									/>
									Borrow APR
								</span>
								<span className={styles.legendItem}>
									<span
										className={styles.swatch}
										style={{ background: "var(--info)" }}
									/>
									Supply APR
								</span>
							</span>
						</div>
						<div className={`inset ${styles.chart}`}>
							{m ? (
								<RateChart
									model={m.rateModel}
									utilizationBps={m.utilizationBps}
								/>
							) : (
								<div className={styles.chartEmpty}>Loading the rate model…</div>
							)}
						</div>
						<Totals l={l} />
					</section>
					<Protection l={l} />
				</div>
				<LendActions l={l} />
			</div>
		</>
	)
}

export default LendPage
