import { useState } from "react"
import { Link } from "react-router-dom"
import { MokuLogo } from "../../components/brand/MokuLogo"
import { ArrowRightIcon, CheckIcon, ExternalIcon } from "../../components/icons"
import { deployment } from "../../config/deployment"
import {
	type IssuerData,
	type MarketData,
	type OracleData,
} from "../../data/protocol"
import { useIndicator } from "../../hooks/useIndicator"
import { formatBps, formatTokenWhole } from "../../lib/format"
import { EXPLORER_URL } from "../../lib/stellar"
import { preloadRoute } from "../../routes"
import {
	ArchitectureGlyph,
	CollateralVaultSchematic,
	IssuerComplianceSchematic,
	SettlementWaterfallSchematic,
} from "./FeatureSchematics"
import styles from "./Landing.module.css"
import { Reveal } from "./Reveal"

const REPO = "https://github.com/0xsawit/moku"

type CodeTabId = "demo" | "reconcile" | "contracts"

const DEMO_SNIPPET = `$ npm run demo

# Runs 3 live scenarios on Stellar testnet:
# 1. Liquidation   NAV -> 0.80, KYC bidder clears Dutch auction
# 2. Redemption    Zero-bid auction settles in queue (NAV - 0.5%)
# 3. Reconcile     SAC freeze & clawback repaid via issuer bond`

const RECONCILE_SNIPPET = `// Excerpt from contracts/credit-market/src/lib.rs
pub fn reconcile(e: &Env, borrower: Address) -> Result<i128, MarketError> {
    let cfg = storage::config(e);
    guards::issuer_info(e, &cfg).issuer.require_auth();
    let pos = storage::position(e, &borrower);
    if !guards::is_frozen(e, &cfg, &borrower, &pos) {
        return Err(MarketError::BorrowerNotFrozen);
    }
    Self::book_clawback(e, &cfg, borrower, pos)
}

fn book_clawback(/* ... */) -> Result<i128, MarketError> {
    // ...
    let taken = shortfall.min(pos.collateral);
    // ...
    let covered = if repaid > 0 {
        Self::cover_from_bond(e, cfg, &borrower, repaid, &mut s)
    } else {
        0
    };
    s.cash += covered;
    // ...
    Ok(taken)
}`

const DEPLOYED_CONTRACTS = [
	{ label: "Credit Market", id: deployment.market },
	{ label: "Issuer Registry", id: deployment.registry },
	{ label: "Guard Oracle", id: deployment.oracle },
	{ label: "Redemption Queue", id: deployment.queue },
] as const

interface ProtocolSectionsProps {
	market?: MarketData
	issuer?: IssuerData
	ttbillOracle?: OracleData
}

