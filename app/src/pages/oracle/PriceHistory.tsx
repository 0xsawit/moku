import { type SourceCfg } from "guard-oracle"
import { memo } from "react"
import { type PricePush } from "../../data/activity"
import { formatNumber } from "../../lib/format"
import { sourceLabel } from "../../lib/oracle"
import { PRICE_SCALE } from "../../lib/units"

const LEFT = 52
const RIGHT = 630
const TOP = 14
const BOTTOM = 176

export const SOURCE_COLORS = [
	"var(--goldt)",
	"var(--info)",
	"var(--ok)",
	"var(--warn)",
]

const toNum = (p: bigint) => Number(p) / Number(PRICE_SCALE)

const timeLabel = (t: number, span: number) => {
	const d = new Date(t * 1000)
	if (span <= 20 * 3600)
		return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })
	if (span <= 4 * 86_400)
		return d.toLocaleString([], {
			month: "short",
			day: "numeric",
			hour: "2-digit",
		})
	return d.toLocaleDateString([], { month: "short", day: "numeric" })
}

/**
 * Prices pushed on-chain (issuer NAV and push publishers) as step lines over
 * `from`..`to`. A source's last push before `from` carries into the range.
 */
export const PriceHistory = memo(
	({
		pushes,
		sources,
		from,
		to,
	}: {
		pushes: PricePush[]
		sources: SourceCfg[]
		from: number
		to: number
	}) => {
		// Group pushes by source in a single pass, tracking the last pre-range
		// push and all in-range points per source.
		const grouped = new Map<
			number,
			{ before?: PricePush; inside: { t: number; p: number }[] }
		>()
		for (const p of pushes) {
			if (p.timestamp > to) continue
			let bucket = grouped.get(p.sourceId)
			if (!bucket) {
				bucket = { inside: [] }
				grouped.set(p.sourceId, bucket)
			}
			if (p.timestamp < from) {
				bucket.before = p
			} else {
				bucket.inside.push({ t: p.timestamp, p: toNum(p.price) })
			}
		}

		const series: {
			id: number
			name: string
			color: string
			points: { t: number; p: number }[]
		}[] = []
		let lo = Infinity
		let hi = -Infinity
		for (const [i, src] of sources.entries()) {
			const bucket = grouped.get(src.id)
			if (!bucket) continue
			const points = bucket.before
				? [{ t: from, p: toNum(bucket.before.price) }, ...bucket.inside]
				: bucket.inside
			if (points.length === 0) continue
			for (const pt of points) {
				if (pt.p < lo) lo = pt.p
				if (pt.p > hi) hi = pt.p
			}
			series.push({
				id: src.id,
				name: sourceLabel(src).name,
				color: SOURCE_COLORS[i % SOURCE_COLORS.length] ?? "var(--goldt)",
				points,
			})
		}

		if (lo === Infinity)
			return <div className="empty-chart">No prices pushed in this range.</div>

		const pad = (hi - lo) * 0.1 || hi * 0.01
		const yTop = hi + pad
		const yBottom = lo - pad
		const span = Math.max(1, to - from)
		const x = (t: number) => LEFT + ((RIGHT - LEFT) * (t - from)) / span
		const y = (p: number) =>
			TOP + ((BOTTOM - TOP) * (yTop - p)) / (yTop - yBottom)
		// one line when every price is the same, not three on top of each other
		const ticks = hi === lo ? [hi] : [hi, (hi + lo) / 2, lo]

		return (
			<svg
				role="img"
				aria-label={`Pushed prices by source; latest ${series
					.map((s) => `${s.name} ${formatNumber(s.points.at(-1)?.p ?? 0, 4)}`)
					.join(", ")}`}
				viewBox="0 0 640 200"
				style={{ width: "100%", height: "auto", display: "block" }}
			>
				<g style={{ stroke: "rgba(var(--ov), .07)" }}>
					{ticks.map((p) => (
						<line key={p} x1={LEFT} y1={y(p)} x2={RIGHT} y2={y(p)} />
					))}
				</g>
				<g
					fontFamily="Geist Mono, monospace"
					fontSize="11"
					style={{ fill: "var(--tx3)" }}
				>
					{ticks.map((p) => (
						<text key={p} x="0" y={y(p) + 4}>
							{formatNumber(p, 4)}
						</text>
					))}
					<text x={LEFT} y="196">
						{timeLabel(from, span)}
					</text>
					<text x={(LEFT + RIGHT) / 2 - 30} y="196">
						{timeLabel(from + span / 2, span)}
					</text>
					<text x={RIGHT - 40} y="196">
						now
					</text>
				</g>
				{series.map((s, i) => {
					// step line: hold each price until the next push, then to `to`
					let d = ""
					s.points.forEach((pt, j) => {
						const next = s.points[j + 1]?.t ?? to
						d += `${j ? "L" : "M"}${x(pt.t).toFixed(1)} ${y(pt.p).toFixed(1)} L${x(next).toFixed(1)} ${y(pt.p).toFixed(1)} `
					})
					const last = s.points.at(-1)
					return (
						<g key={s.id}>
							<path
								d={d}
								fill="none"
								strokeWidth={i === 0 ? 2.5 : 1.8}
								strokeDasharray={i === 0 ? undefined : "5 4"}
								style={{ stroke: s.color }}
							/>
							{last && (
								<circle
									cx={x(last.t)}
									cy={y(last.p)}
									r="4"
									strokeWidth="2"
									style={{ fill: s.color, stroke: "var(--bg)" }}
								/>
							)}
						</g>
					)
				})}
			</svg>
		)
	},
)
