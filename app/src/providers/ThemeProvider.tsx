import { createContext, useCallback, useEffect, useMemo, useState } from "react"

export type Theme = "dark" | "light"

const STORAGE_KEY = "moku-theme"

export interface ThemeContextType {
	theme: Theme
	toggleTheme: () => void
}

export const ThemeContext = createContext<ThemeContextType | undefined>(
	undefined,
)

/** index.html applies the saved theme before React loads; start from it. */
const initialTheme = (): Theme =>
	document.documentElement.dataset.theme === "light" ? "light" : "dark"

export const ThemeProvider = ({ children }: { children: React.ReactNode }) => {
	const [theme, setTheme] = useState<Theme>(initialTheme)

	useEffect(() => {
		document.documentElement.dataset.theme = theme
		try {
			localStorage.setItem(STORAGE_KEY, theme)
		} catch {
			// Private mode or storage disabled: the theme just won't persist.
		}
	}, [theme])

	const toggleTheme = useCallback(
		() => setTheme((t) => (t === "dark" ? "light" : "dark")),
		[],
	)

	const value = useMemo(() => ({ theme, toggleTheme }), [theme, toggleTheme])

	return <ThemeContext value={value}>{children}</ThemeContext>
}
