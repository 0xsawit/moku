/** For motion started from code; the CSS rule in theme.css covers the rest. */
export const prefersReducedMotion = () =>
	window.matchMedia("(prefers-reduced-motion: reduce)").matches
