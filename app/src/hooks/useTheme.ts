import { use } from "react"
import { ThemeContext } from "../providers/ThemeProvider"

export const useTheme = () => {
	const ctx = use(ThemeContext)
	if (!ctx) {
		throw new Error("useTheme must be used within a ThemeProvider")
	}
	return ctx
}
