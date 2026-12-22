import { useLayoutEffect, useRef } from "react"

/**
 * Moves one marker between tabs instead of redrawing it on each. Put the ref
 * on the tab list and draw the marker as its ::before or ::after with
 * `width: var(--w)` and `translateX(var(--x))`; animate those only under
 * `[data-glide]`, so the first placement and resizes don't move.
 *
 * `active` is anything that changes with the selected tab; `selector` finds it.
 */
export const useIndicator = <T extends HTMLElement>(
	active: string,
	selector: string,
) => {
	const ref = useRef<T>(null)
	const placed = useRef(false)

	useLayoutEffect(() => {
		const list = ref.current
		if (!list) return
		const place = (glide: boolean) => {
			const tab = list.querySelector<HTMLElement>(selector)
			const x = `${tab?.offsetLeft ?? 0}px`
			const w = `${tab?.offsetWidth ?? 0}px`
			const { style } = list
			if (
				style.getPropertyValue("--x") === x &&
				style.getPropertyValue("--w") === w
			)
				return
			list.toggleAttribute("data-glide", glide)
			style.setProperty("--x", x)
			style.setProperty("--w", w)
		}
		place(placed.current)
		placed.current = true

		// tabs change width with the window and when the fonts arrive
		const observer = new ResizeObserver(() => place(false))
		observer.observe(list)
		for (const child of list.children) observer.observe(child)
		return () => observer.disconnect()
	}, [active, selector])

	return ref
}
