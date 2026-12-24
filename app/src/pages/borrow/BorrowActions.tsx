import { useImperativeHandle, useRef, useState, type Ref } from "react"
import { WalletIcon } from "../../components/icons"
import {
	AmountInput,
	type AmountInputHandle,
} from "../../components/ui/AmountInput"
import { CheckList, type Check } from "../../components/ui/CheckList"
import { Collapse } from "../../components/ui/Collapse"
import { Modal } from "../../components/ui/Modal"
import { Segmented } from "../../components/ui/Segmented"
import { Spinner } from "../../components/ui/Spinner"
import { KeyValues, type KeyValue } from "../../components/ui/Stats"
import {
	TokenLine,
	type TokenNote,
	type TokenSymbol,
} from "../../components/ui/Token"
import { keys } from "../../data/protocol"
import { useTx } from "../../data/useTx"
import { useWallet } from "../../hooks/useWallet"
import {
	formatBps,
	formatHealth,
	formatPrice,
	formatRatio,
	formatToken,
	formatUsd,
} from "../../lib/format"
import { prefersReducedMotion } from "../../lib/motion"
import { describeOracle } from "../../lib/oracle"
import { borrowAprBps } from "../../lib/rates"
import {
	freeCollateral,
	healthTone,
	viewPosition,
	type PositionView,
} from "../../lib/risk"
import {
	amountToInput,
	BPS,
	HF_SCALE,
	minBig,
	parseAmount,
	valueAt,
} from "../../lib/units"
import { HealthPreview } from "./HealthPreview"
import { type Borrower } from "./useBorrower"

export const BORROW_TABS = ["Deposit", "Borrow", "Repay", "Withdraw"] as const
export type BorrowTab = (typeof BORROW_TABS)[number]

const UNIT: Record<BorrowTab, TokenSymbol> = {
	Deposit: "tTBILL",
	Borrow: "USDC",
	Repay: "USDC",
	Withdraw: "tTBILL",
}

export interface BorrowActionsHandle {
	/** Shows a tab and puts the cursor in its amount field. */
	open: (tab: BorrowTab) => void
}

/** Room left for interest that accrues between signing and execution. */
const withMargin = (amount: bigint) => amount + amount / 10_000n + 1n
const lessMargin = (amount: bigint) => (amount * 999n) / 1000n

interface Plan {
	/** What the MAX button fills in */
	max: bigint
	/** The line under the token name */
	note: TokenNote
	/** Why the action can't go ahead, or undefined */
	problem?: string
	/** Position after the action */
	collateral: bigint
	debt: bigint
}

/** Max, availability and blocking problems for one tab and amount. */
const planFor = (
	tab: BorrowTab,
	amount: bigint | undefined,
	b: Borrower,
): Plan => {
	const collateral = b.position?.collateral ?? 0n
	const debt = b.position?.debt ?? 0n
	const status = b.position?.status ?? "Active"
	const tbillBalance = b.tbill?.balance ?? 0n
	const usdcBalance = b.usdc?.balance ?? 0n
	const a = amount ?? 0n

	const statusProblem =
		status !== "Active"
			? `Your position is ${status === "InAuction" ? "in an auction" : status === "InRedemption" ? "in redemption" : status.toLowerCase()}`
			: undefined
	const accessProblem = !b.tbill?.exists
		? "Add a tTBILL trustline first"
		: !b.tbill.authorized
			? "The issuer hasn't allowlisted this wallet"
			: b.position?.frozen
				? "The issuer froze this position"
				: undefined
	const bondProblem =
		b.issuer && !b.issuer.bondOk
			? "The issuer bond is below minimum"
			: undefined
	const priceProblem = !b.priceOk ? "No safe tTBILL price right now" : undefined

	switch (tab) {
		case "Deposit": {
			return {
				max: tbillBalance,
				note: { label: "Balance", value: formatToken(tbillBalance) },
				collateral: collateral + a,
				debt,
				problem:
					accessProblem ??
					statusProblem ??
					bondProblem ??
					(a > tbillBalance ? "Not enough tTBILL in your wallet" : undefined),
			}
		}
		case "Borrow": {
			const limitLeft = b.view?.available ?? 0n
			const pool = b.market?.available ?? 0n
			const capLeft = b.params
				? b.params.borrow_cap -
					(b.market?.totalDebt ?? 0n) -
					(b.market?.state.in_redemption ?? 0n)
				: 0n
			const max = lessMargin(
				minBig(minBig(limitLeft, pool), capLeft > 0n ? capLeft : 0n),
			)
			return {
				max: max > 0n ? max : 0n,
				note: { label: "Available", value: formatToken(limitLeft) },
				collateral,
				debt: debt + a,
				problem:
					(b.market?.paused ? "The market is paused" : undefined) ??
					accessProblem ??
					statusProblem ??
					bondProblem ??
					priceProblem ??
					(!b.usdc?.exists ? "Add a USDC trustline first" : undefined) ??
					(collateral === 0n ? "Deposit tTBILL first" : undefined) ??
					(a > limitLeft ? "That's over your borrow limit" : undefined) ??
					(a > pool ? "Not enough USDC in the pool" : undefined) ??
					(a > capLeft ? "The market's borrow cap is reached" : undefined),
			}
		}
		case "Repay": {
			const max = minBig(usdcBalance, withMargin(debt))
			return {
				max: debt > 0n ? max : 0n,
				note: { label: "Debt", value: formatToken(debt) },
				collateral,
				debt: a >= debt ? 0n : debt - a,
				problem:
					(status === "InRedemption"
						? "Your debt is settled by the redemption queue"
						: undefined) ??
					(debt === 0n ? "You have no debt to repay" : undefined) ??
					(a > usdcBalance ? "Not enough USDC in your wallet" : undefined),
			}
		}
		case "Withdraw": {
			const free =
				b.inputs && (debt === 0n || b.priceOk)
					? freeCollateral(b.inputs, b.inputs.maxLtvBps)
					: 0n
			const remaining = a > collateral ? 0n : collateral - a
			const after =
				b.inputs && viewPosition({ ...b.inputs, collateral: remaining, debt })
			return {
				max: free,
				note: { label: "Free", value: formatToken(free) },
				collateral: remaining,
				debt,
				problem:
					accessProblem ??
					statusProblem ??
					(collateral === 0n ? "You have no collateral" : undefined) ??
					(a > collateral ? "That's more than your collateral" : undefined) ??
					(debt > 0n ? priceProblem : undefined) ??
					(after && debt > 0n && after.healthFactor < HF_SCALE
						? "That would push your health factor below 1"
						: undefined),
			}
		}
	}
}

