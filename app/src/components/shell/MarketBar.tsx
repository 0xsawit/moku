import { memo, ViewTransition, type ReactNode } from "react"
import { Stat } from "../ui/Stats"
import { TokenIcon } from "../ui/Token"
import styles from "./MarketBar.module.css"

export interface MarketStat {
	label: string
	value: ReactNode
	tone?: "ok" | "warn" | "bad" | "info" | "gold"
}

/**
 * Clean architectural market header strip (borderless with 1px bottom hairline).
 * Displays the market pair and 3-4 non-duplicated key figures. The pair holds
 * still while the page changes; the subtitle and figures move with the page.
 */
export const MarketBar = memo(
	({
		stats,
		subtitle = "Isolated market · Issuer verified · Stellar Testnet",
		rightSlot,
	}: {
		stats: MarketStat[]
		subtitle?: ReactNode
		rightSlot?: ReactNode
	}) => (
		<section className={styles.bar} aria-label="Market">
			<div className={styles.pair}>
				<ViewTransition name="market-icon" share="still" default="none">
					<span className={styles.pairIcon}>
						<TokenIcon token="tTBILL" size={40} />
					</span>
				</ViewTransition>
				<div>
					<ViewTransition name="market-title" share="still" default="none">
						<h1 className={styles.pairName}>
							tTBILL <span className="dim">/ USDC</span>
						</h1>
					</ViewTransition>
					<div className={styles.subtitle}>{subtitle}</div>
				</div>
			</div>

			<div className={styles.right}>
				<div className={styles.stats}>
					{stats.map((s) => (
						<div key={s.label} className={styles.statCell}>
							<Stat label={s.label} value={s.value} tone={s.tone} />
						</div>
					))}
				</div>
				{rightSlot}
			</div>
		</section>
	),
)
