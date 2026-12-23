import { WalletProvider } from "../../providers/WalletProvider"
import { AppLayout } from "./AppLayout"
import { NetworkDialog } from "./NetworkDialog"
import { SilentWalletDialog } from "./SilentWalletDialog"

/**
 * Wraps workspace routes with WalletProvider so LandingPage never initializes
 * StellarWalletsKit, and only downloads it once the page is idle (preloadApp).
 */
const WorkspaceShell = () => (
	<WalletProvider>
		<AppLayout />
		<NetworkDialog />
		<SilentWalletDialog />
	</WalletProvider>
)

export default WorkspaceShell