const summaryFor = (
	tab: BorrowTab,
	amount: bigint,
	b: Borrower,
	next: PositionView | undefined,
	plan: Plan,
): KeyValue[] => {
	const ltv = next ? formatRatio(next.ltv) : "—"
	const liq =
		next && next.liquidationPrice > 0n
			? `${formatPrice(next.liquidationPrice)} USDC`
			: "—"
	switch (tab) {
		case "Borrow": {
			const m = b.market
			const apr =
				m && m.totalAssets > 0n
					? borrowAprBps(
							Math.min(
								10_000,
								Number(
									((m.totalDebt + m.state.in_redemption + amount) * BPS) /
										m.totalAssets,
								),
							),
							m.rateModel,
						)
					: 0
			return [
				{ label: "Borrow APR", value: formatBps(apr) },
				{
					label: `Interest on ${formatToken(amount, 0)} USDC`,
					value: `≈ ${formatUsd((amount * BigInt(apr)) / BPS, 0)} / year`,
				},
				{ label: "New LTV", value: ltv },
				{ label: "New liquidation price", value: liq },
			]
		}
		case "Repay":
			return [
				{ label: "Remaining debt", value: `${formatToken(plan.debt)} USDC` },
				{ label: "New LTV", value: ltv },
				{ label: "New liquidation price", value: liq },
			]
		case "Deposit":
			return [
				{
					label: "Collateral after",
					value: `${formatToken(plan.collateral)} tTBILL`,
				},
				{
					label: "New borrow limit",
					value: next ? formatUsd(next.borrowLimit) : "—",
				},
				{ label: "New LTV", value: ltv },
				{ label: "New liquidation price", value: liq },
			]
		case "Withdraw":
			return [
				{
					label: "Collateral after",
					value: `${formatToken(plan.collateral)} tTBILL`,
				},
				{
					label: "New borrow limit",
					value: next ? formatUsd(next.borrowLimit) : "—",
				},
				{ label: "New LTV", value: ltv },
				{ label: "New liquidation price", value: liq },
			]
	}
}

