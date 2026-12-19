import styles from "./Landing.module.css"

const BlueprintGrid = ({ id }: { id: string }) => (
	<>
		<defs>
			<pattern
				id={id}
				width="32"
				height="32"
				patternUnits="userSpaceOnUse"
			>
				<path
					d="M 32 0 L 0 0 0 32"
					fill="none"
					stroke="rgba(226, 234, 246, 0.07)"
					strokeWidth="1"
				/>
			</pattern>
			<radialGradient id={`${id}-vignette`} cx="50%" cy="46%" r="58%">
				<stop offset="0%" stopColor="rgba(232, 240, 252, 0.13)" />
				<stop offset="65%" stopColor="rgba(184, 198, 218, 0.03)" />
				<stop offset="100%" stopColor="rgba(7, 9, 13, 0)" />
			</radialGradient>
		</defs>
		<rect width="480" height="480" fill={`url(#${id})`} />
		<rect width="480" height="480" fill={`url(#${id}-vignette)`} />
		{/* Precision corner registration ticks */}
		<g stroke="rgba(232, 240, 252, 0.24)" strokeWidth="1" fill="none">
			<path d="M 32 42 V 32 H 42" />
			<path d="M 438 32 H 448 V 42" />
			<path d="M 32 438 V 448 H 42" />
			<path d="M 438 448 H 448 V 438" />
		</g>
	</>
)

/**
 * Monochrome frosted-silver compliance aperture diagram:
 * concentric verification rings + SAC allowlist focal plane.
 */
export const IssuerComplianceSchematic = () => (
	<div className={styles.schematicFrame} aria-hidden="true">
		<svg viewBox="0 0 480 480" className={styles.schematicSvg}>
			<BlueprintGrid id="grid-issuer" />
			<defs>
				<linearGradient id="glass-ring" x1="0%" y1="0%" x2="100%" y2="100%">
					<stop offset="0%" stopColor="rgba(255, 255, 255, 0.24)" />
					<stop offset="50%" stopColor="rgba(210, 222, 238, 0.07)" />
					<stop offset="100%" stopColor="rgba(255, 255, 255, 0.02)" />
				</linearGradient>
				<linearGradient id="glass-stroke" x1="0%" y1="0%" x2="100%" y2="100%">
					<stop offset="0%" stopColor="rgba(255, 255, 255, 0.45)" />
					<stop offset="100%" stopColor="rgba(255, 255, 255, 0.08)" />
				</linearGradient>
			</defs>

			{/* Outer verification ring */}
			<circle
				cx="240"
				cy="240"
				r="148"
				fill="url(#glass-ring)"
				stroke="url(#glass-stroke)"
				strokeWidth="1.25"
			/>
			{/* Dashed precision meridian */}
			<circle
				cx="240"
				cy="240"
				r="112"
				fill="none"
				stroke="rgba(232, 240, 252, 0.2)"
				strokeWidth="1"
				strokeDasharray="4 8"
			/>
			{/* Off-axis satellite verification aperture */}
			<circle
				cx="208"
				cy="168"
				r="44"
				fill="rgba(244, 248, 255, 0.11)"
				stroke="rgba(255, 255, 255, 0.34)"
				strokeWidth="1.2"
			/>
			{/* Central SAC anchor */}
			<circle
				cx="240"
				cy="240"
				r="32"
				fill="rgba(255, 255, 255, 0.07)"
				stroke="rgba(255, 255, 255, 0.28)"
				strokeWidth="1"
			/>
			<circle cx="240" cy="240" r="4.5" fill="#E3A92B" />

			{/* Cardinal alignment lines */}
			<g stroke="rgba(232, 240, 252, 0.14)" strokeWidth="1">
				<line x1="240" y1="68" x2="240" y2="106" />
				<line x1="240" y1="374" x2="240" y2="412" />
				<line x1="68" y1="240" x2="106" y2="240" />
				<line x1="374" y1="240" x2="412" y2="240" />
			</g>
		</svg>
	</div>
)

/**
 * Monochrome frosted-silver collateral vault balance diagram:
 * layered translucent glass frames + central rotated equilibrium prism.
 */
export const CollateralVaultSchematic = () => (
	<div className={styles.schematicFrame} aria-hidden="true">
		<svg viewBox="0 0 480 480" className={styles.schematicSvg}>
			<BlueprintGrid id="grid-vault" />
			<defs>
				<linearGradient id="vault-plane" x1="0%" y1="0%" x2="100%" y2="100%">
					<stop offset="0%" stopColor="rgba(255, 255, 255, 0.2)" />
					<stop offset="100%" stopColor="rgba(255, 255, 255, 0.03)" />
				</linearGradient>
				<linearGradient id="vault-rim" x1="0%" y1="0%" x2="100%" y2="100%">
					<stop offset="0%" stopColor="rgba(255, 255, 255, 0.42)" />
					<stop offset="100%" stopColor="rgba(255, 255, 255, 0.09)" />
				</linearGradient>
			</defs>

			{/* Outer collateral enclosure */}
			<rect
				x="104"
				y="104"
				width="272"
				height="272"
				rx="24"
				fill="url(#vault-plane)"
				stroke="url(#vault-rim)"
				strokeWidth="1.25"
			/>
			{/* Inner 70% LTV ratio chamber */}
			<rect
				x="148"
				y="148"
				width="184"
				height="184"
				rx="16"
				fill="rgba(244, 248, 255, 0.06)"
				stroke="rgba(255, 255, 255, 0.22)"
				strokeWidth="1"
			/>
			{/* Central rotated liquidity diamond */}
			<rect
				x="196"
				y="196"
				width="88"
				height="88"
				rx="10"
				transform="rotate(45 240 240)"
				fill="rgba(244, 248, 255, 0.14)"
				stroke="rgba(255, 255, 255, 0.42)"
				strokeWidth="1.2"
			/>
			{/* Equilibrium diagonal guides */}
			<g stroke="rgba(232, 240, 252, 0.12)" strokeWidth="1">
				<line x1="120" y1="240" x2="174" y2="240" />
				<line x1="306" y1="240" x2="360" y2="240" />
				<line x1="240" y1="120" x2="240" y2="174" />
				<line x1="240" y1="306" x2="240" y2="360" />
			</g>
			<circle cx="240" cy="240" r="4" fill="#E3A92B" />
		</svg>
	</div>
)

