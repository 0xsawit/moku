import { useEffect } from "react"
import { useIssuer, useMarket, useOracle } from "../../data/protocol"
import { preloadApp } from "../../routes"
import { HeroSection } from "./HeroSection"
import styles from "./Landing.module.css"
import { ProtocolSections } from "./ProtocolSections"

const LandingPage = () => {
	const marketQuery = useMarket()
	const market = marketQuery.data
	const issuer = useIssuer().data
	const ttbillOracle = useOracle("ttbill").data

	useEffect(preloadApp, [])

	return (
		<div className={styles.root}>
			<HeroSection />

			<main className={styles.main}>
				<ProtocolSections
					market={market}
					issuer={issuer}
					ttbillOracle={ttbillOracle}
				/>
			</main>
		</div>
	)
}

export default LandingPage
