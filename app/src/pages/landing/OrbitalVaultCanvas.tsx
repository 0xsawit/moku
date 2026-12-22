import { useLayoutEffect, useRef } from "react"
import styles from "./Landing.module.css"

interface RingSpec {
	radiusRatio: number
	tiltX: number
	tiltZ: number
	speed: number
	lineWidth: number
	alpha: number
	ticks?: number
	dashed?: boolean
	arcLength?: number
	nodes: Array<{
		phase: number
		size: number
		gold?: boolean
		trail: number
	}>
}

const RINGS: RingSpec[] = [
	{
		radiusRatio: 0.43,
		tiltX: 1.06,
		tiltZ: -0.28,
		speed: 0.055,
		lineWidth: 1,
		alpha: 0.25,
		ticks: 72,
		nodes: [{ phase: 0.6, size: 2.8, trail: 0.55 }],
	},
	{
		radiusRatio: 0.34,
		tiltX: 0.92,
		tiltZ: 0.46,
		speed: -0.085,
		lineWidth: 1.25,
		alpha: 0.29,
		arcLength: 1.35,
		nodes: [
			{ phase: 1.4, size: 3.1, trail: 0.72 },
			{ phase: 4.5, size: 2.2, trail: 0.42 },
		],
	},
	{
		radiusRatio: 0.265,
		tiltX: 1.24,
		tiltZ: -0.62,
		speed: 0.115,
		lineWidth: 1,
		alpha: 0.22,
		dashed: true,
		nodes: [{ phase: 2.6, size: 2.5, trail: 0.6 }],
	},
	{
		radiusRatio: 0.195,
		tiltX: 0.66,
		tiltZ: 0.18,
		speed: -0.145,
		lineWidth: 1.15,
		alpha: 0.3,
		arcLength: 0.95,
		nodes: [{ phase: 5.1, size: 2.6, trail: 0.65 }],
	},
	{
		radiusRatio: 0.118,
		tiltX: 0.42,
		tiltZ: -0.35,
		speed: 0.22,
		lineWidth: 1.1,
		alpha: 0.34,
		nodes: [{ phase: 0.35, size: 3.6, gold: true, trail: 0.9 }],
	},
]

interface Point3D {
	x: number
	y: number
	z: number
}

const projectRingPoint = (
	angle: number,
	radius: number,
	tiltX: number,
	tiltZ: number,
	yaw: number,
	pitch: number,
): Point3D => {
	const x0 = Math.cos(angle) * radius
	const y0 = Math.sin(angle) * radius

	const cosX = Math.cos(tiltX + pitch)
	const sinX = Math.sin(tiltX + pitch)
	const y1 = y0 * cosX
	const z1 = y0 * sinX

	const cosZ = Math.cos(tiltZ)
	const sinZ = Math.sin(tiltZ)
	const x2 = x0 * cosZ - y1 * sinZ
	const y2 = x0 * sinZ + y1 * cosZ

	const cosY = Math.cos(yaw)
	const sinY = Math.sin(yaw)
	const x3 = x2 * cosY + z1 * sinY
	const z3 = -x2 * sinY + z1 * cosY

	return { x: x3, y: y2, z: z3 }
}

/**
 * Ambient 3D-projected Orbital Vault Rings rendered on a DPR-aware canvas.
 * Distinct from Morpho's hourglass vortex: concentric precision astrolabe
 * rings orbiting a frosted vault core with one subtle Moku gold inner node.
 */
