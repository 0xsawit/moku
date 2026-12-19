import { useIssuer, useMarket, useOracle } from "../../data/protocol"
import { HeroSection } from "./HeroSection"
import styles from "./Landing.module.css"
import { ProtocolSections } from "./ProtocolSections"

const LandingPage = () => {
	const marketQuery = useMarket()
	const market = marketQuery.data
	const issuer = useIssuer().data
	const ttbillOracle = useOracle("ttbill").data

	return (
		<div className={styles.root}>
			<HeroSection market={market} />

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
