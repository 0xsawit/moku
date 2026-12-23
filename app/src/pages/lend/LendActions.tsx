import { useState } from "react"
import { AmountInput } from "../../components/ui/AmountInput"
import { Segmented } from "../../components/ui/Segmented"
import { Spinner } from "../../components/ui/Spinner"
import { KeyValues, type KeyValue } from "../../components/ui/Stats"
import { TokenLine } from "../../components/ui/Token"
import { keys } from "../../data/protocol"
import { useTx } from "../../data/useTx"
import { useWallet } from "../../hooks/useWallet"
import { formatBps, formatToken, formatUsd } from "../../lib/format"
import { supplyAprBps } from "../../lib/rates"
import { amountToInput, BPS, minBig, parseAmount } from "../../lib/units"
import { type Lender } from "./useLender"

const TABS = ["Supply", "Withdraw"] as const
type Tab = (typeof TABS)[number]

const ceilDiv = (a: bigint, b: bigint) => (a + b - 1n) / b

export const LendActions = ({ l }: { l: Lender }) => {
	const [tab, setTab] = useState<Tab>("Supply")
	const [input, setInput] = useState("")
	/** The user asked for everything: burn every share, not a rounded amount */
	const [all, setAll] = useState(false)
	const { run, busy } = useTx()
	const { connect } = useWallet()

	const m = l.market
	const amount = parseAmount(input)
	const wallet = l.usdc?.balance ?? 0n
	const pool = m?.available ?? 0n
	const canSign = Boolean(l.address) && !l.watching

	const max = tab === "Supply" ? wallet : minBig(l.value, pool)
	const note =
		tab === "Supply"
			? { label: "Balance", value: formatToken(wallet) }
			: { label: "Supplied", value: formatToken(l.value) }

	/** mkUSDC to burn for `amount` tUSDC, rounded up, capped at the balance */
	const sharesFor = (a: bigint) => {
		if (!m || m.totalAssets === 0n) return 0n
		if (all) return l.shares
		return minBig(ceilDiv(a * m.totalShares, m.totalAssets), l.shares)
	}

	const problem = (() => {
		if (tab === "Supply") {
			if (m?.paused) return "The market is paused"
			if (!l.usdc?.exists) return "Add a USDC trustline first"
			if (amount && amount > wallet) return "Not enough USDC in your wallet"
		} else {
			if (l.shares === 0n) return "You have nothing supplied"
			if (amount && amount > l.value) return "That's more than you supplied"
			if (amount && amount > pool) return "Not enough idle USDC in the pool"
		}
	})()

	// supply APR after the deposit (more assets, same debt: utilization drops)
	const aprAfter =
		m && amount && tab === "Supply"
			? supplyAprBps(
					Math.min(
						10_000,
						Number(
							((m.totalDebt + m.state.in_redemption) * BPS) /
								(m.totalAssets + amount),
						),
					),
					m.rateModel,
				)
			: (m?.supplyAprBps ?? 0)

	const rows: KeyValue[] = [
		{ label: "Supply APR", value: formatBps(aprAfter), tone: "gold" },
		...(amount
			? [
					{
						label: `Est. earnings on ${formatToken(amount, 0)}`,
						value: `≈ ${formatUsd((amount * BigInt(aprAfter)) / BPS, 0)} / year`,
					},
				]
			: []),
		{ label: "Withdrawable now", value: `${formatToken(pool, 0)} USDC` },
		...(tab === "Withdraw" && amount
			? [
					{
						label: "mkUSDC burned",
						value: formatToken(sharesFor(amount)),
					},
				]
			: []),
	]

	const fill = (fraction: number) => {
		setAll(tab === "Withdraw" && fraction === 1 && max === l.value)
		setInput(
			amountToInput((max * BigInt(Math.round(fraction * 100))) / 100n, 7, 7),
		)
	}

	const submit = async () => {
		if (!amount || !l.address) return
		const who = l.address
		const invalidate = [
			keys.market,
			keys.supplier(who),
			keys.wallet(who),
			keys.events,
		]
		const outcome =
			tab === "Supply"
				? await run({
						label: `Supply ${formatToken(amount)} USDC`,
						contract: "market",
						build: ({ market }) => market.supply({ from: who, amount }),
						invalidate,
					})
				: await run({
						label: `Withdraw ${formatToken(amount)} USDC`,
						contract: "market",
						build: ({ market }) =>
							market.withdraw_supply({ to: who, shares: sharesFor(amount) }),
						invalidate,
					})
		if (outcome.ok) {
			setInput("")
			setAll(false)
		}
	}

	const label = !canSign
		? l.watching
			? "Connect a wallet to sign"
			: "Connect wallet"
		: (problem ??
			(amount ? `${tab} ${formatToken(amount)} USDC` : "Enter an amount"))

	return (
		<section
			className="glass action-card col-side"
			aria-label="Supply and withdraw"
		>
			<Segmented
				label="Action"
				options={TABS}
				value={tab}
				onChange={(t) => {
					setTab(t)
					setInput("")
					setAll(false)
				}}
			/>
			<TokenLine token="USDC" notes={l.address ? [note] : undefined} />
			<AmountInput
				value={input}
				onChange={(v) => {
					setInput(v)
					setAll(false)
				}}
				onMax={() => fill(1)}
				onPercent={fill}
				disabled={!l.address}
			/>
			<KeyValues boxed={false} rows={rows} />
			<button
				type="button"
				className="btn btn-gold btn-lg"
				disabled={canSign && (!amount || Boolean(problem) || busy)}
				onClick={() => (canSign ? void submit() : void connect())}
			>
				{busy && <Spinner />}
				{busy ? "Waiting for the network…" : label}
			</button>
			<p className="footnote">
				APR changes with utilization. USDC on testnet is mock tUSDC.
			</p>
		</section>
	)
}
