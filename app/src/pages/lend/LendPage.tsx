import { GetStarted } from "../../components/onboarding/GetStarted"
import { MarketBar } from "../../components/shell/MarketBar"
import { HeroStat, Money } from "../../components/ui/Stats"
import { useReveal } from "../../hooks/useReveal"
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
			label: "Total supplied",
			value: m ? `${formatTokenWhole(m.totalAssets)} USDC` : dash,
		},
		{
			label: "Available",
			value: m ? `${formatTokenWhole(m.available)} USDC` : dash,
		},
		{ label: "Utilization", value: m ? formatBps(m.utilizationBps, 1) : dash },
		{
			label: "Issuer bond",
			value: l.issuer ? `${formatTokenWhole(l.issuer.bond)} USDC` : dash,
		},
	]
}

const ModelSummary = ({ l }: { l: Lender }) => {
	const m = l.market
	const items = [
		[
			"Borrowed",
			m
				? `${formatTokenWhole(m.totalDebt + m.state.in_redemption)} USDC`
				: dash,
		],
		["Borrow APR", m ? formatBps(m.borrowAprBps) : dash],
		["Reserve factor", m ? formatBps(m.rateModel.reserve_factor_bps, 0) : dash],
	]
	return (
		<div className={styles.totalsBar}>
			{items.map(([label, value]) => (
				<div key={label} className={styles.totalItem}>
					<span className="cap">{label}</span>
					<span className={`num ${styles.totalValue}`}>{value}</span>
				</div>
			))}
		</div>
	)
}

const ProtectionLine = ({ l }: { l: Lender }) => {
	const maxLtv = l.issuer?.params
		? formatBps(l.issuer.params.max_ltv_bps, 0)
		: "70%"
	const bond = l.issuer
		? `${formatTokenWhole(l.issuer.bond)} USDC`
		: "bonded USDC"
	return (
		<p className={styles.protectionLine}>
			Protected by {maxLtv} max LTV, allowlisted Dutch auctions, issuer
			redemption at NAV minus 0.5%, and the {bond} issuer bond.
		</p>
	)
}

const LendPage = () => {
	const l = useLender()
	const m = l.market
	const connected = Boolean(l.address)
	const revealChart = useReveal(Boolean(m))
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
						<div className={`${styles.chart} ${revealChart}`}>
							{m ? (
								<RateChart
									model={m.rateModel}
									utilizationBps={m.utilizationBps}
								/>
							) : (
								<div className={styles.chartEmpty}>Loading the rate model…</div>
							)}
						</div>
						<ModelSummary l={l} />
					</section>

					<ProtectionLine l={l} />
				</div>
				<LendActions l={l} />
			</div>
		</>
	)
}

export default LendPage
