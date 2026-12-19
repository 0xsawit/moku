import { type ReactNode } from "react"
import { TokenIcon, type TokenSymbol } from "./Token"
import styles from "./ui.module.css"

export interface AssetMetric {
	label: string
	value: ReactNode
	tone?: "ok" | "warn" | "bad" | "gold"
}

/**
 * One line of "Your positions": token, amount and dollar value on the left,
 * a few metrics, and an action button.
 */
export const AssetRow = ({
	token,
	label,
	amount,
	usd,
	metrics,
	action,
	highlight = false,
}: {
	token: TokenSymbol
	label: string
	amount: ReactNode
	usd?: ReactNode
	metrics: AssetMetric[]
	action?: ReactNode
	highlight?: boolean
}) => (
	<div
		className={`${styles.assetRow} ${highlight ? styles.assetRowHighlight : ""}`}
	>
		<div className={styles.assetHead}>
			<TokenIcon token={token} />
			<div className={styles.assetText}>
				<span className="small muted">{label}</span>
				<span className={`mono ${styles.assetAmount}`}>{amount}</span>
				{usd && <span className="mono small dim">{usd}</span>}
			</div>
		</div>
		<div className="vrule" />
		<div className={styles.assetMetrics}>
			{metrics.map((m) => (
				<div key={m.label} className={styles.assetMetric}>
					<span className={styles.assetMetricLabel}>{m.label}</span>
					<span className={`mono ${styles.assetMetricValue} ${m.tone ?? ""}`}>
						{m.value}
					</span>
				</div>
			))}
		</div>
		{action}
	</div>
)
