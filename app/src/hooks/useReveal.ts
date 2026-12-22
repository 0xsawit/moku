import { useState } from "react"

/**
 * A class that fades data in when it replaces a placeholder. Empty when the
 * data was there from the start (cached from an earlier visit), so changing
 * pages doesn't replay it.
 */
export const useReveal = (ready: boolean) => {
	const [waited] = useState(!ready)
	return waited && ready ? "reveal" : ""
}
