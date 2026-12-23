import { profileModal } from "@stellar-scaffold/app-lib/wallet"
import { Link, NavLink, useLocation } from "react-router-dom"
import { TTBILL } from "../../config/deployment"
import { useWalletAssets } from "../../data/account"
import { useIndicator } from "../../hooks/useIndicator"
import { useWallet } from "../../hooks/useWallet"
import { shortAddr } from "../../lib/format"
import { preloadRoute, WORKSPACES } from "../../routes"
import { MokuLogo } from "../brand/MokuLogo"
import { ChevronDownIcon } from "../icons"
import styles from "./AppHeader.module.css"

/** Whether the issuer allowlisted this wallet (authorized its trustline). */
const AccessBadge = ({ address }: { address: string }) => {
	const { data } = useWalletAssets(address)
	if (!data) return null
	if (!data.funded)
		return (
			<span className="badge dot b-warn" title="This account has no XLM yet.">
				Unfunded
			</span>
		)
	if (address === TTBILL.issuer)
		return (
			<span className="badge dot b-gold" title="This wallet issues tTBILL.">
				Issuer
			</span>
		)
	const line = data.trustlines[TTBILL.code]
	if (line?.authorized)
		return (
			<span
				className="badge dot b-ok"
				title="The issuer authorized this wallet's tTBILL trustline."
			>
				Allowlisted
			</span>
		)
	if (line?.exists)
		return (
			<span
				className="badge dot b-warn"
				title="The tTBILL trustline waits for the issuer's authorization."
			>
				Awaiting issuer
			</span>
		)
	return (
		<span
			className="badge dot b-dim"
			title="This wallet has no tTBILL trustline."
		>
			Not allowlisted
		</span>
	)
}

const WalletControl = () => {
	const {
		address,
		isPending,
		watching,
		wallet,
		network,
		problem,
		connect,
		showWalletPrompt,
	} = useWallet()
	const connectButton = (
		<button
			type="button"
			className="btn btn-gold btn-pill btn-md"
			onClick={() => void connect()}
			disabled={isPending}
		>
			{isPending ? "Loading…" : "Connect wallet"}
		</button>
	)
	if (!address) return connectButton
	if (watching) {
		return (
			<>
				<span
					className="badge b-info"
					title={`Read-only view of ${address}. Connect a wallet to sign.`}
				>
					Watching {shortAddr(address)}
				</span>
				<AccessBadge address={address} />
				{connectButton}
			</>
		)
	}
	return (
		<>
			{problem === "silent" ? (
				<button
					type="button"
					className={`badge dot b-warn ${styles.problemBadge}`}
					onClick={showWalletPrompt}
					title={`${wallet?.name ?? "Your wallet"} doesn't answer this page, so it can't sign.`}
				>
					Wallet not responding
				</button>
			) : problem === "network" ? (
				<button
					type="button"
					className={`badge dot b-bad ${styles.problemBadge}`}
					onClick={showWalletPrompt}
					title={
						wallet?.mainnetOnly
							? `${wallet.name} doesn't support ${network.appNetwork}.`
							: network.title
					}
				>
					{wallet?.mainnetOnly ? "Mainnet-only wallet" : "Wrong network"}
				</button>
			) : (
				<AccessBadge address={address} />
			)}
			<button
				type="button"
				className={`btn btn-pill btn-md ${styles.wallet}`}
				onClick={() => void profileModal()}
				title={address}
			>
				<span aria-hidden="true" className={styles.avatar} />
				<span className="mono">{shortAddr(address)}</span>
				<ChevronDownIcon size={14} />
			</button>
		</>
	)
}

export const AppHeader = () => {
	const { pathname } = useLocation()
	const nav = useIndicator<HTMLElement>(pathname, "[aria-current=page]")
	return (
		<header className={styles.header}>
			<div className={styles.inner}>
				<Link
					to="/"
					className={styles.logo}
					aria-label="Moku home"
					onMouseEnter={() => preloadRoute("/")}
					onFocus={() => preloadRoute("/")}
				>
					<MokuLogo width={96} />
				</Link>

				<nav ref={nav} aria-label="Workspaces" className={styles.nav}>
					{WORKSPACES.map(({ to, label }) => (
						<NavLink
							key={to}
							to={to}
							onMouseEnter={() => preloadRoute(to)}
							onFocus={() => preloadRoute(to)}
							className={({ isActive }) =>
								`${styles.tab} ${isActive ? styles.active : ""}`
							}
						>
							{label}
						</NavLink>
					))}
				</nav>

				<div className={styles.right}>
					<WalletControl />
				</div>
			</div>
		</header>
	)
}