export const OrbitalVaultCanvas = () => {
	const canvasRef = useRef<HTMLCanvasElement | null>(null)

	// A layout effect: React holds back normal effects until a page transition
	// ends, and the rings would pop in late.
	useLayoutEffect(() => {
		const canvas = canvasRef.current
		if (!canvas) return
		const ctx = canvas.getContext("2d")
		if (!ctx) return

		const reduceMotion = window.matchMedia(
			"(prefers-reduced-motion: reduce)",
		).matches

		let width = 0
		let height = 0
		let dpr = 1
		let rafId = 0
		let lastTime = performance.now()
		let elapsed = 12.5
		let hidden = document.hidden

		const pointer = {
			targetYaw: 0,
			targetPitch: 0,
			yaw: 0,
			pitch: 0,
		}

		const resize = () => {
			const rect = canvas.getBoundingClientRect()
			width = Math.max(1, rect.width)
			height = Math.max(1, rect.height)
			dpr = Math.min(window.devicePixelRatio || 1, 2)
			canvas.width = Math.round(width * dpr)
			canvas.height = Math.round(height * dpr)
			ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
		}

		const drawFrame = (t: number) => {
			ctx.clearRect(0, 0, width, height)

			const isCompact = width < 768
			const cx = isCompact ? width * 0.56 : width * 0.65
			const cy = isCompact ? height * 0.34 : height * 0.45
			const baseRadius = isCompact
				? Math.min(width * 0.78, height * 0.58)
				: Math.min(width * 0.64, height * 0.94)
			const fov = baseRadius * 2.5

			// Ambient frosted silver atmospheric glow behind the orbital core
			const halo = ctx.createRadialGradient(
				cx,
				cy,
				baseRadius * 0.02,
				cx,
				cy,
				baseRadius * 0.54,
			)
			halo.addColorStop(0, "rgba(226, 234, 246, 0.085)")
			halo.addColorStop(0.45, "rgba(182, 196, 218, 0.032)")
			halo.addColorStop(1, "rgba(7, 9, 13, 0)")
			ctx.fillStyle = halo
			ctx.beginPath()
			ctx.arc(cx, cy, baseRadius * 0.54, 0, Math.PI * 2)
			ctx.fill()

			// Subtle static architectural crosshairs through orbital center
			ctx.save()
			ctx.strokeStyle = "rgba(218, 228, 242, 0.045)"
			ctx.lineWidth = 1
			ctx.beginPath()
			ctx.moveTo(cx - baseRadius * 0.5, cy)
			ctx.lineTo(cx + baseRadius * 0.5, cy)
			ctx.moveTo(cx, cy - baseRadius * 0.5)
			ctx.lineTo(cx, cy + baseRadius * 0.5)
			ctx.stroke()
			ctx.restore()

			// Central frosted glass vault lens
			const coreR = baseRadius * 0.072
			const coreFill = ctx.createRadialGradient(
				cx - coreR * 0.35,
				cy - coreR * 0.35,
				coreR * 0.05,
				cx,
				cy,
				coreR,
			)
			coreFill.addColorStop(0, "rgba(244, 248, 255, 0.14)")
			coreFill.addColorStop(0.65, "rgba(188, 200, 218, 0.04)")
			coreFill.addColorStop(1, "rgba(188, 200, 218, 0.01)")
			ctx.fillStyle = coreFill
			ctx.beginPath()
			ctx.arc(cx, cy, coreR, 0, Math.PI * 2)
			ctx.fill()

			ctx.strokeStyle = "rgba(232, 240, 250, 0.22)"
			ctx.lineWidth = 1
			ctx.beginPath()
			ctx.arc(cx, cy, coreR, 0, Math.PI * 2)
			ctx.stroke()

			// Draw each 3D-projected orbital ring
			const steps = 112
			for (const ring of RINGS) {
				const r = baseRadius * ring.radiusRatio
				const spin = t * ring.speed

				const project = (theta: number) => {
					const p = projectRingPoint(
						theta,
						r,
						ring.tiltX,
						ring.tiltZ,
						pointer.yaw,
						pointer.pitch,
					)
					const scale = fov / (fov - p.z)
					return {
						sx: cx + p.x * scale,
						sy: cy + p.y * scale,
						depth: (p.z / r + 1) * 0.5, // 0 back -> 1 front
					}
				}

				// Base ring path segmented for depth shading (front brighter than back)
				ctx.save()
				if (ring.dashed) {
					ctx.setLineDash([4, 7])
				}
				ctx.lineWidth = ring.lineWidth
				for (let i = 0; i < steps; i++) {
					const a0 = (i / steps) * Math.PI * 2 + spin
					const a1 = ((i + 1) / steps) * Math.PI * 2 + spin
					const p0 = project(a0)
					const p1 = project(a1)
					const avgDepth = (p0.depth + p1.depth) * 0.5
					const segAlpha = ring.alpha * (0.38 + avgDepth * 0.85)
					ctx.strokeStyle = `rgba(222, 232, 246, ${segAlpha.toFixed(3)})`
					ctx.beginPath()
					ctx.moveTo(p0.sx, p0.sy)
					ctx.lineTo(p1.sx, p1.sy)
					ctx.stroke()
				}
				ctx.restore()

				// Precision radial ticks on outer meridian
				if (ring.ticks) {
					ctx.save()
					ctx.lineWidth = 1
					for (let i = 0; i < ring.ticks; i++) {
						const angle = (i / ring.ticks) * Math.PI * 2 + spin
						const isMajor = i % 6 === 0
						const innerR = r - (isMajor ? 8 : 4)
						const pIn = projectRingPoint(
							angle,
							innerR,
							ring.tiltX,
							ring.tiltZ,
							pointer.yaw,
							pointer.pitch,
						)
						const pOut = projectRingPoint(
							angle,
							r,
							ring.tiltX,
							ring.tiltZ,
							pointer.yaw,
							pointer.pitch,
						)
						const sIn = fov / (fov - pIn.z)
						const sOut = fov / (fov - pOut.z)
						const depth = (pOut.z / r + 1) * 0.5
						const tickAlpha = (isMajor ? 0.28 : 0.12) * (0.4 + depth * 0.75)
						ctx.strokeStyle = `rgba(226, 235, 248, ${tickAlpha.toFixed(3)})`
						ctx.beginPath()
						ctx.moveTo(cx + pIn.x * sIn, cy + pIn.y * sIn)
						ctx.lineTo(cx + pOut.x * sOut, cy + pOut.y * sOut)
						ctx.stroke()
					}
					ctx.restore()
				}

				// Frosted glass highlight ribbon arc
				if (ring.arcLength) {
					ctx.save()
					const arcSteps = 28
					const arcStart = spin * 1.35
					ctx.lineWidth = 5
					ctx.lineCap = "round"
					for (let i = 0; i < arcSteps; i++) {
						const frac = i / arcSteps
						const a0 = arcStart + frac * ring.arcLength
						const a1 = arcStart + ((i + 1) / arcSteps) * ring.arcLength
						const p0 = project(a0)
						const p1 = project(a1)
						const envelope = Math.sin(frac * Math.PI)
						const ribbonAlpha = envelope * 0.14 * (0.45 + p0.depth * 0.7)
						ctx.strokeStyle = `rgba(240, 246, 255, ${ribbonAlpha.toFixed(3)})`
						ctx.beginPath()
						ctx.moveTo(p0.sx, p0.sy)
						ctx.lineTo(p1.sx, p1.sy)
						ctx.stroke()
					}
					ctx.restore()
				}

				// Orbiting nodes with graceful fading tails
				for (const node of ring.nodes) {
					const headAngle = spin * 1.6 + node.phase
					const tailSegments = 20
					const rgb = node.gold ? "227, 169, 43" : "232, 240, 252"

					for (let i = 0; i < tailSegments; i++) {
						const f0 = i / tailSegments
						const f1 = (i + 1) / tailSegments
						const dir = ring.speed >= 0 ? -1 : 1
						const p0 = project(headAngle + dir * f0 * node.trail)
						const p1 = project(headAngle + dir * f1 * node.trail)
						const tailAlpha = (1 - f0) * (node.gold ? 0.42 : 0.28)
						ctx.strokeStyle = `rgba(${rgb}, ${tailAlpha.toFixed(3)})`
						ctx.lineWidth = node.gold ? 1.8 : 1.35
						ctx.beginPath()
						ctx.moveTo(p0.sx, p0.sy)
						ctx.lineTo(p1.sx, p1.sy)
						ctx.stroke()
					}

					const head = project(headAngle)
					const glowRadius = node.size * (node.gold ? 4.4 : 3.4)
					const nodeGlow = ctx.createRadialGradient(
						head.sx,
						head.sy,
						0,
						head.sx,
						head.sy,
						glowRadius,
					)
					nodeGlow.addColorStop(0, `rgba(${rgb}, ${node.gold ? 0.55 : 0.38})`)
					nodeGlow.addColorStop(1, `rgba(${rgb}, 0)`)
					ctx.fillStyle = nodeGlow
					ctx.beginPath()
					ctx.arc(head.sx, head.sy, glowRadius, 0, Math.PI * 2)
					ctx.fill()

					ctx.fillStyle = node.gold ? "#E3A92B" : "#EEF4FC"
					ctx.beginPath()
					ctx.arc(
						head.sx,
						head.sy,
						node.size * (0.85 + head.depth * 0.25),
						0,
						Math.PI * 2,
					)
					ctx.fill()
				}
			}
		}

		const tick = (now: number) => {
			if (hidden) return
			const dt = Math.min(0.05, (now - lastTime) / 1000)
			lastTime = now
			elapsed += dt

			pointer.yaw += (pointer.targetYaw - pointer.yaw) * 0.045
			pointer.pitch += (pointer.targetPitch - pointer.pitch) * 0.045

			drawFrame(elapsed)
			rafId = window.requestAnimationFrame(tick)
		}

		const onPointerMove = (event: PointerEvent) => {
			if (reduceMotion) return
			const nx = event.clientX / Math.max(1, window.innerWidth) - 0.5
			const ny = event.clientY / Math.max(1, window.innerHeight) - 0.5
			pointer.targetYaw = nx * 0.24
			pointer.targetPitch = ny * 0.16
		}

		const onPointerLeave = () => {
			pointer.targetYaw = 0
			pointer.targetPitch = 0
		}

		const onVisibility = () => {
			hidden = document.hidden
			if (!hidden && !reduceMotion) {
				lastTime = performance.now()
				rafId = window.requestAnimationFrame(tick)
			}
		}

		resize()
		drawFrame(elapsed)

		const ro = new ResizeObserver(() => {
			// resizing clears the canvas, so draw before the browser paints
			resize()
			drawFrame(elapsed)
		})
		ro.observe(canvas)

		if (!reduceMotion) {
			window.addEventListener("pointermove", onPointerMove, { passive: true })
			document.addEventListener("mouseleave", onPointerLeave)
			document.addEventListener("visibilitychange", onVisibility)
			lastTime = performance.now()
			rafId = window.requestAnimationFrame(tick)
		}

		return () => {
			window.cancelAnimationFrame(rafId)
			ro.disconnect()
			window.removeEventListener("pointermove", onPointerMove)
			document.removeEventListener("mouseleave", onPointerLeave)
			document.removeEventListener("visibilitychange", onVisibility)
		}
	}, [])

	return (
		<canvas
			ref={canvasRef}
			className={styles.orbitalCanvas}
			aria-hidden="true"
		/>
	)
}
