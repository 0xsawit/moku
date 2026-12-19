import { useState } from "react"
import { Link } from "react-router-dom"
import { MokuLogo } from "../../components/brand/MokuLogo"
import {
	ArrowRightIcon,
	CheckIcon,
	ExternalIcon,
} from "../../components/icons"
import { deployment } from "../../config/deployment"
import {
	type IssuerData,
	type MarketData,
	type OracleData,
} from "../../data/protocol"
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

const REPO = "https://github.com/0xsawit/moku"

type CodeTabId = "demo" | "reconcile" | "contracts"

const DEMO_SNIPPET = `$ npm run demo

# Runs 3 live scenarios on Stellar testnet:
# 1. Liquidation   NAV -> 0.80, KYC bidder clears Dutch auction
# 2. Redemption    Zero-bid auction settles in queue (NAV - 0.5%)
# 3. Reconcile     SAC freeze & clawback repaid via issuer bond`

const RECONCILE_SNIPPET = `// Issuer-signed recovery after a freeze + SAC clawback
pub fn reconcile(e: &Env, borrower: Address) -> Result<i128, MarketError> {
    issuer.require_auth();               // issuer picks whose tTBILL it took
    if !is_frozen(&borrower) { return Err(BorrowerNotFrozen) } // freeze first
    let taken = booked_collateral - sac.balance(market);       // on-chain shortfall
    let repaid = clear_debt(&borrower, taken);  // proportional debt cleared
    cover_from_bond(repaid);                    // issuer bond pays suppliers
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

	const maxLtv = issuer ? formatBps(issuer.params.max_ltv_bps, 0) : "70%"
	const liqThreshold = issuer
		? formatBps(issuer.params.liq_threshold_bps, 0)
		: "80%"
	const bondValue = issuer
		? `$${formatTokenWhole(issuer.bond)} bonded USDC`
		: "bonded USDC reserve"
	const supplyApr = market ? formatBps(market.supplyAprBps, 2) : "4.80%"
	const ttbillUsed =
		ttbillOracle?.detail.readings.filter((r) => r.status.tag === "Used")
			.length ?? 3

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
			{/* Section 1: Three Alternating 50/50 Glassmorphic Feature Showcases */}
			<section
				className={styles.featuresSection}
				aria-label="Core protocol capabilities"
			>
				<div className={styles.featureRow}>
					<div className={styles.featureVisualCol}>
						<IssuerComplianceSchematic />
					</div>
					<div className={styles.featureCopyCol}>
						<h2 className={styles.sectionHeading}>
							Configurable compliance built into credit
						</h2>
						<p className={styles.bodyText}>
							Enforce native Stellar asset flags directly inside Soroban
							contracts. Approve KYC liquidators, publish daily NAV, and backstop
							USDC suppliers with a bonded reserve while retaining statutory
							freeze and clawback control.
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
				</div>

				<div className={`${styles.featureRow} ${styles.featureRowReverse}`}>
					<div className={styles.featureCopyCol}>
						<h2 className={styles.sectionHeading}>
							Borrow USDC without interrupting treasury yield
						</h2>
						<p className={styles.bodyText}>
							Deposit authorized tTBILL as collateral and draw up to {maxLtv}{" "}
							LTV in instant USDC. Positions stay over-collateralized up to the{" "}
							{liqThreshold} liquidation threshold without forcing fund
							redemptions.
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
				</div>

				<div className={styles.featureRow}>
					<div className={styles.featureVisualCol}>
						<SettlementWaterfallSchematic />
					</div>
					<div className={styles.featureCopyCol}>
						<h2 className={styles.sectionHeading}>
							Lend USDC with deterministic bad-debt defense
						</h2>
						<p className={styles.bodyText}>
							Supply USDC for yield-bearing mkUSDC shares currently earning{" "}
							{supplyApr} APR. Every impaired loan resolves through allowlisted
							Dutch auctions, issuer redemption at NAV minus 0.5%, or one-call
							bond reconciliation.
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
				</div>
			</section>

			{/* Section 2: Protocol Architecture Stack (Connected Frosted Glass Tree) */}
			<section
				className={styles.archSection}
				aria-labelledby="arch-heading"
			>
				<div className={styles.centeredHeader}>
					<h2 id="arch-heading" className={styles.sectionHeading}>
						The contracts powering Moku
					</h2>
					<p className={styles.centeredLead}>
						Four modular Soroban contracts coordinate collateral custody,
						issuer compliance, multi-feed pricing, and deterministic settlement.
					</p>
				</div>

				<div className={styles.archTree}>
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
								Core tTBILL vault, mkUSDC shares, and {maxLtv} / {liqThreshold}{" "}
								health engine.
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
									Stellar SAC flags, KYC liquidator allowlist, and {bondValue}.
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
									Median of {ttbillUsed} active feeds with staleness checks and
									200 bps circuit guard.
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
									Dutch auction fallback settling collateral in USDC at NAV
									minus 0.5%.
								</p>
							</div>
						</Link>
					</div>
				</div>
			</section>

			{/* Section 3: Open by Default & Testnet Verification */}
			<section
				className={styles.devSection}
				aria-labelledby="dev-heading"
			>
				<div className={styles.centeredHeader}>
					<h2 id="dev-heading" className={styles.sectionHeading}>
						Open by default, verifiable on testnet
					</h2>
					<p className={styles.centeredLead}>
						Reproduce every liquidation, redemption fallback, and clawback
						reconciliation live on Stellar testnet from a single command.
					</p>
				</div>

				<div className={styles.codeShell}>
					<div className={styles.codeToolbar}>
						<div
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
							<ul className={styles.contractList}>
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
							<pre className={styles.codePre}>
								<code>
									{activeTab === "demo" ? DEMO_SNIPPET : RECONCILE_SNIPPET}
								</code>
							</pre>
						)}
					</div>
				</div>

				<div className={styles.pillarsGrid}>
					<div className={styles.pillarCol}>
						<h3 className={styles.pillarTitle}>Native Stellar SAC flags</h3>
						<p className={styles.pillarText}>
							Auth required, auth revocable, and clawback enabled are enforced
							directly by the Stellar ledger.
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
						<h3 className={styles.pillarTitle}>Multi-feed price guard</h3>
						<p className={styles.pillarText}>
							Takes the median of independent feeds and halts borrows if
							sources go stale or diverge past 200 bps.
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
						<h3 className={styles.pillarTitle}>Bonded issuer backstop</h3>
						<p className={styles.pillarText}>
							One issuer-signed reconcile call draws from the issuer USDC bond
							after a freeze and clawback.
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
				</div>
			</section>

			{/* Section 4: Minimal Institutional Footer */}
			<footer className={styles.footer}>
				<div className={styles.footerInner}>
					<div className={styles.footerTop}>
						<div className={styles.footerBrandCol}>
							<MokuLogo width={88} />
							<p className={styles.footerTagline}>
								Issuer-aware RWA credit market built natively on Stellar
								Soroban.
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
							Stellar Hacks: Full Orbit · Testnet only · tTBILL and tUSDC are
							mock assets
						</span>
						<span className={styles.footerMeta}>Built on Stellar Soroban</span>
					</div>
				</div>
			</footer>
		</>
	)
}
