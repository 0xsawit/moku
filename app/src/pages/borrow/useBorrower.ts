import { TTBILL, TUSDC } from "../../config/deployment"
import { usePosition, useWalletAssets } from "../../data/account"
import { useIssuer, useMarket, useOracle } from "../../data/protocol"
import { useWallet } from "../../hooks/useWallet"
import { viewPosition, type RiskInputs } from "../../lib/risk"

/** Everything the Borrow workspace reads, combined. */
export const useBorrower = () => {
	const { address, watching } = useWallet()
	const market = useMarket()
	const issuer = useIssuer()
	const oracle = useOracle("ttbill")
	const position = usePosition(address)
	const wallet = useWalletAssets(address)

	const priceOk = oracle.data?.ok ?? false
	const price = priceOk ? (oracle.data?.detail.price ?? 0n) : 0n
	const params = issuer.data?.params
	const pos = position.data

	const inputs: RiskInputs | undefined = params && {
		collateral: pos?.collateral ?? 0n,
		debt: pos?.debt ?? 0n,
		price,
		maxLtvBps: params.max_ltv_bps,
		liqThresholdBps: params.liq_threshold_bps,
	}

	const tbill = wallet.data?.trustlines[TTBILL.code]
	const usdc = wallet.data?.trustlines[TUSDC.code]

	return {
		address,
		watching,
		market: market.data,
		issuer: issuer.data,
		oracle: oracle.data,
		position: pos,
		wallet: wallet.data,
		tbill,
		usdc,
		price,
		priceOk,
		params,
		inputs,
		view: inputs && viewPosition(inputs),
		/** Not frozen by the issuer, in the market or on the tTBILL trustline */
		accessOk: Boolean(tbill?.authorized) && !pos?.frozen,
		loading: market.isPending || issuer.isPending || oracle.isPending,
	}
}

export type Borrower = ReturnType<typeof useBorrower>
