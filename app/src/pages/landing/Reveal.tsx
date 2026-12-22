import { useLayoutEffect, useRef } from "react"
import styles from "./Landing.module.css"

const reducedMotion = () =>
	window.matchMedia("(prefers-reduced-motion: reduce)").matches

/**
 * A block that fades up the first time it scrolls into view. What's on screen
 * from the start is never hidden, and neither is anything with reduced motion.
 */
export const Reveal = ({
	as: Tag = "div",
	className = "",
	...props
}: React.HTMLAttributes<HTMLElement> & { as?: "div" | "section" }) => {
	const ref = useRef<HTMLDivElement>(null)

	useLayoutEffect(() => {
		const el = ref.current
		const { revealHidden = "", revealShown = "" } = styles
		if (!el || reducedMotion()) return
		// from the top of the document: a new page always starts there
		if (el.getBoundingClientRect().top + window.scrollY < window.innerHeight)
			return
		el.classList.add(revealHidden)
		const observer = new IntersectionObserver(
			([entry]) => {
				if (!entry?.isIntersecting) return
				observer.disconnect()
				el.classList.add(revealShown)
				el.classList.remove(revealHidden)
			},
			{ rootMargin: "0px 0px -10% 0px" },
		)
		observer.observe(el)
		return () => {
			observer.disconnect()
			el.classList.remove(revealHidden)
		}
	}, [])

	return <Tag ref={ref} className={className} {...props} />
}
