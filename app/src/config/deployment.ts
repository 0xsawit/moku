import { type Asset } from "guard-oracle"
import testnet from "../../../deployments/testnet.json"

/**
 * The live testnet deployment. Contract clients get their IDs from
 * scaffold.yml (see app-lib/clients); everything else the app needs, such as
 * the classic assets behind the two SACs and the demo accounts, comes from
 * deployments/testnet.json, which `npm run testnet:deploy` rewrites.
 */
export const deployment = testnet

if (import.meta.env.DEV) {
	void import("@stellar-scaffold/app-lib/clients").then(({ creditMarket }) => {
		if (creditMarket.options.contractId !== deployment.market) {
			console.warn(
				`scaffold.yml points the market client at ${creditMarket.options.contractId}, but deployments/testnet.json says ${deployment.market}. Update scaffold.yml after a redeploy.`,
			)
		}
	})
}

/** A classic Stellar asset and the SAC that wraps it. */
export interface ClassicAsset {
	code: string
	issuer: string
	sac: string
	decimals: number
}

/** tTBILL: AUTH_REQUIRED | AUTH_REVOCABLE | CLAWBACK_ENABLED. */
export const TTBILL: ClassicAsset = {
	code: "TBILL",
	issuer: deployment.issuer,
	sac: deployment.ttbill,
	decimals: 7,
}

/** tUSDC: mock USDC we mint ourselves on testnet. */
export const TUSDC: ClassicAsset = {
	code: "USDC",
	issuer: deployment.usdc_issuer,
	sac: deployment.tusdc,
	decimals: 7,
}

/**
 * Accounts the demo scripts use. The chain can't list every borrower or
 * liquidator, so the app checks these alongside the ones it finds in events.
 */
export const DEMO_ACCOUNTS: Record<string, string> = {
	alice: deployment.alice,
	bob: deployment.bob,
	carol: deployment.carol,
	dave: deployment.dave,
	liquidator: deployment.liquidator,
	mallory: deployment.mallory,
}

/** The guard-oracle asset keys for the two priced assets. */
export const ORACLE_ASSET: Record<"ttbill" | "usdc", Asset> = {
	ttbill: { tag: "Stellar", values: [deployment.ttbill] },
	usdc: { tag: "Other", values: ["USDC"] },
}

/**
 * tTBILL's fund yield is not on-chain (the token is a test asset), so the app
 * shows a fixed, clearly labelled mock value.
 */
export const MOCK_FUND_YIELD_BPS = 460
