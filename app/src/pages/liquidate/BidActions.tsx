import { useState } from "react"
import { GavelIcon, WalletIcon } from "../../components/icons"
import { AmountInput } from "../../components/ui/AmountInput"
import { CheckList, type Check } from "../../components/ui/CheckList"
import { Modal } from "../../components/ui/Modal"
import { Spinner } from "../../components/ui/Spinner"
import { KeyValues } from "../../components/ui/Stats"
import { TokenLine } from "../../components/ui/Token"
import { keys } from "../../data/protocol"
import { useTx } from "../../data/useTx"
import { useNow } from "../../hooks/useNow"
import { useWallet } from "../../hooks/useWallet"
import {
	auctionPrice,
	bonusAt,
	collateralForRepay,
	repayForCollateral,
} from "../../lib/auction"
import {
	formatHealth,
	formatNumber,
	formatPrice,
	formatToken,
	shortAddr,
} from "../../lib/format"
import { healthTone, viewPosition } from "../../lib/risk"
import {
	amountToInput,
	HF_SCALE,
	minBig,
	parseAmount,
	valueAt,
} from "../../lib/units"
import { type Liquidator, type WatchRow } from "./useLiquidator"

const toneOf = (hf: bigint) => {
	const t = healthTone(hf)
	return t === "none" ? undefined : t
}

