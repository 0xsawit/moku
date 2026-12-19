import { formatHealth } from "../../lib/format"
import {
	HEALTH_COLOR,
	HEALTH_LABEL,
	healthMeter,
	healthTone,
} from "../../lib/risk"
import styles from "./Borrow.module.css"

/** "Health factor 1.34 → 1.24 Safe" with a flat read-only progress bar. */
export const HealthPreview = ({
	current,
	next,
}: {
	current: bigint
	next: bigint
}) => {
	const tone = healthTone(next)
	const changed = current !== next
	const pct = Math.max(0, Math.min(1, healthMeter(next))) * 100
	return (
		<div className={styles.healthPreview}>
			<div className={styles.healthHead}>
				<span className="muted">Health factor</span>
				<span className="mono">
					{changed && <span className="dim">{formatHealth(current)} → </span>}
					<span style={{ color: HEALTH_COLOR[tone] }}>
						{formatHealth(next)} {HEALTH_LABEL[tone]}
					</span>
				</span>
			</div>
			<div
				role="progressbar"
				aria-label="Health factor after this action"
				aria-valuemin={0}
				aria-valuemax={100}
				aria-valuenow={Math.round(pct)}
				aria-valuetext={`${formatHealth(next)} ${HEALTH_LABEL[tone]}`}
				className={styles.healthTrack}
			>
				<span
					className={styles.healthFill}
					style={{ width: `${pct.toFixed(1)}%`, background: HEALTH_COLOR[tone] }}
				/>
			</div>
		</div>
	)
}
