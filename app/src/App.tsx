import { Navigate, Route, Routes } from "react-router-dom"
import { AppLayout } from "./components/shell/AppLayout"
import Placeholder from "./pages/Placeholder"

function App() {
	return (
		<Routes>
			<Route element={<AppLayout />}>
				<Route path="/" element={<Navigate to="/borrow" replace />} />
				<Route path="/borrow" element={<Placeholder title="Borrow" />} />
				<Route path="/lend" element={<Placeholder title="Lend" />} />
				<Route path="/issuer" element={<Placeholder title="Issuer" />} />
				<Route path="/liquidate" element={<Placeholder title="Liquidate" />} />
				<Route path="/oracle" element={<Placeholder title="Oracle" />} />
			</Route>
			<Route path="*" element={<Navigate to="/" replace />} />
		</Routes>
	)
}

export default App
