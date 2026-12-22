import { Figure } from "./Stats"
import styles from "./ui.module.css"

/**
 * Minimal read-only flat progress bar: borrow limit used, health factor.
 * `fill` is 0..1; `color` is a CSS colour for the filled portion.
 */
export const Meter = ({
	label,
	note,
	value,
	fill,
	color = "var(--goldt)",
	noteTone,
}: {
	label: string
	note?: string
	value: string
	fill: number
	color?: string
	noteTone?: "ok" | "warn" | "bad"
}) => {
	const clamped = Math.max(0, Math.min(1, fill))
	const pct = `${(clamped * 100).toFixed(1)}%`
	return (
		<div className={styles.meter}>
			<div className={styles.meterHead}>
				<span className="cap">{label}</span>
				{note && (
					<span className={`mono ${styles.meterNote} ${noteTone ?? ""}`}>
						{note}
					</span>
				)}
			</div>
			<div className={`num ${styles.meterValue}`}>
				<Figure value={value} />
			</div>
			<div
				role="progressbar"
				aria-label={label}
				aria-valuemin={0}
				aria-valuemax={100}
				aria-valuenow={Math.round(clamped * 100)}
				aria-valuetext={value}
				className={styles.track}
			>
				<span
					className={styles.trackFill}
					style={{ width: pct, background: color }}
				/>
			</div>
		</div>
	)
}
