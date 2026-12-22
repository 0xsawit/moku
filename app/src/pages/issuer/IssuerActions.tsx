import { useId, useState } from "react"
import { Notice } from "../../components/ui/Notice"
import { Segmented } from "../../components/ui/Segmented"
import { Spinner } from "../../components/ui/Spinner"
import { KeyValues } from "../../components/ui/Stats"
import { deployment, ORACLE_ASSET } from "../../config/deployment"
import { keys } from "../../data/protocol"
import { useTx } from "../../data/useTx"
import { useNow } from "../../hooks/useNow"
import {
	formatDuration,
	formatNumber,
	formatPrice,
	formatToken,
	shortAddr,
	timeAgo,
} from "../../lib/format"
import {
	CLOSED_NAV_MAX_AGE_SECS,
	marketHoursText,
	navSource,
} from "../../lib/oracle"
import { parseAmount } from "../../lib/units"
import styles from "./Issuer.module.css"
import { type IssuerDesk } from "./useIssuerDesk"

const TABS = ["Post NAV", "Bond"] as const
type Tab = (typeof TABS)[number]

/** Ledger time trails the wall clock a little; publish slightly in the past. */
const publishTimestamp = () => BigInt(Math.floor(Date.now() / 1000) - 30)

const NavForm = ({ d }: { d: IssuerDesk }) => {
	const id = useId()
	const [input, setInput] = useState("")
	const { run, busy } = useTx()
	const cfg = d.oracle?.cfg
	const source = cfg && navSource(cfg)
	const reading = d.oracle?.detail.readings.find((r) => r.id === source?.id)
	const previous = reading?.price
	const nav = parseAmount(input, 14)
	const now = useNow(15_000, Boolean(reading))
	const age = reading ? now - Number(reading.timestamp) : undefined
	// fresh for open-market hours (the source's max age), and for the
	// closed-market price and redemptions (96 h)
	const dueIn =
		source && age !== undefined ? Number(source.maxAge) - age : undefined
	const closedLeft =
		age !== undefined ? CLOSED_NAV_MAX_AGE_SECS - age : undefined
	const hours =
		cfg && marketHoursText(cfg, d.oracle?.detail.market_open ?? false)
	const isPublisher = d.isIssuer && source?.publisher === d.address

	const change =
		nav && previous
			? (Number(nav - previous) / Number(previous)) * 100
			: undefined
	const deviationBps =
		nav && d.oracle?.ok && d.oracle.detail.market_open
			? Math.round(
					(Math.abs(Number(nav - d.oracle.detail.price)) /
						Number(d.oracle.detail.price)) *
						10_000,
				)
			: undefined

	const submit = async () => {
		if (!nav || !source || !d.address) return
		const publisher = d.address
		const outcome = await run({
			label: `Post NAV ${formatPrice(nav)}`,
			contract: "oracle",
			build: ({ oracle }) =>
				oracle.publish({
					publisher,
					asset: ORACLE_ASSET.ttbill,
					source_id: source.id,
					price: nav,
					timestamp: publishTimestamp(),
				}),
			invalidate: [keys.oracle("ttbill"), keys.claims, keys.events],
		})
		if (outcome.ok) setInput("")
	}

	return (
		<>
			<div className={styles.formHead}>
				<span className={styles.formTitle}>Post NAV per share</span>
				{dueIn !== undefined && closedLeft !== undefined && (
					<span
						className={`badge ${dueIn > 0 ? "b-ok" : closedLeft > 0 ? "b-warn" : "b-bad"}`}
						title="The NAV counts for open-market hours while it is younger than the source's max age, and alone while closed for up to 96 h."
					>
						{dueIn > 0
							? `Due in ${formatDuration(dueIn)}`
							: closedLeft > 0
								? `Due now · closed price valid ${formatDuration(closedLeft)}`
								: "Expired"}
					</span>
				)}
			</div>
			<div className={`inset ${styles.field}`}>
				<label htmlFor={id} className="sr-only">
					NAV per share
				</label>
				<input
					id={id}
					className={`mono ${styles.fieldInput}`}
					inputMode="decimal"
					autoComplete="off"
					placeholder={previous ? formatPrice(previous) : "1.0000"}
					value={input}
					onChange={(e) => setInput(e.target.value)}
				/>
				<span className="muted">USD</span>
			</div>
			<KeyValues
				boxed={false}
				rows={[
					{
						label: "Previous NAV",
						value:
							previous && reading
								? `${formatPrice(previous)} · ${timeAgo(Number(reading.timestamp))}`
								: "—",
					},
					{
						label: "Change",
						value:
							change === undefined
								? "—"
								: `${change >= 0 ? "+" : ""}${formatNumber(change, 2)}%`,
						tone: change !== undefined && change < 0 ? "bad" : undefined,
					},
					{
						label: "Guarded price now",
						value: d.oracle?.ok
							? `${formatPrice(d.oracle.detail.price)} USDC`
							: "No safe price",
					},
					{
						label: "Deviation",
						value:
							deviationBps === undefined
								? "—"
								: `${deviationBps} bps of ${cfg?.max_deviation_bps ?? "—"}`,
						tone:
							deviationBps !== undefined &&
							cfg &&
							deviationBps > cfg.max_deviation_bps
								? "warn"
								: undefined,
					},
				]}
			/>
			{hours && (
				<div className={styles.formHead}>
					<span className="small muted">Fund market</span>
					<span className={`badge ${hours.open ? "b-ok" : "b-dim"}`}>
						{hours.text}
					</span>
				</div>
			)}
			<button
				type="button"
				className="btn btn-gold btn-lg"
				disabled={!isPublisher || !nav || busy}
				onClick={() => void submit()}
			>
				{busy && <Spinner />}
				{busy
					? "Waiting for the network…"
					: !d.isIssuer
						? "Issuer wallet only"
						: !isPublisher
							? "This wallet isn't the NAV publisher"
							: "Post NAV"}
			</button>
			<p className="footnote">
				While the US market is closed the market prices tTBILL at this NAV minus{" "}
				{cfg ? cfg.closed_haircut_bps / 100 : 2}%.
			</p>
		</>
	)
}

