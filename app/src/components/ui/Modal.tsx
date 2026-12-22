import { useEffect, useId, useRef } from "react"
import { usePresence } from "../../hooks/usePresence"
import { useWallet } from "../../hooks/useWallet"
import { CloseIcon } from "../icons"
import styles from "./ui.module.css"

/**
 * Centered glass dialog over a scrim. Uses the native <dialog> element so
 * focus, Escape and the top layer behave without extra code.
 *
 * It closes while the user picks a wallet: the kit's wallet list is a plain
 * element, so it would open behind this dialog and couldn't be clicked.
 *
 * The content stays as it was while the dialog fades out (see .dialog).
 */
export const Modal = ({
	open,
	title,
	onClose,
	children,
	width = 440,
}: {
	open: boolean
	title: string
	onClose: () => void
	children: React.ReactNode
	width?: number
}) => {
	const ref = useRef<HTMLDialogElement>(null)
	const titleId = useId()
	const { choosing } = useWallet()
	const shown = open && !choosing
	const heading = usePresence(open, title)
	const content = usePresence(open, children)

	useEffect(() => {
		const dialog = ref.current
		if (!dialog) return
		if (shown && !dialog.open) dialog.showModal()
		if (!shown && dialog.open) dialog.close()
	}, [shown])

	return (
		<dialog
			ref={ref}
			className={styles.dialog}
			aria-labelledby={titleId}
			onClose={(e) => {
				// The event comes a frame late, or much later in a covered window.
				// If the dialog is open again by then, it isn't about this one.
				if (!e.currentTarget.open) onClose()
			}}
			onClick={(e) => {
				// A click on the backdrop lands on the dialog element itself.
				if (e.target === e.currentTarget) onClose()
			}}
		>
			{heading !== undefined && (
				<div
					className={`glass ${styles.dialogPanel}`}
					style={{ maxWidth: width }}
				>
					<div className={styles.dialogHead}>
						<h2 id={titleId} className={styles.dialogTitle}>
							{heading}
						</h2>
						<button
							type="button"
							className="btn btn-md btn-icon"
							aria-label="Close"
							onClick={onClose}
						>
							<CloseIcon />
						</button>
					</div>
					{content}
				</div>
			)}
		</dialog>
	)
}
