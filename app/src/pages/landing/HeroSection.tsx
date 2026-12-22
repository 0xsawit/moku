import { useEffect, useState } from "react"
import { Link } from "react-router-dom"
import { MokuLogo } from "../../components/brand/MokuLogo"
import { ArrowRightIcon, CloseIcon } from "../../components/icons"
import { preloadRoute } from "../../routes"
import styles from "./Landing.module.css"
import { OrbitalVaultCanvas } from "./OrbitalVaultCanvas"

const REPO = "https://github.com/0xsawit/moku"

const NAV_LINKS = [
	{ label: "Borrow", to: "/borrow" },
	{ label: "Lend", to: "/lend" },
	{ label: "Issuers", to: "/issuer" },
] as const

/** The entrance plays once per visit, not on every return to this page. */
let entered = false

export const HeroSection = () => {
	const [enter] = useState(!entered)
	useEffect(() => {
		entered = true
	}, [])
	const [menuOpen, setMenuOpen] = useState(false)
	const [scrolled, setScrolled] = useState(false)

	useEffect(() => {
		const onScroll = () => {
			setScrolled(window.scrollY > 16)
		}
		onScroll()
		window.addEventListener("scroll", onScroll, { passive: true })
		return () => window.removeEventListener("scroll", onScroll)
	}, [])

	return (
		<>
			<header
				className={`${styles.header} ${scrolled ? styles.headerScrolled : ""}`}
			>
				<div className={styles.headerInner}>
					<Link to="/" aria-label="Moku home" className={styles.brandLink}>
						<MokuLogo width={96} />
					</Link>

					<nav aria-label="Primary" className={styles.navGroup}>
						{NAV_LINKS.map((item) => (
							<Link
								key={item.to}
								to={item.to}
								className={styles.navLink}
								onMouseEnter={() => preloadRoute(item.to)}
								onFocus={() => preloadRoute(item.to)}
							>
								{item.label}
							</Link>
						))}
						<a
							href={`${REPO}#readme`}
							target="_blank"
							rel="noreferrer"
							className={styles.navLink}
						>
							Docs
						</a>
					</nav>

					<div className={styles.headerActions}>
						<Link
							to="/borrow"
							className={styles.headerCta}
							onMouseEnter={() => preloadRoute("/borrow")}
							onFocus={() => preloadRoute("/borrow")}
						>
							<span>Launch app</span>
						</Link>
						<button
							type="button"
							className={styles.menuBtn}
							aria-label={menuOpen ? "Close menu" : "Open menu"}
							aria-expanded={menuOpen}
							onClick={() => setMenuOpen((prev) => !prev)}
						>
							{menuOpen ? (
								<CloseIcon size={18} />
							) : (
								<span className={styles.menuLines} aria-hidden="true">
									<span />
									<span />
								</span>
							)}
						</button>
					</div>
				</div>

				{menuOpen && (
					<nav aria-label="Mobile navigation" className={styles.mobileDrawer}>
						{NAV_LINKS.map((item) => (
							<Link
								key={item.to}
								to={item.to}
								className={styles.mobileLink}
								onClick={() => setMenuOpen(false)}
							>
								{item.label}
							</Link>
						))}
						<a
							href={`${REPO}#readme`}
							target="_blank"
							rel="noreferrer"
							className={styles.mobileLink}
							onClick={() => setMenuOpen(false)}
						>
							Docs
						</a>
					</nav>
				)}
			</header>

			<section
				className={`${styles.heroStage} ${enter ? styles.heroEnter : ""}`}
				aria-label="Moku protocol overview"
			>
				<div className={styles.heroGridBackdrop} aria-hidden="true" />
				<OrbitalVaultCanvas />
				<div className={styles.heroVignette} aria-hidden="true" />

				<div className={styles.heroInner}>
					<div className={styles.heroFrame}>
						<span className={styles.cornerTL} aria-hidden="true" />
						<span className={styles.cornerTR} aria-hidden="true" />
						<span className={styles.cornerBL} aria-hidden="true" />
						<span className={styles.cornerBR} aria-hidden="true" />

						<h1 className={styles.heroTitle}>
							Borrow USDC against tokenized treasuries
						</h1>

						<div className={styles.heroLeadCol}>
							<p className={styles.heroLead}>
								Keep your fund position and get liquidity. Issuers keep their
								freeze and clawback powers, and their USDC bond protects lenders
								if collateral is clawed back.
							</p>
							<Link
								to="/borrow"
								className={styles.primaryCta}
								onMouseEnter={() => preloadRoute("/borrow")}
								onFocus={() => preloadRoute("/borrow")}
							>
								<span>Launch app</span>
								<ArrowRightIcon size={16} />
							</Link>
							<p className={styles.heroNote}>
								Live on Stellar testnet with mock assets
							</p>
						</div>
					</div>
				</div>
			</section>
		</>
	)
}
