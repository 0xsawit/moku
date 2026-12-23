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

export type TokenNote = { label: string; value: string }

/** Token icon and name, with amounts on the right ("Balance 2,500.00"). */
export const TokenLine = ({
	token,
	notes = [],
}: {
	token: TokenSymbol
	notes?: TokenNote[]
}) => (
	<div className={styles.tokenLine}>
		<TokenIcon token={token} />
		<span className={styles.tokenLineName}>{token}</span>
		{notes.length > 0 && (
			<div className={`small ${styles.tokenLineNotes}`}>
				{notes.map(({ label, value }) => (
					<span key={label}>
						{label} <span className="mono">{value}</span>
					</span>
				))}
			</div>
		)}
	</div>
)