/** The right-hand card: repay part of the debt in the selected auction. */
export const BidActions = ({
	l,
	row,
}: {
	l: Liquidator
	row: WatchRow | undefined
}) => {
	const [input, setInput] = useState("")
	const [confirming, setConfirming] = useState(false)
	const { run, busy } = useTx()
	const { connect, ensureWallet } = useWallet()

	const p = row?.position
	const a = p?.auction
	const now = useNow(1000, Boolean(a))
	const params = l.params
	const wallet = l.usdc?.balance ?? 0n
	const canSign = Boolean(l.address) && !l.watching
	const bonus =
		a && params && !a.paused
			? bonusAt(params.max_bonus_bps, Number(a.start), Number(a.end), now)
			: 0

	// the most the auction takes: what's left of the close factor, the
	// debt, and what the remaining collateral can pay for at this bonus
	const left = a && p ? minBig(a.max_repay - a.repaid, p.debt) : 0n
	const collateralCap =
		p && l.priceOk ? repayForCollateral(p.collateral, bonus, l.fairPrice) : 0n
	const max = minBig(left, collateralCap)

	const amount = parseAmount(input)
	const receive =
		amount && l.priceOk
			? minBig(
					collateralForRepay(amount, bonus, l.fairPrice),
					p?.collateral ?? 0n,
				)
			: 0n
	const worth = valueAt(receive, l.fairPrice)
	const profit = amount ? worth - amount : 0n
	const after =
		amount && p && params && l.priceOk
			? viewPosition({
					collateral: p.collateral - receive,
					debt: p.debt > amount ? p.debt - amount : 0n,
					price: l.price,
					maxLtvBps: params.max_ltv_bps,
					liqThresholdBps: params.liq_threshold_bps,
				}).healthFactor
			: undefined

	const problem = (() => {
		if (!p || !a) return "No live auction"
		if (!l.priceOk) return "No safe price right now"
		if (a.paused) return "The auction is paused"
		if (now >= Number(a.end)) return "The auction window ended"
		if (row?.healthFactor !== undefined && row.healthFactor >= HF_SCALE)
			return "The position is healthy again"
		if (!l.isLiquidator) return "Not an approved liquidator"
		if (!l.tbill?.authorized) return "Your tTBILL trustline isn't authorized"
		if (amount && amount > max) return `Max ${formatToken(max)} USDC`
		if (amount && amount > wallet) return "Not enough USDC in your wallet"
	})()

	const checks: Check[] = [
		{
			label: "You are an approved liquidator",
			state: l.isLiquidator ? "ok" : "bad",
		},
		{
			label: "You are on the tTBILL allowlist",
			state: l.tbill?.authorized ? "ok" : "bad",
		},
		{ label: "Price may drop further if you wait", state: "warn" },
	]

	const fill = (fraction: number) =>
		setInput(
			amountToInput(
				(minBig(max, wallet) * BigInt(Math.round(fraction * 100))) / 100n,
				7,
				7,
			),
		)

	const submit = async () => {
		if (!amount || !p || !l.address) return
		const liquidator = l.address
		const borrower = p.address
		const outcome = await run({
			label: `Bid ${formatToken(amount)} USDC`,
			contract: "market",
			build: ({ market }) =>
				market.bid({ liquidator, borrower, repay: amount }),
			invalidate: [
				keys.position(borrower),
				keys.market,
				keys.wallet(liquidator),
				keys.events,
			],
		})
		if (outcome.ok) {
			setInput("")
			setConfirming(false)
		}
	}

	/** Opens the confirmation once the wallet can sign. */
	const review = async () => {
		if (await ensureWallet()) setConfirming(true)
	}

	const label = !canSign
		? l.watching
			? "Connect a wallet to sign"
			: "Connect wallet"
		: (problem ?? (amount ? "Bid & repay" : "Enter an amount"))

	const unitPrice = auctionPrice(l.fairPrice, bonus)

	return (
		<section className="glass action-card col-side" aria-label="Bid in auction">
			<div className="row" style={{ justifyContent: "space-between" }}>
				<span className="panel-title">Bid in auction</span>
				{l.address && (
					<span className={`badge ${l.isLiquidator ? "b-ok" : "b-dim"}`}>
						{l.isLiquidator ? "Approved liquidator" : "Not approved"}
					</span>
				)}
			</div>
			{p && (
				<span className="small muted">
					Auction for <span className="mono">{shortAddr(p.address)}</span>
				</span>
			)}
			<TokenLine
				token="USDC"
				notes={[
					{ label: "Max", value: formatToken(max) },
					...(l.address
						? [{ label: "Wallet", value: formatToken(wallet, 0) }]
						: []),
				]}
			/>
			<AmountInput
				label="Repay amount"
				value={input}
				onChange={setInput}
				onMax={() => fill(1)}
				onPercent={fill}
				disabled={!a}
			/>
			<KeyValues
				boxed={false}
				rows={[
					{
						label: "Price now",
						value: l.priceOk ? `${formatPrice(unitPrice)} USDC / tTBILL` : "—",
					},
					{ label: "You receive", value: `${formatToken(receive)} tTBILL` },
					{ label: "Value received", value: `${formatToken(worth)} USDC` },
					{
						label: "Est. profit",
						value: amount
							? `${profit >= 0n ? "+" : ""}${formatToken(profit)} USDC (${formatNumber(bonus / 100, 1)}%)`
							: "—",
						tone: amount && profit > 0n ? "ok" : undefined,
					},
				]}
			/>
			<button
				type="button"
				className="btn btn-gold btn-lg"
				disabled={canSign && (!amount || Boolean(problem) || busy)}
				onClick={() => void (canSign ? review() : connect())}
			>
				<GavelIcon />
				{label}
			</button>
			<p className="footnote">
				Waiting lowers the price, but another approved liquidator may fill
				first.
			</p>

			<Modal
				open={confirming}
				title="Confirm bid"
				onClose={() => !busy && setConfirming(false)}
			>
				{amount && (
					<>
						<div className="inset" style={{ padding: "14px 16px" }}>
							<div className="small dim">You repay</div>
							<div
								className="mono"
								style={{ fontSize: 22, lineHeight: "30px" }}
							>
								{formatToken(amount)} <span className="dim small">USDC</span>
							</div>
						</div>
						<div className="inset" style={{ padding: "14px 16px" }}>
							<div className="small dim">You receive (at least)</div>
							<div
								className="mono"
								style={{ fontSize: 22, lineHeight: "30px" }}
							>
								{formatToken(receive)} <span className="dim small">tTBILL</span>
							</div>
						</div>
						<div className="cap">Transaction summary</div>
						<KeyValues
							boxed={false}
							rows={[
								{
									label: "Auction price",
									value: `${formatPrice(unitPrice)} (+${formatNumber(bonus / 100, 1)}%)`,
								},
								{
									label: "Borrower health after",
									value: after !== undefined ? formatHealth(after) : "—",
									tone: after !== undefined ? toneOf(after) : undefined,
								},
							]}
						/>
						<CheckList checks={checks} />
						<button
							type="button"
							className="btn btn-gold btn-lg"
							disabled={busy}
							onClick={() => void submit()}
						>
							{busy ? <Spinner /> : <WalletIcon />}
							{busy ? "Waiting for the network…" : "Sign with wallet"}
						</button>
					</>
				)}
			</Modal>
		</section>
	)
}
