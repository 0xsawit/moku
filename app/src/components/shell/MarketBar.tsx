import { memo, type ReactNode } from "react"
import { Stat } from "../ui/Stats"
import { TokenIcon } from "../ui/Token"
import styles from "./MarketBar.module.css"

export interface MarketStat {
	label: string
	value: ReactNode
	tone?: "ok" | "warn" | "bad" | "info" | "gold"
}

/**
 * The "tTBILL / USDC" strip under the header. Every workspace shows the same
 * market with its own six figures.
 */
export const MarketBar = memo(
	({
		stats,
		subtitle = "Isolated market · Issuer verified · Stellar Testnet",
	}: {
		stats: MarketStat[]
		subtitle?: ReactNode
	}) => (
		<section className={`glass ${styles.bar}`} aria-label="Market">
			<div className={styles.pair}>
				<span className={styles.pairIcon}>
					<TokenIcon token="tTBILL" size={48} />
				</span>
				<div>
					<div className={styles.pairName}>
						tTBILL <span className="dim">/ USDC</span>
					</div>
					<div className={styles.subtitle}>{subtitle}</div>
				</div>
			</div>
			<div className={styles.stats}>
				{stats.map((s) => (
					<Stat key={s.label} label={s.label} value={s.value} tone={s.tone} />
				))}
			</div>
		</section>
	),
)
