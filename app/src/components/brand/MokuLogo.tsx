/**
 * The Moku mark and wordmark, drawn inline so they follow the theme: the
 * white parts use `--logo` (white on dark, navy on light), the gold stays gold.
 */

const GOLD = "#E3A92B"

const MARK_PATHS = (
	<>
		<path
			d="M74.9 25.1 A32.7 32.7 0 0 1 76.7 69.4 L30.6 23.3 A32.7 32.7 0 0 1 74.9 25.1 Z"
			style={{ fill: "var(--logo)" }}
		/>
		<path
			d="M25.1 28.7 L71.3 74.9 A32.7 32.7 0 0 1 62.8 81 L19 37.2 A32.7 32.7 0 0 1 25.1 28.7 Z"
			fill={GOLD}
		/>
		<path
			d="M20.9 42.8 L63.3 85.2 A32.7 32.7 0 0 1 52.3 87.5 L18.6 53.8 A32.7 32.7 0 0 1 20.9 42.8 Z"
			fill={GOLD}
		/>
		<path
			d="M21.7 60.6 L51.6 90.5 A32.7 32.7 0 0 1 31.1 81 A32.7 32.7 0 0 1 21.7 60.6 Z"
			fill={GOLD}
		/>
	</>
)

const WORDMARK = (
	<>
		<g fill="none" strokeWidth="7.4" style={{ stroke: "var(--logo)" }}>
			<path d="M111.7 76.6 V53 A9.9 9.9 0 0 1 131.6 53 V76.6 M131.6 53 A9.9 9.9 0 0 1 151.4 53 V76.6" />
			<circle cx="182.4" cy="58" r="14.9" />
			<path d="M214.6 18.3 V76.6 M237 43.1 L214.6 64.2 M225.8 54.3 L239.4 76.6" />
			<path d="M255.6 43.1 V61.7 A11.2 11.2 0 0 0 277.9 61.7 M277.9 43.1 V76.6" />
		</g>
		<circle cx="182.4" cy="58" r="3.7" fill={GOLD} />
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
		{MARK_PATHS}
		{WORDMARK}
	</svg>
)

/** The round mark alone, used as the tTBILL token icon. */
export const MokuMark = ({ size = 26 }: { size?: number }) => (
	<svg viewBox="0 0 100 100" width={size} height={size} aria-hidden="true">
		{MARK_PATHS}
	</svg>
)
