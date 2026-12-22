import { useEffect, useState } from "react"

/** A little longer than --dur-fast, which closing animations use. */
const EXIT_MS = 200

/**
 * Keeps the last content around while its container animates out: returns
 * `content` while open, what it was at closing for a moment after, then
 * undefined.
 *
 * Pass a prop straight through (`children`, a string). An element created in
 * the same component is new on every render and would never settle.
 */
export const usePresence = <T extends React.ReactNode>(
	open: boolean,
	content: T,
): T | undefined => {
	const [kept, setKept] = useState<T | undefined>(open ? content : undefined)
	if (open && kept !== content) setKept(content)

	useEffect(() => {
		if (open) return
		const id = setTimeout(() => setKept(undefined), EXIT_MS)
		return () => clearTimeout(id)
	}, [open])

	return open ? content : kept
}