/**
 * Monochrome frosted-silver deterministic settlement waterfall:
 * overlapping dual glass lenses (Dutch auction -> redemption queue + bond).
 */
export const SettlementWaterfallSchematic = () => (
	<div className={styles.schematicFrame} aria-hidden="true">
		<svg viewBox="0 0 480 480" className={styles.schematicSvg}>
			<BlueprintGrid id="grid-settle" />
			<defs>
				<linearGradient id="lens-top" x1="0%" y1="0%" x2="100%" y2="100%">
					<stop offset="0%" stopColor="rgba(255, 255, 255, 0.24)" />
					<stop offset="100%" stopColor="rgba(255, 255, 255, 0.03)" />
				</linearGradient>
				<linearGradient id="lens-bottom" x1="0%" y1="100%" x2="100%" y2="0%">
					<stop offset="0%" stopColor="rgba(255, 255, 255, 0.18)" />
					<stop offset="100%" stopColor="rgba(255, 255, 255, 0.02)" />
				</linearGradient>
			</defs>

			{/* Upper auction settlement lens */}
			<circle
				cx="240"
				cy="188"
				r="102"
				fill="url(#lens-top)"
				stroke="rgba(255, 255, 255, 0.36)"
				strokeWidth="1.25"
			/>
			{/* Lower redemption & bond backstop lens */}
			<circle
				cx="240"
				cy="292"
				r="102"
				fill="url(#lens-bottom)"
				stroke="rgba(255, 255, 255, 0.26)"
				strokeWidth="1.2"
			/>
			{/* Vertical settlement axis */}
			<line
				x1="240"
				y1="86"
				x2="240"
				y2="394"
				stroke="rgba(232, 240, 252, 0.16)"
				strokeWidth="1"
				strokeDasharray="3 6"
			/>
			{/* Focal equilibrium dots */}
			<circle cx="240" cy="188" r="3.5" fill="rgba(240, 246, 255, 0.7)" />
			<circle cx="240" cy="240" r="4.5" fill="#E3A92B" />
			<circle cx="240" cy="292" r="3.5" fill="rgba(240, 246, 255, 0.55)" />
		</svg>
	</div>
)

export type ArchitectureGlyphKind = "market" | "registry" | "oracle" | "queue"

/** Minimal frosted blueprint glyph for the protocol architecture stack cards. */
export const ArchitectureGlyph = ({
	kind,
}: {
	kind: ArchitectureGlyphKind
}) => (
	<div className={styles.archGlyphBox} aria-hidden="true">
		<svg viewBox="0 0 160 96" className={styles.archGlyphSvg}>
			<defs>
				<pattern
					id={`arch-grid-${kind}`}
					width="16"
					height="16"
					patternUnits="userSpaceOnUse"
				>
					<path
						d="M 16 0 L 0 0 0 16"
						fill="none"
						stroke="rgba(226, 234, 246, 0.08)"
						strokeWidth="0.75"
					/>
				</pattern>
			</defs>
			<rect width="160" height="96" fill={`url(#arch-grid-${kind})`} />

			{kind === "market" && (
				<g fill="none" stroke="rgba(240, 246, 255, 0.55)" strokeWidth="1.25">
					<rect
						x="54"
						y="22"
						width="52"
						height="52"
						rx="10"
						fill="rgba(255, 255, 255, 0.06)"
					/>
					<circle cx="80" cy="48" r="14" />
					<circle cx="80" cy="48" r="3" fill="#E3A92B" stroke="none" />
				</g>
			)}

			{kind === "registry" && (
				<g fill="none" stroke="rgba(240, 246, 255, 0.52)" strokeWidth="1.2">
					<circle
						cx="80"
						cy="48"
						r="24"
						fill="rgba(255, 255, 255, 0.05)"
					/>
					<circle cx="80" cy="48" r="13" strokeDasharray="3 4" />
					<circle cx="80" cy="48" r="2.5" fill="#E3A92B" stroke="none" />
				</g>
			)}

			{kind === "oracle" && (
				<g fill="none" stroke="rgba(240, 246, 255, 0.52)" strokeWidth="1.2">
					<circle cx="62" cy="48" r="13" fill="rgba(255, 255, 255, 0.04)" />
					<circle cx="80" cy="48" r="13" fill="rgba(255, 255, 255, 0.07)" />
					<circle cx="98" cy="48" r="13" fill="rgba(255, 255, 255, 0.04)" />
					<circle cx="80" cy="48" r="2.5" fill="#E3A92B" stroke="none" />
				</g>
			)}

			{kind === "queue" && (
				<g fill="none" stroke="rgba(240, 246, 255, 0.52)" strokeWidth="1.2">
					<circle cx="80" cy="39" r="16" fill="rgba(255, 255, 255, 0.06)" />
					<circle cx="80" cy="57" r="16" fill="rgba(255, 255, 255, 0.04)" />
					<circle cx="80" cy="48" r="2.5" fill="#E3A92B" stroke="none" />
				</g>
			)}
		</svg>
	</div>
)
