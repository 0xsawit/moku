import { Suspense } from "react"
import { Outlet } from "react-router-dom"
import { AppHeader } from "./AppHeader"
import styles from "./AppLayout.module.css"

/** Header + workspace page, shared by every route except the landing page. */
export const AppLayout = () => (
	<div className="page">
		<AppHeader />
		<main className={styles.main}>
			<Suspense fallback={null}>
				<Outlet />
			</Suspense>
		</main>
		<footer className={styles.footer}>
			<span>Moku · Stellar Testnet · test assets only</span>
			<a
				href="https://github.com/0xsawit/moku"
				target="_blank"
				rel="noreferrer"
			>
				Source
			</a>
		</footer>
	</div>
)
