/**
 * The line icons used by the glass design (24px grid, 1.75 stroke).
 * Each one takes an optional size and inherits currentColor.
 */

export interface IconProps {
	size?: number
}

const Icon = ({
	size = 16,
	children,
}: IconProps & { children: React.ReactNode }) => (
	<svg
		aria-hidden="true"
		width={size}
		height={size}
		viewBox="0 0 24 24"
		fill="none"
		stroke="currentColor"
		strokeWidth="1.75"
		strokeLinecap="round"
		strokeLinejoin="round"
		style={{ flexShrink: 0 }}
	>
		{children}
	</svg>
)

export const DollarIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M12 2v20" />
		<path d="M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6" />
	</Icon>
)

export const LayersIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M3 7l9-4 9 4-9 4z" />
		<path d="M3 12l9 4 9-4" />
		<path d="M3 17l9 4 9-4" />
	</Icon>
)

export const BuildingIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M3 21h18" />
		<path d="M5 21V7l7-4 7 4v14" />
		<path d="M9 9h1" />
		<path d="M14 9h1" />
		<path d="M9 13h1" />
		<path d="M14 13h1" />
		<path d="M9 17h1" />
		<path d="M14 17h1" />
	</Icon>
)

export const GavelIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="m14.5 12.5-8 8a2.12 2.12 0 1 1-3-3l8-8" />
		<path d="m16 16 6-6" />
		<path d="m8 8 6-6" />
		<path d="m9 7 8 8" />
		<path d="m21 11-8-8" />
	</Icon>
)

export const ActivityIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M22 12h-4l-3 9L9 3l-3 9H2" />
	</Icon>
)

export const SunIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M12 3v1" />
		<path d="M12 20v1" />
		<path d="M3 12h1" />
		<path d="M20 12h1" />
		<path d="M5.6 5.6l.7.7" />
		<path d="M17.7 17.7l.7.7" />
		<path d="M5.6 18.4l.7-.7" />
		<path d="M17.7 6.3l.7-.7" />
		<path d="M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z" />
	</Icon>
)

export const MoonIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9z" />
	</Icon>
)

export const ChevronDownIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="m6 9 6 6 6-6" />
	</Icon>
)

export const ArrowRightIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M5 12h14" />
		<path d="m12 5 7 7-7 7" />
	</Icon>
)

export const CloseIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M18 6 6 18" />
		<path d="M6 6l12 12" />
	</Icon>
)

export const CheckIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M20 6 9 17l-5-5" />
	</Icon>
)

export const WalletIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M19 7V5a2 2 0 0 0-2-2H5a2 2 0 0 0 0 4h14a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H5a2 2 0 0 1-2-2V5" />
		<path d="M16 14h.01" />
	</Icon>
)

export const ClockIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M12 7v5l3 2" />
		<path d="M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z" />
	</Icon>
)

export const PlusIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M12 5v14" />
		<path d="M5 12h14" />
	</Icon>
)

export const SnowflakeIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M12 2v20" />
		<path d="M17 5l-5 5-5-5" />
		<path d="M17 19l-5-5-5 5" />
		<path d="M2 12h20" />
		<path d="M5 7l5 5-5 5" />
		<path d="M19 7l-5 5 5 5" />
	</Icon>
)

export const UndoIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M9 14 4 9l5-5" />
		<path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11" />
	</Icon>
)

export const TrendUpIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M3 17l6-6 4 4 8-8" />
		<path d="M14 7h7v7" />
	</Icon>
)

export const ShieldIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M20 13c0 5-3.5 7.5-7.7 9a1 1 0 0 1-.6 0C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.2-2.7a1.2 1.2 0 0 1 1.6 0C14.5 3.8 17 5 19 5a1 1 0 0 1 1 1z" />
	</Icon>
)

export const ZapIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M13 2 3 14h9l-1 8 10-12h-9z" />
	</Icon>
)

export const AlertIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M12 9v4" />
		<path d="M12 17h.01" />
		<path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z" />
	</Icon>
)

export const ExternalIcon = (p: IconProps) => (
	<Icon {...p}>
		<path d="M14 4h6v6" />
		<path d="M20 4 10 14" />
		<path d="M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" />
	</Icon>
)
