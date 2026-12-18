import { useEffect, useState } from "react"

/** The current unix time in seconds, updated every `everyMs`. */
export const useNow = (everyMs = 1000) => {
	const [now, setNow] = useState(() => Date.now() / 1000)
	useEffect(() => {
		const id = setInterval(() => setNow(Date.now() / 1000), everyMs)
		return () => clearInterval(id)
	}, [everyMs])
	return now
}
