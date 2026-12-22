import { WalletProvider } from "../../providers/WalletProvider"
import { AppLayout } from "./AppLayout"
import { NetworkDialog } from "./NetworkDialog"

/**
 * Wraps workspace routes with WalletProvider so LandingPage does not download
 * or initialize StellarWalletsKit on initial visit.
 */
const WorkspaceShell = () => (
	<WalletProvider>
		<AppLayout />
		<NetworkDialog />
	</WalletProvider>
)

export default WorkspaceShell
