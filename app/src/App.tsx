import {
	lazy,
	Suspense,
	useLayoutEffect,
	useReducer,
	useRef,
	ViewTransition,
} from "react"
import { Navigate, Route, Routes, useLocation } from "react-router-dom"
import {
	loadBorrowPage,
	loadIssuerPage,
	loadLandingPage,
	loadLendPage,
	loadLiquidatePage,
	loadOraclePage,
	loadWorkspaceShell,
	workspaceIndex,
} from "./routes"

const LandingPage = lazy(loadLandingPage)
const WorkspaceShell = lazy(loadWorkspaceShell)
const BorrowPage = lazy(loadBorrowPage)
const LendPage = lazy(loadLendPage)
const IssuerPage = lazy(loadIssuerPage)
const LiquidatePage = lazy(loadLiquidatePage)
const OraclePage = lazy(loadOraclePage)

/**
 * Tells motion.css how the page moves: along the menu between workspaces, or a
 * change of screen to and from the landing page. Unset until the first
 * navigation, so the first load doesn't animate. Layout effects run after the
 * old page is captured and before the new one, in time for both animations.
 */
const useNavDirection = () => {
	const { pathname } = useLocation()
	const previous = useRef(pathname)
	useLayoutEffect(() => {
		if (previous.current === pathname) return
		const from = workspaceIndex(previous.current)
		const to = workspaceIndex(pathname)
		previous.current = pathname
		const { dataset } = document.documentElement
		dataset.nav = from < 0 || to < 0 ? "screen" : to > from ? "forward" : "back"
		// before useScrollOnNavigate goes back to the top
		dataset.navFrom = window.scrollY > 0 ? "scrolled" : "top"
	}, [pathname])
}

/**
 * New page: start at the top, or at the #section the link names. In a layout
 * effect, so page transitions capture the new page already scrolled.
 */
const useScrollOnNavigate = () => {
	const { pathname, hash } = useLocation()
	useLayoutEffect(() => {
		if (!hash) {
			window.scrollTo(0, 0)
			return
		}
		// wait a frame so the section has rendered
		const frame = requestAnimationFrame(() =>
			document.getElementById(hash.slice(1))?.scrollIntoView(),
		)
		return () => cancelAnimationFrame(frame)
	}, [pathname, hash])
}

/**
 * React holds back effects, such as loading data, until a page transition ends.
 * Any update releases them, so make one as soon as the transition is running.
 */
const useEffectsDuringTransition = () => {
	const { pathname } = useLocation()
	const [, release] = useReducer((n: number) => n + 1, 0)
	useLayoutEffect(() => {
		const frame = requestAnimationFrame(release)
		return () => cancelAnimationFrame(frame)
	}, [pathname])
}

/** Its own component, so its updates don't render the pages again. */
const OnNavigate = () => {
	useNavDirection()
	useScrollOnNavigate()
	useEffectsDuringTransition()
	return null
}

function App() {
	return (
		<Suspense fallback={null}>
			<OnNavigate />
			{/* The keys make the landing page and the app two screens that replace
			    each other, not one that changes its content. */}
			<Routes>
				<Route
					path="/"
					element={
						<ViewTransition
							key="landing"
							default="none"
							enter="screen"
							exit="screen"
						>
							<LandingPage />
						</ViewTransition>
					}
				/>
				<Route
					element={
						<ViewTransition
							key="app"
							default="none"
							enter="screen"
							exit="screen"
						>
							<WorkspaceShell />
						</ViewTransition>
					}
				>
					<Route path="/borrow" element={<BorrowPage />} />
					<Route path="/lend" element={<LendPage />} />
					<Route path="/issuer" element={<IssuerPage />} />
					<Route path="/liquidate" element={<LiquidatePage />} />
					<Route path="/oracle" element={<OraclePage />} />
				</Route>
				<Route path="*" element={<Navigate to="/" replace />} />
			</Routes>
		</Suspense>
	)
}

export default App
