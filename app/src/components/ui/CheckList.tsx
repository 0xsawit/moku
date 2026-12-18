import { AlertIcon, CheckIcon, ClockIcon, CloseIcon } from "../icons"
import styles from "./ui.module.css"

export interface Check {
	label: string
	state: "ok" | "warn" | "bad" | "wait"
}

const ICON = {
	ok: <CheckIcon />,
	warn: <AlertIcon />,
	bad: <CloseIcon />,
	wait: <ClockIcon />,
}

/** The "checked on every action" list in confirmation dialogs. */
export const CheckList = ({ checks }: { checks: Check[] }) => (
	<div className={`inset ${styles.checks}`}>
		{checks.map((c) => (
			<div className={styles.check} key={c.label}>
				<span
					className={
						c.state === "wait" ? "warn" : c.state === "ok" ? "ok" : c.state
					}
				>
					{ICON[c.state]}
				</span>
				{c.label}
			</div>
		))}
	</div>
)
