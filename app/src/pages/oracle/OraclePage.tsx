import { type SourceCfg, type SourceReading } from "guard-oracle"
import { useMemo, useState } from "react"
import { ExternalIcon } from "../../components/icons"
import { MarketBar } from "../../components/shell/MarketBar"
import { Segmented } from "../../components/ui/Segmented"
import { HeroStat, KeyValues } from "../../components/ui/Stats"
import { deployment } from "../../config/deployment"
import { pricePushesIn, useEvents } from "../../data/activity"
import { type OracleData, useOracle } from "../../data/protocol"
import { useNow } from "../../hooks/useNow"
import { formatAge, formatPrice, shortAddr, timeAgo } from "../../lib/format"
import {
	bpsFrom,
	CLOSED_NAV_MAX_AGE_SECS,
	formatSpan,
	isNav,
	marketHoursText,
	ORACLE_ERROR,
	sourceLabel,
	usedMedian,
} from "../../lib/oracle"
import { EXPLORER_URL, type ContractEvent } from "../../lib/stellar"
import styles from "./Oracle.module.css"
import { PriceHistory, SOURCE_COLORS } from "./PriceHistory"

const dash = "—"
const ASSETS = ["tTBILL", "USDC"] as const
type AssetName = (typeof ASSETS)[number]
const RANGES = ["24h", "7d", "All"] as const
type Range = (typeof RANGES)[number]

const STATUS: Record<SourceReading["status"]["tag"], [string, string]> = {
	Used: ["Used", "b-ok"],
	Stale: ["Stale", "b-bad"],
	Deviant: ["Excluded", "b-bad"],
	Missing: ["No price", "b-dim"],
	Failed: ["Failed", "b-bad"],
	Ignored: ["Not needed", "b-dim"],
}

/** Big price with the last digits dimmed, like the design: 1.0<dim>412</dim> */
const SplitPrice = ({ price }: { price: bigint }) => {
	const text = formatPrice(price)
	return (
		<>
			{text.slice(0, 3)}
			<span className="dim">{text.slice(3)}</span>
		</>
	)
}

/** The largest |reading − median| among the readings used, in bps. */
const maxDeviation = (o: OracleData) => {
	const median = usedMedian(o.detail.readings)
	if (!median) return undefined
	let max = 0
	for (const r of o.detail.readings) {
		if (r.status.tag !== "Used" || r.price === undefined) continue
		const d = Math.abs(bpsFrom(r.price, median))
		if (d > max) max = d
	}
	return max
}

const ruleFor = (
	o: OracleData,
	r: SourceReading,
	src: SourceCfg | undefined,
	now: number,
) => {
	if (!src) return dash
	const age = formatSpan(Number(src.max_age_secs))
	const dev = o.cfg.max_deviation_bps
	switch (r.status.tag) {
		case "Used":
			return !o.detail.market_open && isNav(src)
				? `NAV under ${formatSpan(CLOSED_NAV_MAX_AGE_SECS)} old, minus ${o.cfg.closed_haircut_bps / 100}%`
				: `Fresh, within ${dev} bps`
		case "Stale":
			return !o.detail.market_open && isNav(src)
				? `Older than ${formatSpan(CLOSED_NAV_MAX_AGE_SECS)}`
				: `Older than ${age} (${formatAge(Number(r.timestamp), now)})`
		case "Deviant":
			return `More than ${dev} bps from the median`
		case "Missing":
			return "Nothing published yet"
		case "Failed":
			return "Feed call failed"
		case "Ignored":
			return "Market closed: only the NAV counts"
	}
}

const eventText = (e: ContractEvent, sourcesById: Map<number, SourceCfg>) => {
	switch (e.name) {
		case "price_pushed": {
			const id = Number(e.topics[1])
			const src = sourcesById.get(id)
			const name = src ? sourceLabel(src).name : `Source ${id}`
			const price = formatPrice(BigInt(e.data.price as bigint))
			return src && isNav(src)
				? `Issuer posted NAV ${price}`
				: `${name} pushed ${price}`
		}
		case "asset_set":
			return "Feeds and guard rules updated"
		case "hours_set":
			return "Market hours changed"
		case "publisher_set":
			return `Publisher for source ${String(e.topics[1])} changed`
		case "asset_removed":
			return "Asset removed"
		default:
			return e.name.replace(/_/g, " ")
	}
}

