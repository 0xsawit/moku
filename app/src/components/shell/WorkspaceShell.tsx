import { WalletProvider } from "../../providers/WalletProvider"
import { AppLayout } from "./AppLayout"

/**
 * Wraps workspace routes with WalletProvider so LandingPage does not download
 * or initialize StellarWalletsKit on initial visit.
 */
const WorkspaceShell = () => (
	<WalletProvider>
		<AppLayout />
	</WalletProvider>
)

export default WorkspaceShell
