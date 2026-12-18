import { shortAddr } from "../../lib/format"
import { MokuMark } from "../brand/MokuLogo"
import styles from "./ui.module.css"

export type TokenSymbol = "tTBILL" | "USDC"

/** Round token icon: the Moku mark for tTBILL, a blue $ for USDC. */
export const TokenIcon = ({
	token,
	size = 36,
}: {
	token: TokenSymbol
	size?: number
}) =>
	token === "USDC" ? (
		<span
			aria-hidden="true"
			className={styles.usdcIcon}
			style={{ width: size, height: size, fontSize: size * 0.42 }}
		>
			$
		</span>
	) : (
		<span
			aria-hidden="true"
			className={styles.tbillIcon}
			style={{ width: size, height: size }}
		>
			<MokuMark size={Math.round(size * 0.72)} />
		</span>
	)

/** Avatar dot + shortened address, linked to stellar.expert. */
export const AddressChip = ({
	address,
	link = true,
}: {
	address: string
	link?: boolean
}) => {
	const label = <span className="mono small">{shortAddr(address)}</span>
	return (
		<span className={styles.address} title={address}>
			<span aria-hidden="true" className={styles.avatar} />
			{link ? (
				<a
					href={`https://stellar.expert/explorer/testnet/account/${address}`}
					target="_blank"
					rel="noreferrer"
					className={styles.addressLink}
				>
					{label}
				</a>
			) : (
				label
			)}
		</span>
	)
}

/** Token icon with its name and a one-line note ("Wallet 2,500.00"). */
export const TokenLine = ({
	token,
	note,
}: {
	token: TokenSymbol
	note?: React.ReactNode
}) => (
	<div className={styles.tokenLine}>
		<TokenIcon token={token} />
		<div className={styles.tokenLineText}>
			<span className={styles.tokenLineName}>{token}</span>
			{note && <span className="mono small gold">{note}</span>}
		</div>
	</div>
)
