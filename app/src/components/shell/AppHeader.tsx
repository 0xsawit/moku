import { networkStatus } from "@stellar-scaffold/app-lib/format"
import { connectWallet, profileModal } from "@stellar-scaffold/app-lib/wallet"
import { type ComponentType } from "react"
import { Link, NavLink } from "react-router-dom"
import { TTBILL } from "../../config/deployment"
import { useWalletAssets } from "../../data/account"
import { useTheme } from "../../hooks/useTheme"
import { useWallet } from "../../hooks/useWallet"
import { shortAddr } from "../../lib/format"
import { preloadRoute } from "../../routes"
import { MokuLogo } from "../brand/MokuLogo"
import {
	ActivityIcon,
	BuildingIcon,
	ChevronDownIcon,
	DollarIcon,
	GavelIcon,
	LayersIcon,
	MoonIcon,
	SunIcon,
	type IconProps,
} from "../icons"
import styles from "./AppHeader.module.css"

export const WORKSPACES: {
	to: string
	label: string
	Icon: ComponentType<IconProps>
}[] = [
	{ to: "/borrow", label: "Borrow", Icon: DollarIcon },
	{ to: "/lend", label: "Lend", Icon: LayersIcon },
	{ to: "/issuer", label: "Issuer", Icon: BuildingIcon },
	{ to: "/liquidate", label: "Liquidate", Icon: GavelIcon },
	{ to: "/oracle", label: "Oracle", Icon: ActivityIcon },
]

/** Whether the issuer allowlisted this wallet (authorized its trustline). */
const AccessBadge = ({ address }: { address: string }) => {
	const { data } = useWalletAssets(address)
	if (!data) return null
	if (!data.funded)
		return (
			<span className="badge b-warn" title="This account has no XLM yet.">
				Unfunded
			</span>
		)
	if (address === TTBILL.issuer)
		return (
			<span className="badge b-gold" title="This wallet issues tTBILL.">
				Issuer
			</span>
		)
	const line = data.trustlines[TTBILL.code]
	if (line?.authorized)
		return (
			<span
				className="badge b-ok"
				title="The issuer authorized this wallet's tTBILL trustline."
			>
				Allowlisted
			</span>
		)
	if (line?.exists)
		return (
			<span
				className="badge b-warn"
				title="The tTBILL trustline waits for the issuer's authorization."
			>
				Awaiting issuer
			</span>
		)
	return (
		<span className="badge b-dim" title="This wallet has no tTBILL trustline.">
			Not allowlisted
		</span>
	)
}

const WalletControl = () => {
	const { address, isPending, networkPassphrase, watching } = useWallet()
	const connect = (
		<button
			type="button"
			className="btn btn-gold"
			onClick={() => void connectWallet()}
			disabled={isPending}
		>
			{isPending ? "Loading…" : "Connect wallet"}
		</button>
	)
	if (!address) return connect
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
				{connect}
			</>
		)
	}
	const network = networkStatus(address, networkPassphrase)
	return (
		<>
			{network.state === "mismatch" && (
				<span className="badge b-bad" title={network.title}>
					Wrong network
				</span>
			)}
			<AccessBadge address={address} />
			<button
				type="button"
				className={`btn ${styles.wallet}`}
				onClick={() => void profileModal()}
				title={address}
			>
				<span aria-hidden="true" className={styles.avatar} />
				<span className="mono">{shortAddr(address)}</span>
				<ChevronDownIcon />
			</button>
		</>
	)
}

export const AppHeader = () => {
	const { theme, toggleTheme } = useTheme()
	return (
		<header className={`glass ${styles.header}`}>
			<div className={styles.left}>
				<Link
					to="/"
					className={styles.logo}
					aria-label="Moku home"
					onMouseEnter={() => preloadRoute("/")}
					onFocus={() => preloadRoute("/")}
				>
					<MokuLogo width={96} />
				</Link>
				<nav aria-label="Workspaces" className={styles.nav}>
					{WORKSPACES.map(({ to, label, Icon }) => (
						<NavLink
							key={to}
							to={to}
							onMouseEnter={() => preloadRoute(to)}
							onFocus={() => preloadRoute(to)}
							className={({ isActive }) =>
								`${styles.tab} ${isActive ? styles.active : ""}`
							}
						>
							<span className={styles.tabIcon}>
								<Icon />
							</span>
							{label}
						</NavLink>
					))}
				</nav>
			</div>
			<div className={styles.right}>
				<WalletControl />
				<button
					type="button"
					className="btn btn-icon"
					aria-label="Switch light or dark theme"
					onClick={toggleTheme}
				>
					{theme === "dark" ? <SunIcon /> : <MoonIcon />}
				</button>
			</div>
		</header>
	)
}
