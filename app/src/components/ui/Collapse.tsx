import { type ReactNode } from "react"
import { usePresence } from "../../hooks/usePresence"
import styles from "./ui.module.css"

/**
 * Opens and closes its content by height, so what's below moves smoothly.
 * `gap` is the flex gap of the parent, which a closed Collapse takes back.
 */
export const Collapse = ({
	open,
	gap,
	children,
}: {
	open: boolean
	gap: number
	children: ReactNode
}) => {
	const content = usePresence(open, children)
	return (
		<div
			className={styles.collapse}
			data-open={open || undefined}
			inert={!open}
			style={{ "--gap": `${gap}px` } as React.CSSProperties}
		>
			<div className={styles.collapseBody}>{content}</div>
		</div>
	)
}
