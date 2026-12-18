import { useEffect, useId, useRef } from "react"
import { CloseIcon } from "../icons"
import styles from "./ui.module.css"

/**
 * Centered glass dialog over a scrim. Uses the native <dialog> element so
 * focus, Escape and the top layer behave without extra code.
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

	useEffect(() => {
		const dialog = ref.current
		if (!dialog) return
		if (open && !dialog.open) dialog.showModal()
		if (!open && dialog.open) dialog.close()
	}, [open])

	return (
		<dialog
			ref={ref}
			className={styles.dialog}
			aria-labelledby={titleId}
			onClose={onClose}
			onClick={(e) => {
				// A click on the backdrop lands on the dialog element itself.
				if (e.target === e.currentTarget) onClose()
			}}
		>
			{open && (
				<div
					className={`glass ${styles.dialogPanel}`}
					style={{ maxWidth: width }}
				>
					<div className={styles.dialogHead}>
						<h2 id={titleId} className={styles.dialogTitle}>
							{title}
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
					{children}
				</div>
			)}
		</dialog>
	)
}
