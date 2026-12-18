import styles from "./ui.module.css"

/**
 * A labelled track with a knob: borrow limit used, health factor.
 * `fill` is 0..1; `color` is a CSS colour for the filled part.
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
	const pct = `${(Math.max(0, Math.min(1, fill)) * 100).toFixed(1)}%`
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
			<div className={`inset ${styles.meterPill}`}>
				<span className={`mono ${styles.meterValue}`}>{value}</span>
				<div
					role="img"
					aria-label={`${label} ${value}`}
					className={styles.track}
				>
					<span
						className={styles.trackFill}
						style={{ width: pct, background: color }}
					/>
					<span className={styles.knob} style={{ left: pct }} />
				</div>
			</div>
		</div>
	)
}
