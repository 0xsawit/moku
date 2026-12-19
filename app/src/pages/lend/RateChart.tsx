import { type RateModel } from "credit-market"
import { memo } from "react"
import { borrowAprBps, supplyAprBps } from "../../lib/rates"

const W = 640
const LEFT = 44
const RIGHT = 620
const TOP = 16
const BOTTOM = 190
const SAMPLES = Array.from({ length: 101 }, (_, i) => i * 100)

/** A tick step that splits `max` into at most four bands. */
const stepFor = (maxPct: number) =>
	[5, 10, 15, 20, 25, 50, 100].find((s) => maxPct / s <= 4) ?? 100

const fmt = (pct: number) => `${Number.isInteger(pct) ? pct : pct.toFixed(1)}%`

/**
 * The kinked interest curve from the live rate model: borrow and supply APR
 * against utilization, the kink, and where the market is now.
 */
export const RateChart = memo(
	({ model, utilizationBps }: { model: RateModel; utilizationBps: number }) => {
		const borrowMax = borrowAprBps(10_000, model) / 100
		const step = stepFor(borrowMax)
		const yMax = Math.max(step, Math.ceil(borrowMax / step) * step)

		const x = (bps: number) => LEFT + ((RIGHT - LEFT) * bps) / 10_000
		const y = (aprBps: number) =>
			BOTTOM - ((BOTTOM - TOP) * aprBps) / 100 / yMax

		const line = (f: (u: number) => number) =>
			SAMPLES.map((u) => `${x(u).toFixed(1)},${y(f(u)).toFixed(1)}`).join(" ")

		const ticks = Array.from({ length: yMax / step + 1 }, (_, i) => i * step)
		const nowX = x(utilizationBps)
		const nowBorrow = borrowAprBps(utilizationBps, model)
		const nowSupply = supplyAprBps(utilizationBps, model)
		const kinkX = x(model.kink_bps)
		const label = `Now: ${fmt(utilizationBps / 100)} used`
		const labelW = 12 + label.length * 7.4
		// keep the label inside the plot, left of the marker when there's room
		const labelX =
			nowX - labelW - 10 > LEFT
				? nowX - labelW - 10
				: Math.min(nowX + 10, W - labelW)
		const labelY = Math.max(TOP, y(nowBorrow) - 40)

		return (
			<svg
				role="img"
				aria-label={`Rate curve: at ${fmt(utilizationBps / 100)} utilization, borrow APR ${fmt(nowBorrow / 100)} and supply APR ${fmt(nowSupply / 100)}. Rates rise sharply above ${fmt(model.kink_bps / 100)}.`}
				viewBox="0 0 640 214"
				style={{ width: "100%", height: "auto", display: "block" }}
			>
				<g style={{ stroke: "rgba(var(--ov), .07)" }}>
					{ticks.map((t) => (
						<line
							key={t}
							x1={LEFT}
							y1={y(t * 100)}
							x2={RIGHT}
							y2={y(t * 100)}
						/>
					))}
				</g>
				<g
					fontFamily="Geist Mono, monospace"
					fontSize="11"
					style={{ fill: "var(--tx3)" }}
				>
					{ticks.map((t) => (
						<text key={t} x="0" y={y(t * 100) + 4}>
							{t}%
						</text>
					))}
					<text x={LEFT} y="210">
						0%
					</text>
					{model.kink_bps > 6000 && (
						<text x={x(5000) - 10} y="210">
							50%
						</text>
					)}
					<text x={kinkX - 40} y="210">
						{fmt(model.kink_bps / 100)} kink ·{" "}
						{fmt(borrowAprBps(model.kink_bps, model) / 100)}
					</text>
					<text x={RIGHT - 30} y="210">
						100%
					</text>
				</g>
				<text
					x={RIGHT - 34}
					y={y(borrowMax * 100) + 14}
					fontFamily="Geist Mono, monospace"
					fontSize="11"
					style={{ fill: "var(--goldt)" }}
				>
					{fmt(borrowMax)}
				</text>
				<line
					x1={kinkX}
					y1={TOP}
					x2={kinkX}
					y2={BOTTOM}
					strokeDasharray="3 4"
					style={{ stroke: "rgba(var(--ov), .15)" }}
				/>
				<polyline
					points={line((u) => borrowAprBps(u, model))}
					fill="none"
					strokeWidth="2.5"
					style={{ stroke: "var(--goldt)" }}
				/>
				<polyline
					points={line((u) => supplyAprBps(u, model))}
					fill="none"
					strokeWidth="2.5"
					style={{ stroke: "var(--info)" }}
				/>
				<line
					x1={nowX}
					y1={TOP}
					x2={nowX}
					y2={BOTTOM}
					stroke="rgba(233,188,92,.45)"
				/>
				<circle
					cx={nowX}
					cy={y(nowBorrow)}
					r="5"
					strokeWidth="3"
					style={{ fill: "var(--goldt)", stroke: "var(--bg)" }}
				/>
				<circle
					cx={nowX}
					cy={y(nowSupply)}
					r="5"
					strokeWidth="3"
					style={{ fill: "var(--info)", stroke: "var(--bg)" }}
				/>
				<g fontFamily="Geist Mono, monospace" fontSize="12">
					<rect
						x={labelX}
						y={labelY}
						width={labelW}
						height="24"
						rx="6"
						style={{ fill: "var(--panel)", stroke: "rgba(var(--ov), .12)" }}
					/>
					<text x={labelX + 10} y={labelY + 16} style={{ fill: "var(--tx)" }}>
						{label}
					</text>
				</g>
			</svg>
		)
	},
)
