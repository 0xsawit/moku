import { useId } from "react"
import styles from "./ui.module.css"

/**
 * The big amount field with a MAX button and 25/50/75/100% shortcuts.
 * `onPercent` receives 0.25..1 and should set the value itself, so callers
 * decide what 100% means (wallet balance, safe max, close factor...).
 */
export const AmountInput = ({
	value,
	onChange,
	label = "Amount",
	maxLabel = "MAX",
	onMax,
	onPercent,
	suffix,
	disabled,
}: {
	value: string
	onChange: (next: string) => void
	label?: string
	maxLabel?: string
	onMax?: () => void
	onPercent?: (fraction: number) => void
	suffix?: string
	disabled?: boolean
}) => {
	const id = useId()
	return (
		<>
			<div className={`inset ${styles.amountBox}`}>
				<label htmlFor={id} className="sr-only">
					{label}
				</label>
				<input
					id={id}
					className={`mono ${styles.amountInput}`}
					inputMode="decimal"
					autoComplete="off"
					placeholder="0.00"
					value={value}
					disabled={disabled}
					onChange={(e) => onChange(e.target.value)}
				/>
				{suffix && <span className={styles.amountSuffix}>{suffix}</span>}
				{onMax && (
					<button
						type="button"
						className={`btn ${styles.maxButton}`}
						onClick={onMax}
						disabled={disabled}
					>
						{maxLabel}
					</button>
				)}
			</div>
			{onPercent && (
				<div className={styles.percentRow}>
					{[0.25, 0.5, 0.75, 1].map((f) => (
						<button
							key={f}
							type="button"
							className={`btn ${styles.percentButton}`}
							onClick={() => onPercent(f)}
							disabled={disabled}
						>
							{f * 100}%
						</button>
					))}
				</div>
			)}
		</>
	)
}
