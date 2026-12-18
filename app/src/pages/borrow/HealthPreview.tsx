import { formatHealth } from "../../lib/format"
import {
	HEALTH_COLOR,
	HEALTH_LABEL,
	healthMeter,
	healthTone,
} from "../../lib/risk"
import styles from "./Borrow.module.css"

/** "Health factor 1.34 → 1.24 Safe" with a knob on a red-to-green track. */
export const HealthPreview = ({
	current,
	next,
}: {
	current: bigint
	next: bigint
}) => {
	const tone = healthTone(next)
	const changed = current !== next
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
				role="img"
				aria-label={`Health factor after this action ${formatHealth(next)}`}
				className={styles.healthTrack}
			>
				<span
					className={styles.healthKnob}
					style={{ left: `${healthMeter(next) * 100}%` }}
				/>
			</div>
		</div>
	)
}
