import { useEffect, useState } from "react"

/** The current unix time in seconds, updated every `everyMs` while `enabled`. */
export const useNow = (everyMs = 1000, enabled = true) => {
	const [now, setNow] = useState(() => Date.now() / 1000)
	useEffect(() => {
		if (!enabled) return
		const id = setInterval(() => setNow(Date.now() / 1000), everyMs)
		return () => clearInterval(id)
	}, [everyMs, enabled])
	return now
}
