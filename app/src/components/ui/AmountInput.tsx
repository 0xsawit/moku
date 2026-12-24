import { useId, useImperativeHandle, useRef, type Ref } from "react"
import { prefersReducedMotion } from "../../lib/motion"
import styles from "./ui.module.css"

export interface AmountInputHandle {
	/** Focuses the field and briefly lights its border gold. */
	prompt: () => void
}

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
	ref,
}: {
	value: string
	onChange: (next: string) => void
	label?: string
	maxLabel?: string
	onMax?: () => void
	onPercent?: (fraction: number) => void
	suffix?: string
	disabled?: boolean
	ref?: Ref<AmountInputHandle>
}) => {
	const id = useId()
	const boxRef = useRef<HTMLDivElement>(null)
	const inputRef = useRef<HTMLInputElement>(null)

	useImperativeHandle(ref, () => ({
		prompt: () => {
			// The caller decides whether the page needs to scroll
			inputRef.current?.focus({ preventScroll: true })
			if (prefersReducedMotion()) return
			// Only a start keyframe: it fades from gold to whatever the CSS says
			boxRef.current?.animate(
				[
					{
						offset: 0,
						borderColor: "var(--gold)",
						boxShadow: "0 0 0 3px #e3a92b40",
					},
				],
				{ duration: 260, easing: "ease-in" },
			)
		},
	}))

	return (
		<>
			<div ref={boxRef} className={`inset ${styles.amountBox}`}>
				<label htmlFor={id} className="sr-only">
					{label}
				</label>
				<input
					ref={inputRef}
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
