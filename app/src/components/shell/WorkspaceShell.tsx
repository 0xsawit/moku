import { WalletProvider } from "../../providers/WalletProvider"
import { AppLayout } from "./AppLayout"
import { NetworkDialog } from "./NetworkDialog"

/**
 * Wraps workspace routes with WalletProvider so LandingPage never initializes
 * StellarWalletsKit, and only downloads it once the page is idle (preloadApp).
 */
const WorkspaceShell = () => (
	<WalletProvider>
		<AppLayout />
		<NetworkDialog />
	</WalletProvider>
)

export default WorkspaceShell
