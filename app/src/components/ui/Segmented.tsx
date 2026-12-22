import { useIndicator } from "../../hooks/useIndicator"

/** Tabs drawn as a segmented control inside an inset, as in the design. */
export const Segmented = <T extends string>({
	options,
	value,
	onChange,
	label,
	compact = false,
}: {
	options: readonly T[]
	value: T
	onChange: (next: T) => void
	label: string
	compact?: boolean
}) => {
	const list = useIndicator<HTMLDivElement>(value, "[aria-selected=true]")
	return (
		<div
			ref={list}
			role="tablist"
			aria-label={label}
			className={`inset segmented${compact ? " compact" : ""}`}
		>
			{options.map((option) => (
				<button
					key={option}
					role="tab"
					type="button"
					aria-selected={option === value}
					onClick={() => onChange(option)}
				>
					{option}
				</button>
			))}
		</div>
	)
}