const BondForm = ({ d }: { d: IssuerDesk }) => {
	const id = useId()
	const [input, setInput] = useState("")
	const { run, busy } = useTx()
	const amount = parseAmount(input)
	const bond = d.issuer?.bond ?? 0n
	const min = d.issuer?.params.min_bond ?? 0n
	const wallet = d.usdc?.balance ?? 0n

	const act = async (kind: "post" | "withdraw") => {
		if (!amount) return
		const asset = deployment.ttbill
		const outcome = await run({
			label: `${kind === "post" ? "Top up" : "Withdraw"} ${formatToken(amount)} USDC bond`,
			contract: "registry",
			build: ({ registry }) =>
				kind === "post"
					? registry.post_bond({ asset, amount })
					: registry.withdraw_bond({ asset, amount }),
			invalidate: [keys.issuer, keys.allWallets],
		})
		if (outcome.ok) setInput("")
	}

	return (
		<>
			<span className={styles.formTitle}>USDC bond</span>
			<KeyValues
				boxed={false}
				rows={[
					{ label: "Balance", value: `${formatToken(bond)} USDC` },
					{
						label: "Supplier USDC protected",
						value: d.market ? `${formatToken(d.market.totalAssets)} USDC` : "—",
					},
					{ label: "Minimum", value: `${formatToken(min)} USDC` },
					{
						label: "Used for repayments",
						value: `${d.bondDraws.count} times · ${formatToken(d.bondDraws.total, 0)} USDC`,
					},
				]}
			/>
			<div className={`inset ${styles.field}`}>
				<label htmlFor={id} className="sr-only">
					Amount
				</label>
				<input
					id={id}
					className={`mono ${styles.fieldInput}`}
					inputMode="decimal"
					autoComplete="off"
					placeholder="0.00"
					value={input}
					onChange={(e) => setInput(e.target.value)}
				/>
				<span className="muted">USDC</span>
			</div>
			{d.isIssuer && (
				<span className="small dim">Wallet {formatToken(wallet)} USDC</span>
			)}
			<div className={styles.bondButtons}>
				<button
					type="button"
					className="btn btn-gold"
					disabled={!d.isIssuer || !amount || amount > wallet || busy}
					onClick={() => void act("post")}
				>
					Top up
				</button>
				<button
					type="button"
					className="btn"
					disabled={!d.isIssuer || !amount || bond - amount < min || busy}
					onClick={() => void act("withdraw")}
				>
					Withdraw
				</button>
			</div>
			<p className="footnote">
				Withdrawals can't take the bond below the minimum, and are refused while
				you are inactive or the redemption queue has pending claims. Below the
				minimum, new deposits and borrows stop.
			</p>
		</>
	)
}

export const IssuerActions = ({ d }: { d: IssuerDesk }) => {
	const [tab, setTab] = useState<Tab>("Post NAV")
	return (
		<section className="glass action-card col-side" aria-label="Issuer actions">
			<Segmented
				label="Issuer action"
				options={TABS}
				value={tab}
				onChange={setTab}
			/>
			{!d.isIssuer && (
				<Notice tone="info" title="Read-only">
					Only the tTBILL issuer can sign here
					{d.issuer ? ` (${shortAddr(d.issuer.info.issuer)})` : ""}.
				</Notice>
			)}
			{tab === "Post NAV" ? <NavForm d={d} /> : <BondForm d={d} />}
		</section>
	)
}