export const BorrowActions = ({
	b,
	ref,
}: {
	b: Borrower
	ref?: Ref<BorrowActionsHandle>
}) => {
	const [tab, setTab] = useState<BorrowTab>("Deposit")
	const [input, setInput] = useState("")
	const [confirming, setConfirming] = useState(false)
	const { run, busy } = useTx()
	const { connect, ensureWallet } = useWallet()

	const unit = UNIT[tab]
	const amount = parseAmount(input)
	const plan = planFor(tab, amount, b)
	const next =
		b.inputs &&
		viewPosition({ ...b.inputs, collateral: plan.collateral, debt: plan.debt })
	const current = b.view?.healthFactor ?? 0n
	const summary = amount ? summaryFor(tab, amount, b, next, plan) : []
	const oracle = describeOracle(b.oracle)

	const switchTab = (t: BorrowTab) => {
		setInput("")
		setTab(t)
	}

	const cardRef = useRef<HTMLElement>(null)
	const amountRef = useRef<AmountInputHandle>(null)
	useImperativeHandle(ref, () => ({
		open: (t) => {
			// Keep a typed amount if its tab is already open
			if (t !== tab) switchTab(t)
			amountRef.current?.prompt()
			// On narrow screens the card is below the positions. The sticky header
			// is measured because its height changes with the wallet's badges.
			const top = cardRef.current?.getBoundingClientRect().top ?? 0
			const header =
				document.querySelector("header")?.getBoundingClientRect().bottom ?? 0
			if (top < header || top > window.innerHeight / 2) {
				window.scrollBy({
					top: top - header - 12,
					behavior: prefersReducedMotion() ? "auto" : "smooth",
				})
			}
		},
	}))
	const fill = (fraction: number) =>
		setInput(
			amountToInput((plan.max * BigInt(Math.round(fraction * 100))) / 100n),
		)

	const checks: Check[] = [
		{
			label:
				oracle.state === "ok"
					? `Oracle quorum met (${oracle.text.replace("Oracle ", "")})`
					: oracle.text,
			state:
				oracle.state === "ok" ? "ok" : oracle.state === "down" ? "bad" : "warn",
		},
		{
			label: b.tbill?.authorized
				? "Wallet allowlisted by the issuer"
				: "Wallet not allowlisted",
			state: b.tbill?.authorized ? "ok" : "bad",
		},
		{
			label: b.position?.frozen ? "Position frozen" : "Position not frozen",
			state: b.position?.frozen ? "bad" : "ok",
		},
		{
			label: b.issuer?.bondOk ? "Issuer bond above minimum" : "Issuer bond low",
			state: b.issuer?.bondOk ? "ok" : "warn",
		},
	]

	const submit = async () => {
		if (!amount || !b.address) return
		const who = b.address
		const label = `${tab} ${formatToken(amount)} ${unit}`
		const outcome = await run({
			label,
			contract: "market",
			build: ({ market }) => {
				switch (tab) {
					case "Deposit":
						return market.deposit_collateral({ from: who, amount })
					case "Borrow":
						return market.borrow({ borrower: who, amount })
					case "Repay":
						return market.repay({ from: who, on_behalf: who, amount })
					case "Withdraw":
						return market.withdraw_collateral({ to: who, amount })
				}
			},
			invalidate: [keys.market, keys.position(who), keys.wallet(who)],
		})
		if (outcome.ok) {
			setConfirming(false)
			setInput("")
		}
	}

	/** Opens the confirmation once the wallet can sign. */
	const review = async () => {
		if (await ensureWallet()) setConfirming(true)
	}

	const canSign = Boolean(b.address) && !b.watching
	const actionLabel = !canSign
		? b.watching
			? "Connect a wallet to sign"
			: "Connect wallet"
		: (plan.problem ??
			(amount ? `${tab} ${formatToken(amount)} ${unit}` : "Enter an amount"))

	return (
		<section
			ref={cardRef}
			className="glass action-card col-side"
			aria-label="Borrow and repay"
		>
			<Segmented
				label="Action"
				options={BORROW_TABS}
				value={tab}
				onChange={switchTab}
			/>
			<TokenLine token={unit} notes={b.address ? [plan.note] : undefined} />
			<AmountInput
				ref={amountRef}
				value={input}
				onChange={setInput}
				maxLabel={tab === "Borrow" ? "SAFE MAX" : "MAX"}
				onMax={() => setInput(amountToInput(plan.max, 7, 7))}
				onPercent={fill}
				disabled={!b.address}
			/>
			<Collapse open={Boolean(b.address && b.view && next)} gap={16}>
				{next && <HealthPreview current={current} next={next.healthFactor} />}
			</Collapse>
			<Collapse open={summary.length > 0} gap={16}>
				<KeyValues boxed={false} rows={summary} />
			</Collapse>
			<button
				type="button"
				className="btn btn-gold btn-lg"
				disabled={canSign && (!amount || Boolean(plan.problem))}
				onClick={() => void (canSign ? review() : connect())}
			>
				{actionLabel}
			</button>
			<p className="footnote">
				Allowlist and freeze status are checked again when you sign.
			</p>

			<Modal
				open={confirming}
				title={`Confirm ${tab.toLowerCase()}`}
				onClose={() => !busy && setConfirming(false)}
			>
				{amount && (
					<>
						<div className="inset" style={{ padding: "14px 16px" }}>
							<div className="row" style={{ justifyContent: "space-between" }}>
								<div>
									<div className="small dim">You {tab.toLowerCase()}</div>
									<div
										className="mono"
										style={{ fontSize: 22, lineHeight: "30px" }}
									>
										{formatToken(amount)}{" "}
										<span className="dim small">
											(
											{formatUsd(
												unit === "USDC" ? amount : valueAt(amount, b.price),
											)}
											)
										</span>
									</div>
								</div>
								<span className="badge b-gold">{unit}</span>
							</div>
						</div>
						<div className="inset" style={{ padding: "14px 16px" }}>
							<div className="small dim">Collateral after</div>
							<div className="mono">
								{formatToken(plan.collateral)} tTBILL{" "}
								<span className="dim">
									({formatUsd(valueAt(plan.collateral, b.price))})
								</span>
							</div>
						</div>
						<div className="cap">Transaction summary</div>
						<KeyValues
							boxed={false}
							rows={[
								...summary,
								{
									label: "New health factor",
									value: next ? formatHealth(next.healthFactor) : "—",
									tone:
										next && healthTone(next.healthFactor) !== "none"
											? (healthTone(next.healthFactor) as "ok" | "warn" | "bad")
											: undefined,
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