const sameAsset = (topic: unknown, asset: AssetName) =>
	Array.isArray(topic) &&
	(asset === "tTBILL"
		? topic[0] === "Stellar" && topic[1] === deployment.ttbill
		: topic[0] === "Other" && topic[1] === "USDC")

const OraclePage = () => {
	const [asset, setAsset] = useState<AssetName>("tTBILL")
	const [range, setRange] = useState<Range>("All")
	const now = useNow(15_000)
	const ttbill = useOracle("ttbill")
	const usdc = useOracle("usdc")
	const events = useEvents()
	const o = (asset === "tTBILL" ? ttbill : usdc).data
	const key = asset === "tTBILL" ? "ttbill" : "usdc"

	const pushes = useMemo(
		() => pricePushesIn(events.data ?? [], key),
		[events.data, key],
	)
	const oracleEvents = useMemo(
		() =>
			(events.data ?? [])
				.filter(
					(e) =>
						e.contractId === deployment.oracle && sameAsset(e.topics[0], asset),
				)
				.reverse()
				.slice(0, 8),
		[events.data, asset],
	)

	const { sourcesById, pushSources, navSrc, minAge, maxAge } = useMemo(() => {
		const byId = new Map<number, SourceCfg>()
		const push: SourceCfg[] = []
		let nav: SourceCfg | undefined
		let min = Infinity
		let max = -Infinity
		for (const s of o?.cfg.sources ?? []) {
			byId.set(s.id, s)
			if (s.kind.tag === "Push") push.push(s)
			if (!nav && isNav(s)) nav = s
			const age = Number(s.max_age_secs)
			if (age < min) min = age
			if (age > max) max = age
		}
		return {
			sourcesById: byId,
			pushSources: push,
			navSrc: nav,
			minAge: min === Infinity ? 0 : min,
			maxAge: max === -Infinity ? 0 : max,
		}
	}, [o?.cfg.sources])

	const median = o ? usedMedian(o.detail.readings) : undefined
	const dev = o ? maxDeviation(o) : undefined
	const total = o?.cfg.sources.length ?? 0
	const navReading = navSrc
		? o?.detail.readings.find((r) => r.id === navSrc.id)
		: undefined
	const hours = o && marketHoursText(o.cfg, o.detail.market_open)
	const unit = asset === "tTBILL" ? "USDC" : "USD"

	const stats = [
		{
			label: "Guarded price",
			value: o?.ok
				? `${formatPrice(o.detail.price)} ${unit}`
				: o
					? "Refused"
					: dash,
			tone: o && !o.ok ? ("bad" as const) : undefined,
		},
		{
			label: "Quorum",
			value: o ? `${o.detail.used} / ${total} used` : dash,
			tone:
				o && o.detail.market_open && o.detail.used < o.cfg.quorum
					? ("bad" as const)
					: undefined,
		},
		{
			label: "Oldest input",
			value:
				o && o.detail.timestamp > 0n
					? timeAgo(Number(o.detail.timestamp), now)
					: dash,
		},
		{ label: "Max deviation", value: dev !== undefined ? `${dev} bps` : dash },
		navSrc && navReading
			? {
					label: "NAV age",
					value: `${formatAge(Number(navReading.timestamp), now)} of ${formatSpan(
						o?.detail.market_open
							? Number(navSrc.max_age_secs)
							: CLOSED_NAV_MAX_AGE_SECS,
					)}`,
				}
			: { label: "Quote", value: o?.cfg.quote.tag === "Usd" ? "USD" : "USDC" },
		{
			label: "Haircut",
			value: o
				? o.detail.market_open
					? "0% (open)"
					: `${o.cfg.closed_haircut_bps / 100}% (closed)`
				: dash,
		},
	]

	let from = now - 3600
	if (range === "24h") {
		from = now - 86_400
	} else if (range === "7d") {
		from = now - 7 * 86_400
	} else {
		for (const p of pushes) {
			if (p.timestamp < from) from = p.timestamp
		}
	}

	return (
		<>
			<MarketBar
				stats={stats}
				subtitle={`Guard oracle · ${asset === "tTBILL" ? "tTBILL priced in USDC" : "USDC in USD, the quote for tTBILL"}`}
			/>
			<section className={`glass ${styles.hero}`}>
				<div className={styles.switch}>
					<Segmented
						label="Asset"
						options={ASSETS}
						value={asset}
						onChange={setAsset}
					/>
				</div>
				<HeroStat
					label={`Guarded price (${unit})`}
					tone={o && !o.ok ? "bad" : undefined}
					value={
						o?.ok ? <SplitPrice price={o.detail.price} /> : o ? "Refused" : dash
					}
				/>
				<HeroStat
					label="Feeds used"
					value={
						o ? (
							<>
								{o.detail.used} <span className="dim">of {total}</span>
							</>
						) : (
							dash
						)
					}
				/>
				<HeroStat
					label="Max deviation"
					value={
						o ? (
							<>
								{dev ?? 0}{" "}
								<span className="dim">bps / {o.cfg.max_deviation_bps}</span>
							</>
						) : (
							dash
						)
					}
				/>
				{o && !o.ok && (
					<div className={`small bad ${styles.heroNote}`}>
						No safe price:{" "}
						{ORACLE_ERROR[o.detail.error] ?? `error ${o.detail.error}`}. New
						borrows, collateral withdrawals and auctions wait until it recovers;
						repaying always works.
					</div>
				)}
				{asset === "USDC" && (
					<div className={`small dim ${styles.heroNote}`}>
						The oracle reads Reflector, RedStone and Chainlink live on every
						price call; their history isn't stored on-chain.
					</div>
				)}
				{asset === "tTBILL" && o?.ok && usdc.data?.ok && median && (
					<div className={`small dim ${styles.heroNote}`}>
						{o.detail.market_open ? "USD median" : "NAV − haircut"} ÷ USDC{" "}
						{formatPrice(usdc.data.detail.price)} ={" "}
						{formatPrice(o.detail.price)} USDC per tTBILL
					</div>
				)}
			</section>
			<div className="columns">
				<div className="col-main">
					{asset === "tTBILL" && o && (
						<section className={`glass ${styles.section}`}>
							<div className={styles.chartHead}>
								<div>
									<h2 className="cap">tTBILL price by source (USD)</h2>
									<div className={`mono ${styles.chartPrice}`}>
										{median ? formatPrice(median) : dash}
									</div>
								</div>
								<Segmented
									label="Range"
									options={RANGES}
									value={range}
									onChange={setRange}
								/>
							</div>
							<div className={`inset ${styles.chart}`}>
								<PriceHistory
									pushes={pushes}
									sources={pushSources}
									from={from}
									to={now}
								/>
							</div>
							<div className={styles.legend}>
								{pushSources.map((s, i) => (
									<span key={s.id} className={styles.legendItem}>
										<span
											className={styles.swatch}
											style={{ background: SOURCE_COLORS[i] }}
										/>
										{sourceLabel(s).name}
									</span>
								))}
							</div>
						</section>
					)}
					<section className="glass panel-table">
						<div className="panel-head">
							<h2 className="panel-title">Feeds right now</h2>
							<a
								className="mono small dim"
								href={`${EXPLORER_URL}/contract/${deployment.oracle}`}
								target="_blank"
								rel="noreferrer"
							>
								guard-oracle · {shortAddr(deployment.oracle)}{" "}
								<ExternalIcon size={12} />
							</a>
						</div>
						<div className="table-scroll">
							<table className="tbl">
								<thead>
									<tr>
										<th className="cap">Source</th>
										<th className="cap r">Price (USD)</th>
										<th className="cap r">Age</th>
										<th className="cap r">vs median</th>
										<th className="cap">Status</th>
										<th className="cap">Rule</th>
									</tr>
								</thead>
								<tbody>
									{!o && (
										<tr>
											<td colSpan={6} className="empty">
												Reading the oracle…
											</td>
										</tr>
									)}
									{o?.detail.readings.map((r) => {
										const src = sourcesById.get(r.id)
										const label = src
											? sourceLabel(src)
											: { name: `#${r.id}`, kind: "" }
										const [status, badge] = STATUS[r.status.tag]
										const vs =
											r.price !== undefined && median
												? bpsFrom(r.price, median)
												: undefined
										return (
											<tr key={r.id}>
												<td>
													<div>{label.name}</div>
													<div className="small dim">{label.kind}</div>
												</td>
												<td className="mono r">
													{r.price !== undefined ? formatPrice(r.price) : dash}
												</td>
												<td className="mono r">
													{r.timestamp > 0n
														? formatAge(Number(r.timestamp), now)
														: dash}
												</td>
												<td className="mono r">
													{vs === undefined
														? dash
														: `${vs > 0 ? "+" : vs < 0 ? "−" : ""}${Math.abs(vs)} bps`}
												</td>
												<td>
													<span className={`badge ${badge}`}>{status}</span>
												</td>
												<td className="small muted">
													{ruleFor(o, r, src, now)}
												</td>
											</tr>
										)
									})}
								</tbody>
							</table>
						</div>
					</section>
				</div>
				<div className="col-side">
					<section className={`glass ${styles.section}`}>
						<h2 className="panel-title">Guard rules</h2>
						<KeyValues
							rows={
								o
									? [
											{
												label: "Quorum",
												value: `${o.cfg.quorum} of ${total} feeds`,
											},
											{
												label: "Max feed age",
												value:
													minAge === maxAge
														? formatSpan(minAge)
														: `${formatSpan(minAge)} – ${formatSpan(maxAge)}`,
											},
											...(navSrc
												? [
														{
															label: "Max NAV age (closed)",
															value: formatSpan(CLOSED_NAV_MAX_AGE_SECS),
														},
													]
												: []),
											{
												label: "Max deviation",
												value: `${o.cfg.max_deviation_bps} bps`,
											},
											{
												label: "Closed-market haircut",
												value: `${o.cfg.closed_haircut_bps / 100}%`,
											},
											{
												label: "Market now",
												value: hours?.text ?? dash,
												tone: hours && !hours.open ? "warn" : undefined,
											},
										]
									: []
							}
						/>
						<p className="small muted" style={{ margin: 0 }}>
							If fewer than {o?.cfg.quorum ?? 2} feeds pass, Moku pauses new
							borrows, collateral withdrawals and auctions until prices recover.
							Repaying always works.
						</p>
					</section>
					<section className={`glass ${styles.section}`}>
						<h2 className="panel-title">Events</h2>
						{oracleEvents.length === 0 && (
							<span className="small dim">
								{events.isPending ? "Loading events…" : "No events yet."}
							</span>
						)}
						<div className={styles.events}>
							{oracleEvents.map((e) => (
								<a
									key={e.id}
									className={styles.event}
									href={`${EXPLORER_URL}/tx/${e.txHash}`}
									target="_blank"
									rel="noreferrer"
								>
									<span className={styles.eventDot} aria-hidden="true" />
									<div>
										<div className="small">{eventText(e, sourcesById)}</div>
										<div className="mono small dim">
											{new Date(e.at).toLocaleString([], {
												month: "short",
												day: "numeric",
												hour: "2-digit",
												minute: "2-digit",
											})}
										</div>
									</div>
								</a>
							))}
						</div>
					</section>
				</div>
			</div>
		</>
	)
}

export default OraclePage
