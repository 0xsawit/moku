import { Suspense, useEffect, ViewTransition } from "react"
import { Outlet, useLocation } from "react-router-dom"
import { preloadWorkspaces } from "../../routes"
import { AppHeader } from "./AppHeader"
import styles from "./AppLayout.module.css"

/** Full-width sticky header + workspace shell shared by all app routes. */
export const AppLayout = () => {
	const { pathname } = useLocation()
	useEffect(preloadWorkspaces, [])
	return (
		<div className={styles.shell}>
			<AppHeader />
			<div className="page">
				<main className={styles.main}>
					<Suspense fallback={null}>
						<ViewTransition
							key={pathname}
							default="none"
							enter="page"
							exit="page"
						>
							<div className={styles.view}>
								<Outlet />
							</div>
						</ViewTransition>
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
}
