import { StrKey } from "@stellar/stellar-sdk"
import { useId, useState } from "react"
import { Modal } from "./Modal"
import { Spinner } from "./Spinner"
import styles from "./ui.module.css"

/** A dialog that asks for one Stellar account and runs an action with it. */
export const AddressPrompt = ({
	open,
	title,
	description,
	confirmLabel,
	busy,
	onConfirm,
	onClose,
}: {
	open: boolean
	title: string
	description: string
	confirmLabel: string
	busy: boolean
	/** Resolves true when done, so the dialog can close */
	onConfirm: (address: string) => Promise<boolean>
	onClose: () => void
}) => {
	const id = useId()
	const [value, setValue] = useState("")
	const address = value.trim()
	const valid = StrKey.isValidEd25519PublicKey(address)

	const close = () => {
		setValue("")
		onClose()
	}

	return (
		<Modal open={open} title={title} onClose={() => !busy && close()}>
			<p className="small muted" style={{ margin: 0 }}>
				{description}
			</p>
			<div className={`inset ${styles.amountBox}`}>
				<label htmlFor={id} className="sr-only">
					Stellar account
				</label>
				<input
					id={id}
					className={`mono ${styles.addressInput}`}
					placeholder="G…"
					autoComplete="off"
					spellCheck={false}
					value={value}
					onChange={(e) => setValue(e.target.value)}
				/>
			</div>
			{address && !valid && (
				<span className="small bad">That isn't a Stellar account (G…).</span>
			)}
			<button
				type="button"
				className="btn btn-gold btn-lg"
				disabled={!valid || busy}
				onClick={() =>
					void onConfirm(address).then((done) => {
						if (done) close()
					})
				}
			>
				{busy && <Spinner />}
				{busy ? "Waiting for the network…" : confirmLabel}
			</button>
		</Modal>
	)
}
