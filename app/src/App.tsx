import { Navigate, Route, Routes } from "react-router-dom"
import { AppLayout } from "./components/shell/AppLayout"
import BorrowPage from "./pages/borrow/BorrowPage"
import IssuerPage from "./pages/issuer/IssuerPage"
import LendPage from "./pages/lend/LendPage"
import LiquidatePage from "./pages/liquidate/LiquidatePage"
import Placeholder from "./pages/Placeholder"

function App() {
	return (
		<Routes>
			<Route element={<AppLayout />}>
				<Route path="/" element={<Navigate to="/borrow" replace />} />
				<Route path="/borrow" element={<BorrowPage />} />
				<Route path="/lend" element={<LendPage />} />
				<Route path="/issuer" element={<IssuerPage />} />
				<Route path="/liquidate" element={<LiquidatePage />} />
				<Route path="/oracle" element={<Placeholder title="Oracle" />} />
			</Route>
			<Route path="*" element={<Navigate to="/" replace />} />
		</Routes>
	)
}

export default App
