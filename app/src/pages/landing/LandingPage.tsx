import { Link } from "react-router-dom"
import { MokuLogo } from "../../components/brand/MokuLogo"
import {
	ArrowRightIcon,
	BuildingIcon,
	DollarIcon,
	LayersIcon,
	MoonIcon,
	SunIcon,
	TrendUpIcon,
} from "../../components/icons"
import { deployment } from "../../config/deployment"
import { useIssuer, useMarket } from "../../data/protocol"
import { useTheme } from "../../hooks/useTheme"
import { formatBps, formatTokenWhole } from "../../lib/format"
import { EXPLORER_URL } from "../../lib/stellar"
import { preloadRoute } from "../../routes"
import styles from "./Landing.module.css"
import { COLUMNS, TILES } from "./mosaic"

const REPO = "https://github.com/0xsawit/moku"
const dash = "—"

const BUILT_ON = [
	"Stellar",
	"Soroban",
	"Reflector",
	"RedStone",
	"Chainlink",
	"USDC",
] as const

const KEY_POINTS = [
	{
		title: "Median oracle",
		text: "2 of 3 fresh feeds, never one spot price",
		to: "/oracle",
	},
	{
		title: "Approved liquidators",
		text: "Only issuer-approved wallets can buy collateral",
		to: "/liquidate",
	},
	{
		title: "Redemption fallback",
		text: "No bids? The issuer redeems at NAV",
		to: "/liquidate#queue",
	},
] as const

const BORROW_ART = (
	<>
		<circle
			cx="100"
			cy="100"
			r="78"
			stroke="#FFFFFFD9"
			strokeWidth="1.2"
			fill="#FFFFFF0F"
		/>
		<path d="M45 155 L155 45" stroke="#F5C96A" strokeWidth="1.4" fill="none" />
		<path
			d="M60 170 L170 60 M78 182 L182 78"
			stroke="#F5C96A"
			strokeOpacity=".55"
			strokeWidth="1.2"
		/>
	</>
)

const ISSUER_ART = (
	<>
		<path
			d="M100 22 L164 46 V100 C164 140 136 168 100 180 C64 168 36 140 36 100 V46 Z"
			stroke="#FFFFFFD9"
			strokeWidth="1.2"
			fill="#FFFFFF0F"
		/>
		<rect
			x="72"
			y="92"
			width="56"
			height="44"
			rx="6"
			stroke="#F5C96A"
			strokeWidth="1.4"
			fill="none"
		/>
		<path
			d="M84 92 V78 a16 16 0 0 1 32 0 V92"
			stroke="#F5C96A"
			strokeWidth="1.4"
			fill="none"
		/>
	</>
)

const LEND_ART = (
	<>
		<circle
			cx="100"
			cy="72"
			r="50"
			stroke="#FFFFFFD9"
			strokeWidth="1.2"
			fill="#FFFFFF0F"
		/>
		<circle
			cx="100"
			cy="128"
			r="50"
			stroke="#FFFFFFD9"
			strokeWidth="1.2"
			fill="#FFFFFF0F"
		/>
		<path d="M56 100 H144" stroke="#F5C96A" strokeWidth="1.4" fill="none" />
	</>
)

/**
 * Scope SVG `<linearGradient id="gg">` inside generated mosaic tiles so
 * repeated tiles across columns/loops don't create duplicate DOM IDs.
 */
const buildColumnHtml = (tiles: string[], colIndex: number) => {
	const half = (copy: number) =>
		tiles
			.map((name, tileIndex) => {
				const raw = TILES[name] ?? ""
				if (!raw.includes('id="gg"')) return raw
				const uid = `gg-${colIndex}-${copy}-${tileIndex}`
				return raw
					.replaceAll('id="gg"', `id="${uid}"`)
					.replaceAll("url(#gg)", `url(#${uid})`)
			})
			.join("")
	return half(0) + half(1)
}

/** Precomputed static mosaic so theme toggles and market polls don't rebuild it. */
const MOSAIC = (
	<div className={styles.mosaic} aria-hidden="true">
		{COLUMNS.map((col, i) => (
			<div key={i} className={styles.column} style={{ marginTop: col.offset }}>
				<div
					className={styles.track}
					style={{
						animation: `${col.direction === "up" ? "mk-up" : "mk-down"} ${col.seconds}s linear infinite`,
					}}
					dangerouslySetInnerHTML={{ __html: buildColumnHtml(col.tiles, i) }}
				/>
			</div>
		))}
	</div>
)

