import { lazy, Suspense, useEffect } from "react"
import { Navigate, Route, Routes, useLocation } from "react-router-dom"
import {
	loadBorrowPage,
	loadIssuerPage,
	loadLandingPage,
	loadLendPage,
	loadLiquidatePage,
	loadOraclePage,
	loadWorkspaceShell,
} from "./routes"

const LandingPage = lazy(loadLandingPage)
const WorkspaceShell = lazy(loadWorkspaceShell)
const BorrowPage = lazy(loadBorrowPage)
const LendPage = lazy(loadLendPage)
const IssuerPage = lazy(loadIssuerPage)
const LiquidatePage = lazy(loadLiquidatePage)
const OraclePage = lazy(loadOraclePage)

/** New page: start at the top, or at the #section the link names. */
const useScrollOnNavigate = () => {
	const { pathname, hash } = useLocation()
	useEffect(() => {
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

function App() {
	useScrollOnNavigate()
	return (
		<Suspense fallback={null}>
			<Routes>
				<Route path="/" element={<LandingPage />} />
				<Route element={<WorkspaceShell />}>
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
