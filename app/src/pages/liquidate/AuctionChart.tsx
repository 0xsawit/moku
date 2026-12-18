import { useId } from "react"
import { auctionPrice, bonusAt } from "../../lib/auction"
import { formatDuration, formatNumber } from "../../lib/format"
import { PRICE_SCALE } from "../../lib/units"

const LEFT = 44
const RIGHT = 630
const TOP = 20
const BOTTOM = 170

const toNum = (price: bigint) => Number(price) / Number(PRICE_SCALE)

/**
 * Price per tTBILL over the auction window: the oracle price divided by
 * (1 + bonus), the bonus growing from 0 to the max. Solid up to now,
 * dashed after.
 */
export const AuctionChart = ({
	price,
	maxBonusBps,
	start,
	end,
	now,
}: {
	price: bigint
	maxBonusBps: number
	start: number
	end: number
	now: number
}) => {
	const gradient = useId()
	const window = Math.max(1, end - start)
	const high = toNum(price)
	const low = toNum(auctionPrice(price, maxBonusBps))
	const pad = (high - low) * 0.08 || high * 0.01
	const yTop = high + pad
	const yBottom = low - pad

	const x = (t: number) => LEFT + ((RIGHT - LEFT) * (t - start)) / window
	const y = (p: number) =>
		TOP + ((BOTTOM - TOP) * (yTop - p)) / (yTop - yBottom)
	const at = (t: number) =>
		toNum(auctionPrice(price, bonusAt(maxBonusBps, start, end, t)))

	const t = Math.min(Math.max(now, start), end)
	const steps = 60
	const points = Array.from(
		{ length: steps + 1 },
		(_, i) => start + (window * i) / steps,
	)
	const path = (ts: number[]) =>
		ts
			.map(
				(ti, i) =>
					`${i ? "L" : "M"}${x(ti).toFixed(1)} ${y(at(ti)).toFixed(1)}`,
			)
			.join(" ")
	const done = [...points.filter((p) => p < t), t]
	const nowPrice = at(t)
	const bonus = bonusAt(maxBonusBps, start, end, t)
	const label = `${formatNumber(nowPrice, 4)} · +${formatNumber(bonus / 100, 1)}%`
	const labelW = 14 + label.length * 7.4
	const labelX = x(t) + 12 + labelW > RIGHT ? x(t) - 12 - labelW : x(t) + 12
	const labelY = Math.max(2, y(nowPrice) - 26)
	const ticks = [high, (high + low) / 2, low]

	return (
		<svg
			role="img"
			aria-label={`Dutch auction: price falls from ${formatNumber(high, 4)} to ${formatNumber(low, 4)} over ${formatDuration(window)}; now ${formatNumber(nowPrice, 4)}.`}
			viewBox="0 0 640 200"
			style={{ width: "100%", height: "auto", display: "block" }}
		>
			<defs>
				<linearGradient id={gradient} x1="0" y1="0" x2="0" y2="1">
					<stop offset="0" stopColor="#E3A92B" stopOpacity=".25" />
					<stop offset="1" stopColor="#E3A92B" stopOpacity="0" />
				</linearGradient>
			</defs>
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
						{formatNumber(p, 3)}
					</text>
				))}
				<text x={LEFT} y="194">
					0
				</text>
				<text x={(LEFT + RIGHT) / 2 - 12} y="194">
					{formatDuration(window / 2)}
				</text>
				<text x={RIGHT - 34} y="194">
					{formatDuration(window)}
				</text>
			</g>
			<path
				d={`${path(done)} L${x(t).toFixed(1)} ${BOTTOM} L${LEFT} ${BOTTOM} Z`}
				fill={`url(#${gradient})`}
			/>
			<path
				d={path(points)}
				strokeWidth="2"
				strokeDasharray="4 6"
				fill="none"
				style={{ stroke: "rgba(var(--ov), .25)" }}
			/>
			<path
				d={path(done)}
				strokeWidth="2.5"
				fill="none"
				style={{ stroke: "var(--goldt)" }}
			/>
			<line
				x1={x(t)}
				y1={TOP + 8}
				x2={x(t)}
				y2={BOTTOM}
				stroke="rgba(242,197,102,.5)"
				strokeDasharray="3 4"
			/>
			<circle
				cx={x(t)}
				cy={y(nowPrice)}
				r="6"
				strokeWidth="3"
				style={{ fill: "var(--goldt)", stroke: "var(--bg)" }}
			/>
			<g fontFamily="Geist Mono, monospace" fontSize="12">
				<rect
					x={labelX}
					y={labelY}
					width={labelW}
					height="24"
					rx="6"
					stroke="rgba(242,197,102,.5)"
					style={{ fill: "var(--panel)" }}
				/>
				<text x={labelX + 10} y={labelY + 16} style={{ fill: "var(--goldt)" }}>
					{label}
				</text>
			</g>
		</svg>
	)
}
