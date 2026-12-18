import { type ReactNode } from "react"
import { AlertIcon, CheckIcon, ClockIcon, ShieldIcon } from "../icons"
import styles from "./ui.module.css"

type Tone = "info" | "ok" | "warn" | "bad"

const ICON: Record<Tone, ReactNode> = {
	info: <ShieldIcon />,
	ok: <CheckIcon />,
	warn: <ClockIcon />,
	bad: <AlertIcon />,
}

/** A one-line explanation inside an inset, with an optional action. */
export const Notice = ({
	tone = "info",
	title,
	children,
	action,
}: {
	tone?: Tone
	title?: ReactNode
	children?: ReactNode
	action?: ReactNode
}) => (
	<div className={`inset ${styles.notice} ${styles[`notice_${tone}`]}`}>
		<span className={`${styles.noticeIcon} ${tone}`}>{ICON[tone]}</span>
		<div className={styles.noticeBody}>
			{title && <div className={styles.noticeTitle}>{title}</div>}
			{children && <div className="small muted">{children}</div>}
		</div>
		{action && <div className={styles.noticeAction}>{action}</div>}
	</div>
)
