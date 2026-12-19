import { Suspense } from "react"
import { Outlet } from "react-router-dom"
import { AppHeader } from "./AppHeader"
import styles from "./AppLayout.module.css"

/** Full-width sticky header + workspace shell shared by all app routes. */
export const AppLayout = () => (
	<div className={styles.shell}>
		<AppHeader />
		<div className="page">
			<main className={styles.main}>
				<Suspense fallback={null}>
					<Outlet />
				</Suspense>
			</main>
		</div>
		<footer className={styles.footer}>
			<div className={styles.footerInner}>
				<span>Moku · Stellar Testnet · Mock tTBILL and tUSDC</span>
				<a
					href="https://github.com/0xsawit/moku"
					target="_blank"
					rel="noreferrer"
				>
					GitHub
				</a>
			</div>
		</footer>
	</div>
)
