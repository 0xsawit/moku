/**
 * The menu, dynamic route loaders and preloaders. Keeping these in one small
 * module lets LandingPage and AppHeader preload chunks without circular imports.
 */

export const WORKSPACES = [
	{ to: "/borrow", label: "Borrow" },
	{ to: "/lend", label: "Lend" },
	{ to: "/issuer", label: "Issuer" },
	{ to: "/liquidate", label: "Liquidate" },
	{ to: "/oracle", label: "Oracle" },
] as const

/** Position in the menu, or -1 outside the workspaces. */
export const workspaceIndex = (path: string) =>
	WORKSPACES.findIndex(({ to }) => to === path)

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

/** Runs `task` once the page has loaded and the browser is idle. */
const whenIdle = (task: () => void) => {
	let cancelIdle = () => {}
	const schedule = () => {
		// Safari has no requestIdleCallback
		if (typeof window.requestIdleCallback === "function") {
			const id = window.requestIdleCallback(task, { timeout: 3000 })
			cancelIdle = () => window.cancelIdleCallback(id)
		} else {
			const id = window.setTimeout(task, 1000)
			cancelIdle = () => window.clearTimeout(id)
		}
	}
	if (document.readyState === "complete") schedule()
	else window.addEventListener("load", schedule, { once: true })
	return () => {
		window.removeEventListener("load", schedule)
		cancelIdle()
	}
}

const savesData = () =>
	(navigator as Navigator & { connection?: { saveData?: boolean } }).connection
		?.saveData === true

/** Best effort: a chunk that fails here is requested again on navigation. */
const loadAll = (loaders: Array<() => Promise<unknown>>) => {
	for (const load of loaders) load().catch(() => undefined)
}

/**
 * Loads every workspace in the background, so the first click on a menu item
 * switches at once. Returns a cancel function.
 */
export const preloadWorkspaces = () =>
	whenIdle(() => loadAll(Object.values(WORKSPACE_LOADERS)))

/** The same from the landing page, for its main link. Skipped on data saver. */
export const preloadApp = () =>
	whenIdle(() => {
		if (!savesData()) loadAll([loadWorkspaceShell, loadBorrowPage])
	})
