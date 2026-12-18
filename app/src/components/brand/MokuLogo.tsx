/**
 * The Moku mark and wordmark, drawn inline so they follow the theme: the
 * white parts use `--logo` (white on dark, navy on light), the gold stays gold.
 */

const GOLD = "#E3A92B"

const MarkPaths = () => (
	<>
		<path
			d="M74.933 25.067 A32.680 32.680 0 0 1 76.685 69.387 L30.613 23.315 A32.680 32.680 0 0 1 74.933 25.067 Z"
			style={{ fill: "var(--logo)" }}
		/>
		<path
			d="M25.067 28.716 L71.284 74.933 A32.680 32.680 0 0 1 62.804 81.047 L18.953 37.196 A32.680 32.680 0 0 1 25.067 28.716 Z"
			fill={GOLD}
		/>
		<path
			d="M20.863 42.755 L63.326 85.218 A32.680 32.680 0 0 1 52.258 87.528 L18.553 53.823 A32.680 32.680 0 0 1 20.863 42.755 Z"
			fill={GOLD}
		/>
		<path
			d="M21.689 60.608 L51.554 90.474 A32.680 32.680 0 0 1 31.149 81.014 A32.680 32.680 0 0 1 21.689 60.608 Z"
			fill={GOLD}
		/>
	</>
)

/** Mark and wordmark side by side. */
export const MokuLogo = ({ width = 100 }: { width?: number }) => (
	<svg
		role="img"
		aria-label="Moku"
		viewBox="6 0 284 100"
		width={width}
		height={(width * 100) / 284}
	>
		<MarkPaths />
		<g fill="none" strokeWidth="7.44" style={{ stroke: "var(--logo)" }}>
			<path d="M111.720 76.600 V53.040 A9.920 9.920 0 0 1 131.560 53.040 V76.600 M131.560 53.040 A9.920 9.920 0 0 1 151.400 53.040 V76.600" />
			<circle cx="182.4" cy="58" r="14.88" />
			<path d="M214.640 18.320 V76.600 M236.960 43.120 L214.640 64.200 M225.800 54.280 L239.440 76.600" />
			<path d="M255.560 43.120 V61.720 A11.160 11.160 0 0 0 277.880 61.720 M277.880 43.120 V76.600" />
		</g>
		<circle cx="182.4" cy="58" r="3.72" fill={GOLD} />
	</svg>
)

/** The round mark alone, used as the tTBILL token icon. */
export const MokuMark = ({ size = 26 }: { size?: number }) => (
	<svg viewBox="0 0 100 100" width={size} height={size} aria-hidden="true">
		<MarkPaths />
	</svg>
)