const Illustration = ({ children }: { children: React.ReactNode }) => (
	<div className={styles.art} aria-hidden="true">
		<div className={styles.artGrid} />
		<div className={styles.artGlow} />
		<span className={`${styles.corner} ${styles.tl}`} />
		<span className={`${styles.corner} ${styles.tr}`} />
		<span className={`${styles.corner} ${styles.bl}`} />
		<span className={`${styles.corner} ${styles.br}`} />
		<svg viewBox="0 0 200 200" className={styles.artSvg}>
			{children}
		</svg>
	</div>
)

const Feature = ({
	tag,
	title,
	text,
	cta,
	to,
	art,
	flip,
}: {
	tag: string
	title: string
	text: string
	cta: string
	to: string
	art: React.ReactNode
	flip?: boolean
}) => (
	<section className={`${styles.feature} ${flip ? styles.flip : ""}`}>
		<Illustration>{art}</Illustration>
		<div className={styles.featureText}>
			<span className={`mono ${styles.tag}`}>{tag}</span>
			<h2 className={styles.featureTitle}>{title}</h2>
			<p className={styles.featureBody}>{text}</p>
			<Link
				to={to}
				className={`btn ${styles.pill}`}
				onMouseEnter={() => preloadRoute(to)}
				onFocus={() => preloadRoute(to)}
			>
				{cta}
				<span className={styles.pillArrow}>
					<ArrowRightIcon size={14} />
				</span>
			</Link>
		</div>
	</section>
)

