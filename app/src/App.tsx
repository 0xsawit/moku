import { useEffect } from "react"
import { Navigate, Route, Routes, useLocation } from "react-router-dom"
import { AppLayout } from "./components/shell/AppLayout"
import BorrowPage from "./pages/borrow/BorrowPage"
import IssuerPage from "./pages/issuer/IssuerPage"
import LandingPage from "./pages/landing/LandingPage"
import LendPage from "./pages/lend/LendPage"
import LiquidatePage from "./pages/liquidate/LiquidatePage"
import OraclePage from "./pages/oracle/OraclePage"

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
		<Routes>
			<Route path="/" element={<LandingPage />} />
			<Route element={<AppLayout />}>
				<Route path="/borrow" element={<BorrowPage />} />
				<Route path="/lend" element={<LendPage />} />
				<Route path="/issuer" element={<IssuerPage />} />
				<Route path="/liquidate" element={<LiquidatePage />} />
				<Route path="/oracle" element={<OraclePage />} />
			</Route>
			<Route path="*" element={<Navigate to="/" replace />} />
		</Routes>
	)
}

export default App
