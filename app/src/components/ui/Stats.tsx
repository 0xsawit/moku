import type { ReactNode } from "react"
import styles from "./ui.module.css"

type Tone = "ok" | "warn" | "bad" | "info" | "gold" | undefined

const toneClass = (tone: Tone) => (tone ? tone : "")

/** Small label over a 20px number, used in the market bar. */
export const Stat = ({
	label,
	value,
	tone,
}: {
	label: string
	value: ReactNode
	tone?: Tone
}) => (
	<div className={styles.stat}>
		<span className="cap">{label}</span>
		<span className={`num ${styles.statValue} ${toneClass(tone)}`}>
			{value}
		</span>
	</div>
)

/** Large figure for the top of a page ("Your collateral"). */
export const HeroStat = ({
	label,
	value,
	tone,
}: {
	label: string
	value: ReactNode
	tone?: Tone
}) => (
	<div className={styles.heroStat}>
		<div className="cap">{label}</div>
		<div className={`num ${styles.heroValue} ${toneClass(tone)}`}>{value}</div>
	</div>
)

/** "$10,412.00" with dimmed cents, as in the design. */
export const Money = ({ text }: { text: string }) => {
	const dot = text.lastIndexOf(".")
	if (dot < 0) return <>{text}</>
	return (
		<>
			{text.slice(0, dot)}
			<span className="dim">{text.slice(dot)}</span>
		</>
	)
}

export interface KeyValue {
	label: ReactNode
	value: ReactNode
	tone?: Tone
}

/** Label / value rows inside an inset box (transaction summaries). */
export const KeyValues = ({
	rows,
	boxed = true,
}: {
	rows: KeyValue[]
	boxed?: boolean
}) => (
	<div className={`${boxed ? "inset" : ""} ${styles.kv}`}>
		{rows.map((row, i) => (
			<div className={styles.kvRow} key={i}>
				<span className="small muted">{row.label}</span>
				<span className={`mono ${styles.kvValue} ${toneClass(row.tone)}`}>
					{row.value}
				</span>
			</div>
		))}
	</div>
)
