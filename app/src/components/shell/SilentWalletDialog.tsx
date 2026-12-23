import { useWallet } from "../../hooks/useWallet"
import { Modal } from "../ui/Modal"
import styles from "./NetworkDialog.module.css"

/**
 * Shown when the connected wallet doesn't answer this page. Mostly that is an
 * extension the browser updated while the tab was open, which only a reload
 * fixes. If the wallet was just slow to start, this closes by itself once it
 * answers.
 */
export const SilentWalletDialog = () => {
	const { wallet, problem, walletPrompt, switchWallet, dismissWalletPrompt } =
		useWallet()
	const open = problem === "silent" && walletPrompt !== undefined
	const name = wallet?.name ?? "Your wallet"

	// As in NetworkDialog: only a close while it should be open is the user's.
	const dismiss = () => {
		if (open) dismissWalletPrompt()
	}

	return (
		<Modal open={open} title={`${name} isn't responding`} onClose={dismiss}>
			<p className={`small muted ${styles.text}`}>
				Moku remembers your account, but {name} doesn't answer this tab, so it
				can't sign. This usually happens when your browser updates the wallet
				extension while the page is open.
			</p>
			<p className={`small muted ${styles.text}`}>
				Reload the page to reconnect. If that doesn't help, check that {name} is
				turned on in your browser's extensions.
			</p>
			<div className={styles.actions}>
				<button
					type="button"
					className="btn btn-gold"
					onClick={() => window.location.reload()}
				>
					Reload page
				</button>
				<button
					type="button"
					className="btn"
					onClick={() => void switchWallet()}
				>
					Use another wallet
				</button>
			</div>
		</Modal>
	)
}
