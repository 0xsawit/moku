import { nativeToScVal } from "@stellar/stellar-sdk"
import { useState } from "react"
import { UndoIcon } from "../../components/icons"
import { CheckList } from "../../components/ui/CheckList"
import { Modal } from "../../components/ui/Modal"
import { Spinner } from "../../components/ui/Spinner"
import { KeyValues } from "../../components/ui/Stats"
import { AddressChip } from "../../components/ui/Token"
import { deployment, TTBILL } from "../../config/deployment"
import { type PositionData } from "../../data/account"
import { keys } from "../../data/protocol"
import { useTx } from "../../data/useTx"
import { formatToken, formatUsd } from "../../lib/format"
import { invokeContract } from "../../lib/stellar"
import { minBig, valueAt } from "../../lib/units"

type Step = "idle" | "clawback" | "reconcile" | "done"

/**
 * The issuer takes a frozen borrower's tTBILL back from the market (SAC
 * `clawback` on the market's balance), then `reconcile` books it against
 * that borrower and the issuer bond repays their debt. Two transactions.
 */
export const ClawbackModal = ({
	position,
	bond,
	price,
	onClose,
}: {
	position: PositionData | undefined
	bond: bigint
	price: bigint
	onClose: () => void
}) => {
	const { track, run, busy } = useTx()
	const [step, setStep] = useState<Step>("idle")
	const p = position
	const covered = p ? minBig(p.debt, bond) : 0n

	const confirm = async () => {
		if (!p) return
		const amount = p.collateral
		const borrower = p.address
		if (step === "idle") {
			setStep("clawback")
			const taken = await track(
				`Claw back ${formatToken(amount)} tTBILL`,
				async (issuer, sign) => ({
					value: undefined,
					hash: await invokeContract(
						issuer,
						TTBILL.sac,
						"clawback",
						[
							nativeToScVal(deployment.market, { type: "address" }),
							nativeToScVal(amount, { type: "i128" }),
						],
						"tTBILL",
						sign,
					),
				}),
				[keys.holders, keys.market],
			)
			if (!taken.ok) return setStep("idle")
		}
		setStep("reconcile")
		const booked = await run({
			label: "Reconcile the clawback",
			contract: "market",
			build: ({ market }) => market.reconcile({ borrower }),
			invalidate: [
				keys.market,
				keys.issuer,
				keys.position(borrower),
				keys.events,
			],
		})
		setStep(booked.ok ? "done" : "reconcile")
	}

	const close = () => {
		if (busy) return
		setStep("idle")
		onClose()
	}

	return (
		<Modal open={Boolean(p)} title="Claw back collateral" onClose={close}>
			{p && (
				<>
					<div className="inset" style={{ padding: "14px 16px" }}>
						<div className="row" style={{ justifyContent: "space-between" }}>
							<div>
								<div className="small dim">From wallet</div>
								<AddressChip address={p.address} />
							</div>
							<span className="badge b-info">Frozen</span>
						</div>
					</div>
					<div className="inset" style={{ padding: "14px 16px" }}>
						<div className="small dim">You claw back</div>
						<div className="mono" style={{ fontSize: 18 }}>
							{formatToken(p.collateral)} tTBILL{" "}
							<span className="dim">
								({formatUsd(valueAt(p.collateral, price))})
							</span>
						</div>
					</div>
					<div className="cap">What happens</div>
					<KeyValues
						boxed={false}
						rows={[
							{
								label: "Debt repaid from your bond",
								value: `${formatToken(covered)} USDC`,
							},
							{
								label: "Bond after",
								value: `${formatToken(bond - covered)} USDC`,
							},
							{
								label: "Bad debt (bond short)",
								value: `${formatToken(p.debt - covered)} USDC`,
								tone: p.debt > covered ? "bad" : undefined,
							},
							{ label: "Borrower position", value: "Closed" },
						]}
					/>
					<CheckList
						checks={[
							{ label: "Wallet is frozen", state: "ok" },
							{
								label:
									p.debt <= bond
										? "Bond covers the full debt"
										: "Bond doesn't cover the full debt",
								state: p.debt <= bond ? "ok" : "warn",
							},
							{ label: "This cannot be undone", state: "warn" },
						]}
					/>
					{step === "done" ? (
						<button type="button" className="btn btn-lg" onClick={close}>
							Done
						</button>
					) : (
						<button
							type="button"
							className="btn btn-danger btn-lg"
							disabled={busy}
							onClick={() => void confirm()}
						>
							{busy ? <Spinner /> : <UndoIcon />}
							{step === "clawback"
								? "1/2 Clawing back…"
								: step === "reconcile"
									? busy
										? "2/2 Reconciling…"
										: "Retry reconcile"
									: "Confirm clawback"}
						</button>
					)}
				</>
			)}
		</Modal>
	)
}
