import { useWallet } from "../../hooks/useWallet"
import { ArrowRightIcon } from "../icons"
import { Modal } from "../ui/Modal"
import styles from "./NetworkDialog.module.css"

/** Where a wallet keeps its network setting, by Wallets Kit id. */
const SWITCH_STEPS: Record<string, string[]> = {
	varial: [
		"Open Varial and click your account name.",
		"Click the gear icon, then Network.",
		"Under Current Network, choose Test Net.",
	],
}

/**
 * Shown when the connected wallet is on another network than the app: right
 * after connecting, or when an action needs a signature. The Wallets Kit has
 * no call to switch a wallet's network, so this explains the steps and closes
 * by itself once the wallet reports the right network.
 */
export const NetworkDialog = () => {
	const {
		wallet,
		network,
		wrongNetwork,
		networkPrompt,
		switchWallet,
		dismissNetworkPrompt,
	} = useWallet()
	const open = wrongNetwork && networkPrompt !== undefined
	const name = wallet?.name ?? "your wallet"
	const { appNetwork, walletNetwork } = network

	// The dialog also reports a close when it closes by itself; only a close
	// while it should be open is the user's.
	const dismiss = () => {
		if (open) dismissNetworkPrompt()
	}

	const other = (primary: boolean) => (
		<button
			type="button"
			className={`btn ${primary ? "btn-gold" : ""}`}
			onClick={() => void switchWallet()}
		>
			Use another wallet
		</button>
	)

	if (wallet?.mainnetOnly) {
		return (
			<Modal
				open={open}
				title={`${name} can't use ${appNetwork} yet`}
				onClose={dismiss}
			>
				<p className={`small muted ${styles.text}`}>
					Moku currently runs on Stellar {appNetwork}, and {name} only supports
					Stellar Mainnet. It can't sign transactions here, and it has no
					network setting to change.
				</p>
				<p className={`small muted ${styles.text}`}>
					To borrow, lend or bid, connect a wallet that supports {appNetwork},
					such as Varial (formerly Freighter).
				</p>
				<div className={styles.actions}>
					{other(true)}
					<button type="button" className="btn" onClick={dismiss}>
						Just look around
					</button>
				</div>
			</Modal>
		)
	}

	const steps = SWITCH_STEPS[wallet?.id ?? ""] ?? [
		`Open ${name} and find its network setting.`,
		`Choose ${appNetwork}.`,
	]
	return (
		<Modal
			open={open}
			title={`Switch ${name} to ${appNetwork}`}
			onClose={dismiss}
		>
			<p className={`small muted ${styles.text}`}>
				Moku currently runs on Stellar {appNetwork}. Only you can change the
				network, in the wallet itself.
			</p>
			<div className={`inset ${styles.route}`}>
				<span className="badge dot b-bad">{walletNetwork}</span>
				<ArrowRightIcon />
				<span className="badge dot b-ok">{appNetwork}</span>
			</div>
			<ol className={styles.steps}>
				{steps.map((step) => (
					<li key={step}>{step}</li>
				))}
			</ol>
			<p className={`small ${styles.waiting}`} role="status">
				<span aria-hidden="true" className={styles.pulse} />
				{networkPrompt === "action"
					? `Waiting for ${name}. Your action continues once it's on ${appNetwork}.`
					: `Waiting for ${name} to switch…`}
			</p>
			<div className={styles.actions}>
				{other(false)}
				<button type="button" className="btn" onClick={dismiss}>
					Not now
				</button>
			</div>
		</Modal>
	)
}
