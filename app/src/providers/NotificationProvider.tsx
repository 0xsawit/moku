import {
	createContext,
	useCallback,
	useEffect,
	useMemo,
	useRef,
	useState,
	type ReactNode,
} from "react"
import "./NotificationProvider.css"

type NotificationType =
	"primary" | "secondary" | "success" | "error" | "warning"

export interface NotificationLink {
	href: string
	label: string
}

interface Notification {
	id: string
	message: string
	type: NotificationType
	link?: NotificationLink
	isVisible: boolean
}

interface NotificationContextType {
	addNotification: (
		message: string,
		type: NotificationType,
		link?: NotificationLink,
	) => void
}

const NotificationContext = createContext<NotificationContextType | undefined>(
	undefined,
)

/** Errors stay up longer: they usually need reading. */
const DURATION: Partial<Record<NotificationType, number>> = { error: 9000 }
const DEFAULT_DURATION = 5000
const FADE = 300

let counter = 0

export const NotificationProvider = ({ children }: { children: ReactNode }) => {
	const [notifications, setNotifications] = useState<Notification[]>([])
	const autoTimersRef = useRef(new Map<string, ReturnType<typeof setTimeout>>())
	const fadeTimersRef = useRef(new Map<string, ReturnType<typeof setTimeout>>())

	useEffect(() => {
		const autoTimers = autoTimersRef.current
		const fadeTimers = fadeTimersRef.current
		return () => {
			for (const t of autoTimers.values()) clearTimeout(t)
			for (const t of fadeTimers.values()) clearTimeout(t)
			autoTimers.clear()
			fadeTimers.clear()
		}
	}, [])

	const dismiss = useCallback((id: string) => {
		const pendingAuto = autoTimersRef.current.get(id)
		if (pendingAuto) {
			clearTimeout(pendingAuto)
			autoTimersRef.current.delete(id)
		}
		if (fadeTimersRef.current.has(id)) return

		setNotifications((prev) =>
			prev.map((n) => (n.id === id ? { ...n, isVisible: false } : n)),
		)
		const fadeTimer = setTimeout(() => {
			fadeTimersRef.current.delete(id)
			setNotifications((prev) => prev.filter((n) => n.id !== id))
		}, FADE)
		fadeTimersRef.current.set(id, fadeTimer)
	}, [])

	const addNotification = useCallback(
		(message: string, type: NotificationType, link?: NotificationLink) => {
			const id = `${type}-${Date.now()}-${counter++}`
			setNotifications((prev) => [
				...prev,
				{ id, message, type, link, isVisible: true },
			])
			const autoTimer = setTimeout(() => {
				autoTimersRef.current.delete(id)
				dismiss(id)
			}, DURATION[type] ?? DEFAULT_DURATION)
			autoTimersRef.current.set(id, autoTimer)
		},
		[dismiss],
	)

	const contextValue = useMemo(() => ({ addNotification }), [addNotification])

	return (
		<NotificationContext value={contextValue}>
			{children}
			<div className="notification-container" aria-live="polite">
				{notifications.map((n) => (
					<div
						key={n.id}
						className={`notification-slot ${n.isVisible ? "slide-in" : "slide-out"}`}
					>
						<div
							role={n.type === "error" ? "alert" : "status"}
							className={`notification notification-${n.type}`}
						>
							<span className="notification-message">{n.message}</span>
							{n.link && (
								<a
									className="notification-link"
									href={n.link.href}
									target="_blank"
									rel="noreferrer"
								>
									{n.link.label}
								</a>
							)}
							<button
								type="button"
								className="notification-close"
								aria-label="Dismiss"
								onClick={() => dismiss(n.id)}
							>
								×
							</button>
						</div>
					</div>
				))}
			</div>
		</NotificationContext>
	)
}

export { NotificationContext }
export type { NotificationContextType }
