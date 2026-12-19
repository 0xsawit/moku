/**
 * Dynamic route loaders and hover/focus preloaders. Keeping these in one small
 * module lets LandingPage and AppHeader preload chunks without circular imports.
 */

export const loadLandingPage = () => import("./pages/landing/LandingPage")
export const loadWorkspaceShell = () =>
	import("./components/shell/WorkspaceShell")
export const loadBorrowPage = () => import("./pages/borrow/BorrowPage")
export const loadLendPage = () => import("./pages/lend/LendPage")
export const loadIssuerPage = () => import("./pages/issuer/IssuerPage")
export const loadLiquidatePage = () => import("./pages/liquidate/LiquidatePage")
export const loadOraclePage = () => import("./pages/oracle/OraclePage")

const WORKSPACE_LOADERS: Record<string, () => Promise<unknown>> = {
	"/borrow": loadBorrowPage,
	"/lend": loadLendPage,
	"/issuer": loadIssuerPage,
	"/liquidate": loadLiquidatePage,
	"/oracle": loadOraclePage,
}

/** Preloads the workspace shell (if needed) and the target route chunk. */
export const preloadRoute = (to: string) => {
	const path = to.split("#")[0] ?? to
	if (path === "/") {
		void loadLandingPage()
		return
	}
	const loadPage = WORKSPACE_LOADERS[path]
	if (!loadPage) return
	void loadWorkspaceShell()
	void loadPage()
}