const LandingPage = () => {
	const { theme, toggleTheme } = useTheme()
	const market = useMarket().data
	const issuer = useIssuer().data
	const maxLtv = issuer ? formatBps(issuer.params.max_ltv_bps, 0) : "70%"

	const stats = [
		{
			label: "Total supplied",
			Icon: LayersIcon,
			value: market ? `${formatTokenWhole(market.totalAssets)} USDC` : dash,
			note: "tTBILL / USDC market",
		},
		{
			label: "Total borrowed",
			Icon: DollarIcon,
			value: market
				? `${formatTokenWhole(market.totalDebt + market.state.in_redemption)} USDC`
				: dash,
			note: market
				? `${formatBps(market.utilizationBps, 1)} utilization`
				: "utilization",
		},
		{
			label: "Supply APR",
			Icon: TrendUpIcon,
			value: market ? formatBps(market.supplyAprBps) : dash,
			note: "for USDC lenders",
		},
		{
			label: "Issuer bond",
			Icon: BuildingIcon,
			value: issuer ? `${formatTokenWhole(issuer.bond)} USDC` : dash,
			note: "repays debt after a clawback",
		},
	]

	return (
		<div className={styles.root}>
			<div className={styles.backdrop} aria-hidden="true" />
			<div className={styles.page}>
				<div className={styles.heroWrap}>
					<div className={styles.mosaicFrame} aria-hidden="true">
						<div className={styles.mosaicArea}>{MOSAIC}</div>
						<div className={styles.fade} />
					</div>
					<div className={styles.heroContent}>
						<header className={`glass ${styles.header}`}>
							<div className={styles.headerLeft}>
								<Link to="/" aria-label="Moku home" className={styles.logo}>
									<MokuLogo width={96} />
								</Link>
								<nav aria-label="Main" className={styles.nav}>
									<Link
										className={styles.tab}
										to="/borrow"
										onMouseEnter={() => preloadRoute("/borrow")}
										onFocus={() => preloadRoute("/borrow")}
									>
										Borrow
									</Link>
									<Link
										className={styles.tab}
										to="/lend"
										onMouseEnter={() => preloadRoute("/lend")}
										onFocus={() => preloadRoute("/lend")}
									>
										Lend
									</Link>
									<Link
										className={styles.tab}
										to="/issuer"
										onMouseEnter={() => preloadRoute("/issuer")}
										onFocus={() => preloadRoute("/issuer")}
									>
										Issuers
									</Link>
									<a
										className={styles.tab}
										href={`${REPO}#readme`}
										target="_blank"
										rel="noreferrer"
									>
										Docs
									</a>
								</nav>
							</div>
							<div className={styles.headerRight}>
								<button
									type="button"
									className="btn btn-icon"
									aria-label="Switch light or dark theme"
									onClick={toggleTheme}
								>
									{theme === "dark" ? <SunIcon /> : <MoonIcon />}
								</button>
								<Link
									className="btn btn-gold"
									to="/borrow"
									onMouseEnter={() => preloadRoute("/borrow")}
									onFocus={() => preloadRoute("/borrow")}
								>
									Launch app
								</Link>
							</div>
						</header>
						<section id="top" className={styles.hero}>
							<h1 className={styles.title}>
								Borrow against real-world assets.
								<br />
								<span className="gold">Issuer rules built in.</span>
							</h1>
							<p className={styles.lead}>
								Borrow USDC against tokenized T-Bill funds on Stellar, with the
								issuer's allowlist, freeze and clawback enforced on-chain.
							</p>
							<div className={styles.ctas}>
								<Link
									className="btn btn-gold btn-lg"
									to="/borrow"
									onMouseEnter={() => preloadRoute("/borrow")}
									onFocus={() => preloadRoute("/borrow")}
								>
									Launch app
								</Link>
								<a className="btn btn-lg" href="#how">
									How it works
								</a>
							</div>
						</section>
					</div>
				</div>

				<section aria-label="Market on testnet">
					<div className={styles.stats}>
						{stats.map(({ label, Icon, value, note }) => (
							<div key={label} className={`glass ${styles.stat}`}>
								<div className={styles.statHead}>
									<span>{label}</span>
									<Icon />
								</div>
								<div>
									<div className={`num ${styles.statValue}`}>{value}</div>
									<div className="small dim">{note}</div>
								</div>
							</div>
						))}
					</div>
					<span className={`small dim ${styles.statsNote}`}>
						Live from Stellar testnet. tTBILL and USDC are mock tokens.
					</span>
				</section>

				<div id="how" className={styles.anchor} />
				<Feature
					tag="For fund holders"
					title="Borrow USDC, keep your fund yield"
					text={`Deposit tTBILL and borrow up to ${maxLtv} of its value. Your fund keeps earning while the loan is open.`}
					cta="Start borrowing"
					to="/borrow"
					art={BORROW_ART}
				/>
				<Feature
					flip
					tag="For issuers"
					title="Your rules stay on-chain"
					text="Allowlist, freeze and clawback keep working inside Moku. A USDC bond repays the debt if you claw back collateral."
					cta="Issuer console"
					to="/issuer"
					art={ISSUER_ART}
				/>
				<Feature
					tag="For lenders"
					title="Earn on USDC with a backstop"
					text="Supply USDC to the pool. Approved liquidators, a redemption queue and the issuer bond stand behind every loan."
					cta="Supply USDC"
					to="/lend"
					art={LEND_ART}
				/>

				<section className={styles.built}>
					<h2 className={styles.builtTitle}>
						Built on Stellar, priced by three oracles
					</h2>
					<div className={styles.chips}>
						{BUILT_ON.map((name) => (
							<span key={name} className={`mono ${styles.chip}`}>
								{name}
							</span>
						))}
					</div>
				</section>

				<section className={styles.points}>
					{KEY_POINTS.map((p) => (
						<div key={p.title} className={styles.point}>
							<span className={styles.pointTitle}>{p.title}</span>
							<span className="small muted">{p.text}</span>
							<Link
								to={p.to}
								className="small"
								onMouseEnter={() => preloadRoute(p.to)}
								onFocus={() => preloadRoute(p.to)}
							>
								Read more →
							</Link>
						</div>
					))}
				</section>

				<section className={`glass ${styles.cta}`}>
					<div>
						<h2 className={styles.ctaTitle}>Try Moku on testnet.</h2>
						<p className="muted" style={{ margin: 0 }}>
							One command runs borrow, clawback and liquidation.
						</p>
					</div>
					<div className={styles.ctaRight}>
						<div className={`inset ${styles.command}`}>
							<span className="mono gold">$</span>
							<span className="mono">npm run demo</span>
						</div>
						<Link
							className="btn btn-gold btn-lg"
							to="/borrow"
							onMouseEnter={() => preloadRoute("/borrow")}
							onFocus={() => preloadRoute("/borrow")}
						>
							Launch app
						</Link>
					</div>
				</section>

				<footer className={styles.footer}>
					<div className={styles.footerLeft}>
						<MokuLogo width={92} />
						<span className="small muted">
							Stellar Hacks: Full Orbit · Testnet only
						</span>
					</div>
					<div className={styles.footerLinks}>
						<a href={`${REPO}#readme`} target="_blank" rel="noreferrer">
							Docs
						</a>
						<a href={REPO} target="_blank" rel="noreferrer">
							GitHub
						</a>
						<a
							href={`${EXPLORER_URL}/contract/${deployment.market}`}
							target="_blank"
							rel="noreferrer"
						>
							Contracts
						</a>
					</div>
				</footer>
			</div>
		</div>
	)
}

export default LandingPage