export const ProtocolSections = ({
	market,
	issuer,
	ttbillOracle,
}: ProtocolSectionsProps) => {
	const [activeTab, setActiveTab] = useState<CodeTabId>("demo")
	const [copied, setCopied] = useState(false)
	const tabs = useIndicator<HTMLDivElement>(activeTab, "[aria-selected=true]")

	const maxLtv = issuer ? formatBps(issuer.params.max_ltv_bps, 0) : "70%"
	const liqThreshold = issuer
		? formatBps(issuer.params.liq_threshold_bps, 0)
		: "80%"
	const bondValue = issuer
		? `issuer's $${formatTokenWhole(issuer.bond)} USDC bond`
		: "issuer's USDC bond"
	const supplyApr = market ? formatBps(market.supplyAprBps, 2) : undefined
	const ttbillUsed = ttbillOracle?.detail.readings.filter(
		(r) => r.status.tag === "Used",
	).length

	const copyText =
		activeTab === "demo"
			? "npm run demo"
			: activeTab === "reconcile"
				? RECONCILE_SNIPPET
				: DEPLOYED_CONTRACTS.map((c) => `${c.label}: ${c.id}`).join("\n")

	const handleCopy = async () => {
		try {
			await navigator.clipboard.writeText(copyText)
			setCopied(true)
			window.setTimeout(() => setCopied(false), 1800)
		} catch {
			setCopied(false)
		}
	}

	return (
		<>
			{/* The problem Moku solves */}
			<Reveal
				as="section"
				className={styles.problemSection}
				aria-labelledby="problem-heading"
			>
				<h2 id="problem-heading" className={styles.sectionHeading}>
					Stellar holds $3.56B in real-world assets. Only about 0.1% is
					collateral.
				</h2>
				<div className={styles.problemCopy}>
					<p className={styles.bodyText}>
						Most lending protocols assume anyone can hold a token and sell it to
						anyone. Permissioned funds don&apos;t work that way. Holders need
						approval, issuers can freeze or claw back tokens, and most have no
						on-chain market to sell into. Moku is built around those rules.
					</p>
					<p className={styles.problemSource}>
						Stellar figures from RedStone, October 2026
					</p>
				</div>
			</Reveal>

			{/* Section 1: Three Alternating 50/50 Glassmorphic Feature Showcases */}
			<section
				className={styles.featuresSection}
				aria-label="Core protocol capabilities"
			>
				<Reveal className={styles.featureRow}>
					<div className={styles.featureVisualCol}>
						<IssuerComplianceSchematic />
					</div>
					<div className={styles.featureCopyCol}>
						<h2 className={styles.sectionHeading}>Issuers stay in control</h2>
						<p className={styles.bodyText}>
							Choose who can liquidate, publish the fund&apos;s NAV, and keep
							the power to freeze or claw back tokens. In return, you post a
							USDC bond that repays lenders if you claw back their collateral.
						</p>
						<Link
							to="/issuer"
							className={styles.glassBtn}
							onMouseEnter={() => preloadRoute("/issuer")}
							onFocus={() => preloadRoute("/issuer")}
						>
							<span>Explore issuer console</span>
							<ArrowRightIcon size={15} />
						</Link>
					</div>
				</Reveal>

				<Reveal className={`${styles.featureRow} ${styles.featureRowReverse}`}>
					<div className={styles.featureCopyCol}>
						<h2 className={styles.sectionHeading}>
							Get USDC without selling your fund
						</h2>
						<p className={styles.bodyText}>
							Deposit tTBILL and borrow up to {maxLtv} of its value in USDC.
							Repay any time. Your loan can be liquidated only if debt rises
							above {liqThreshold} of your collateral value.
						</p>
						<Link
							to="/borrow"
							className={styles.glassBtn}
							onMouseEnter={() => preloadRoute("/borrow")}
							onFocus={() => preloadRoute("/borrow")}
						>
							<span>Start borrowing</span>
							<ArrowRightIcon size={15} />
						</Link>
					</div>
					<div className={styles.featureVisualCol}>
						<CollateralVaultSchematic />
					</div>
				</Reveal>

				<Reveal className={styles.featureRow}>
					<div className={styles.featureVisualCol}>
						<SettlementWaterfallSchematic />
					</div>
					<div className={styles.featureCopyCol}>
						<h2 className={styles.sectionHeading}>
							Earn yield on loans backed by T-bills
						</h2>
						<p className={styles.bodyText}>
							Supply USDC and receive mkUSDC shares that earn interest
							{supplyApr ? `, currently ${supplyApr} APR` : ""}. Unhealthy loans
							go to auction first, then to the issuer for redemption. The
							issuer&apos;s bond covers shortfalls and clawbacks, up to its
							balance.
						</p>
						<Link
							to="/lend"
							className={styles.glassBtn}
							onMouseEnter={() => preloadRoute("/lend")}
							onFocus={() => preloadRoute("/lend")}
						>
							<span>Supply USDC</span>
							<ArrowRightIcon size={15} />
						</Link>
					</div>
				</Reveal>
			</section>

			{/* Section 2: Protocol Architecture Stack (Connected Frosted Glass Tree) */}
			<section className={styles.archSection} aria-labelledby="arch-heading">
				<Reveal className={styles.centeredHeader}>
					<h2 id="arch-heading" className={styles.sectionHeading}>
						Four contracts, one market
					</h2>
					<p className={styles.centeredLead}>
						The market holds collateral and loans. The other three handle issuer
						rules, prices, and collateral that nobody bids on.
					</p>
				</Reveal>

				<Reveal className={styles.archTree}>
					<Link
						to="/borrow"
						className={`${styles.archCard} ${styles.archCardRoot}`}
						onMouseEnter={() => preloadRoute("/borrow")}
						onFocus={() => preloadRoute("/borrow")}
					>
						<ArchitectureGlyph kind="market" />
						<div className={styles.archCardBody}>
							<div className={styles.archCardHead}>
								<h3 className={styles.archCardTitle}>Credit Market</h3>
								<ArrowRightIcon size={15} />
							</div>
							<p className={styles.archCardText}>
								Holds tTBILL, lends USDC, issues mkUSDC shares, and runs
								liquidation auctions.
							</p>
						</div>
					</Link>

					<div className={styles.archConnectors} aria-hidden="true">
						<span className={styles.archStemTop} />
						<span className={styles.archCrossbar} />
						<div className={styles.archBranchStems}>
							<span />
							<span />
							<span />
						</div>
					</div>

					<div className={styles.archGrid}>
						<Link
							to="/issuer"
							className={styles.archCard}
							onMouseEnter={() => preloadRoute("/issuer")}
							onFocus={() => preloadRoute("/issuer")}
						>
							<ArchitectureGlyph kind="registry" />
							<div className={styles.archCardBody}>
								<div className={styles.archCardHead}>
									<h3 className={styles.archCardTitle}>Issuer Registry</h3>
									<ArrowRightIcon size={15} />
								</div>
								<p className={styles.archCardText}>
									Stores approved liquidators, risk limits, and the {bondValue}.
								</p>
							</div>
						</Link>

						<Link
							to="/oracle"
							className={styles.archCard}
							onMouseEnter={() => preloadRoute("/oracle")}
							onFocus={() => preloadRoute("/oracle")}
						>
							<ArchitectureGlyph kind="oracle" />
							<div className={styles.archCardBody}>
								<div className={styles.archCardHead}>
									<h3 className={styles.archCardTitle}>Guard Oracle</h3>
									<ArrowRightIcon size={15} />
								</div>
								<p className={styles.archCardText}>
									Takes the median of{" "}
									{ttbillUsed ? `${ttbillUsed} live` : "independent"} tTBILL
									price sources and ignores any that are stale or too far off.
								</p>
							</div>
						</Link>

						<Link
							to="/liquidate"
							className={styles.archCard}
							onMouseEnter={() => preloadRoute("/liquidate")}
							onFocus={() => preloadRoute("/liquidate")}
						>
							<ArchitectureGlyph kind="queue" />
							<div className={styles.archCardBody}>
								<div className={styles.archCardHead}>
									<h3 className={styles.archCardTitle}>Redemption Queue</h3>
									<ArrowRightIcon size={15} />
								</div>
								<p className={styles.archCardText}>
									Takes collateral nobody bids on. The issuer buys it back at
									NAV minus 0.5%.
								</p>
							</div>
						</Link>
					</div>
				</Reveal>
			</section>

			{/* Section 3: Open by Default & Testnet Verification */}
			<section className={styles.devSection} aria-labelledby="dev-heading">
				<Reveal className={styles.centeredHeader}>
					<h2 id="dev-heading" className={styles.sectionHeading}>
						Run it yourself on testnet
					</h2>
					<p className={styles.centeredLead}>
						One command runs a liquidation, a redemption, and a clawback on
						Stellar testnet, and prints every transaction hash.
					</p>
				</Reveal>

				<Reveal className={styles.codeShell}>
					<div className={styles.codeToolbar}>
						<div
							ref={tabs}
							role="tablist"
							aria-label="Protocol verification views"
							className={styles.tabList}
						>
							<button
								type="button"
								role="tab"
								aria-selected={activeTab === "demo"}
								className={`${styles.tabItem} ${activeTab === "demo" ? styles.tabItemActive : ""}`}
								onClick={() => setActiveTab("demo")}
							>
								Demo runner
							</button>
							<button
								type="button"
								role="tab"
								aria-selected={activeTab === "reconcile"}
								className={`${styles.tabItem} ${activeTab === "reconcile" ? styles.tabItemActive : ""}`}
								onClick={() => setActiveTab("reconcile")}
							>
								Reconcile flow
							</button>
							<button
								type="button"
								role="tab"
								aria-selected={activeTab === "contracts"}
								className={`${styles.tabItem} ${activeTab === "contracts" ? styles.tabItemActive : ""}`}
								onClick={() => setActiveTab("contracts")}
							>
								Live contracts
							</button>
						</div>

						<button
							type="button"
							className={styles.copyBtn}
							onClick={() => void handleCopy()}
						>
							{copied ? (
								<>
									<CheckIcon size={14} />
									<span>Copied</span>
								</>
							) : (
								<span>Copy</span>
							)}
						</button>
					</div>

					<div role="tabpanel" className={styles.codePanel}>
						{activeTab === "contracts" ? (
							<ul className={`${styles.contractList} ${styles.codeView}`}>
								{DEPLOYED_CONTRACTS.map((item) => (
									<li key={item.label} className={styles.contractRow}>
										<span className={styles.contractName}>{item.label}</span>
										<a
											href={`${EXPLORER_URL}/contract/${item.id}`}
											target="_blank"
											rel="noreferrer"
											className={styles.contractLink}
										>
											<code>{item.id}</code>
											<ExternalIcon size={14} />
										</a>
									</li>
								))}
							</ul>
						) : (
							<pre
								key={activeTab}
								className={`${styles.codePre} ${styles.codeView}`}
							>
								<code>
									{activeTab === "demo" ? DEMO_SNIPPET : RECONCILE_SNIPPET}
								</code>
							</pre>
						)}
					</div>
				</Reveal>

				<Reveal className={styles.pillarsGrid}>
					<div className={styles.pillarCol}>
						<h3 className={styles.pillarTitle}>Real Stellar asset controls</h3>
						<p className={styles.pillarText}>
							Holder approval, freeze, and clawback are enforced by Stellar
							itself, not simulated in our contracts.
						</p>
						<a
							href={`${EXPLORER_URL}/asset/TBILL-${deployment.issuer}`}
							target="_blank"
							rel="noreferrer"
							className={styles.pillarLink}
						>
							<span>Inspect asset flags</span>
							<ArrowRightIcon size={14} />
						</a>
					</div>

					<div className={styles.pillarCol}>
						<h3 className={styles.pillarTitle}>Prices that fail safe</h3>
						<p className={styles.pillarText}>
							If too few sources are fresh and within 2% of the median, new
							borrows and liquidations stop.
						</p>
						<Link
							to="/oracle"
							className={styles.pillarLink}
							onMouseEnter={() => preloadRoute("/oracle")}
							onFocus={() => preloadRoute("/oracle")}
						>
							<span>Inspect live oracle</span>
							<ArrowRightIcon size={14} />
						</Link>
					</div>

					<div className={styles.pillarCol}>
						<h3 className={styles.pillarTitle}>Clawbacks backed by a bond</h3>
						<p className={styles.pillarText}>
							After a freeze and clawback, the issuer calls reconcile and its
							USDC bond repays the debt, up to the bond balance.
						</p>
						<Link
							to="/issuer"
							className={styles.pillarLink}
							onMouseEnter={() => preloadRoute("/issuer")}
							onFocus={() => preloadRoute("/issuer")}
						>
							<span>View issuer console</span>
							<ArrowRightIcon size={14} />
						</Link>
					</div>
				</Reveal>
			</section>

			{/* Section 4: Minimal Institutional Footer */}
			<footer className={styles.footer}>
				<div className={styles.footerInner}>
					<div className={styles.footerTop}>
						<div className={styles.footerBrandCol}>
							<MokuLogo width={88} />
							<p className={styles.footerTagline}>
								Borrow USDC against tokenized treasuries on Stellar.
							</p>
						</div>

						<div className={styles.footerColumns}>
							<div className={styles.footerCol}>
								<h3 className={styles.footerColHead}>Protocol</h3>
								<Link to="/borrow" className={styles.footerLink}>
									Borrow USDC
								</Link>
								<Link to="/lend" className={styles.footerLink}>
									Supply liquidity
								</Link>
								<Link to="/issuer" className={styles.footerLink}>
									Issuer console
								</Link>
								<Link to="/liquidate" className={styles.footerLink}>
									Dutch auctions
								</Link>
								<Link to="/oracle" className={styles.footerLink}>
									Guard oracle
								</Link>
							</div>

							<div className={styles.footerCol}>
								<h3 className={styles.footerColHead}>Contracts</h3>
								<a
									href={`${EXPLORER_URL}/contract/${deployment.market}`}
									target="_blank"
									rel="noreferrer"
									className={styles.footerLink}
								>
									Credit market
								</a>
								<a
									href={`${EXPLORER_URL}/contract/${deployment.registry}`}
									target="_blank"
									rel="noreferrer"
									className={styles.footerLink}
								>
									Issuer registry
								</a>
								<a
									href={`${EXPLORER_URL}/contract/${deployment.oracle}`}
									target="_blank"
									rel="noreferrer"
									className={styles.footerLink}
								>
									Guard oracle
								</a>
								<a
									href={`${EXPLORER_URL}/contract/${deployment.queue}`}
									target="_blank"
									rel="noreferrer"
									className={styles.footerLink}
								>
									Redemption queue
								</a>
							</div>

							<div className={styles.footerCol}>
								<h3 className={styles.footerColHead}>Resources</h3>
								<a
									href={`${REPO}#readme`}
									target="_blank"
									rel="noreferrer"
									className={styles.footerLink}
								>
									Documentation
								</a>
								<a
									href={REPO}
									target="_blank"
									rel="noreferrer"
									className={styles.footerLink}
								>
									GitHub repository
								</a>
								<a
									href={`${EXPLORER_URL}/asset/TBILL-${deployment.issuer}`}
									target="_blank"
									rel="noreferrer"
									className={styles.footerLink}
								>
									tTBILL asset flags
								</a>
							</div>
						</div>
					</div>

					<div className={styles.footerBottom}>
						<span className={styles.footerMeta}>
							Stellar Hacks: Full Orbit · Currently on testnet · tTBILL and
							tUSDC are mock assets
						</span>
						<span className={styles.footerMeta}>Built on Stellar Soroban</span>
					</div>
				</div>
			</footer>
		</>
	)
}
