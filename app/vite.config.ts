import react from "@vitejs/plugin-react"
import { defineConfig, loadEnv, type Plugin } from "vite"
import { nodePolyfills } from "vite-plugin-node-polyfills"
import wasm from "vite-plugin-wasm"
import type * as FaucetApi from "./api/faucet"

type FaucetModule = typeof FaucetApi

/**
 * Serves api/faucet.ts in `vite` dev, with the FAUCET_* secrets from
 * app/.env (never exposed to the browser: only PUBLIC_ vars are).
 */
const devFaucet = (mode: string): Plugin => ({
	name: "moku-dev-faucet",
	configureServer(server) {
		const env = loadEnv(mode, process.cwd(), "FAUCET_")
		server.middlewares.use("/api/faucet", (req, res) => {
			let body = ""
			req.on("data", (chunk: Buffer) => (body += chunk.toString()))
			req.on("end", () => {
				void (async () => {
					res.setHeader("content-type", "application/json")
					if (req.method !== "POST") {
						res.statusCode = 405
						res.end(JSON.stringify({ error: "POST only" }))
						return
					}
					try {
						const faucet = (await server.ssrLoadModule(
							"/api/faucet.ts",
						)) as FaucetModule
						Object.assign(process.env, env)
						const response = await faucet.default.fetch(
							new Request("http://localhost/api/faucet", {
								method: "POST",
								body,
							}),
						)
						res.statusCode = response.status
						res.end(await response.text())
					} catch (err) {
						server.config.logger.error(String(err))
						res.statusCode = 500
						res.end(JSON.stringify({ error: "Dev faucet failed to load." }))
					}
				})()
			})
		})
	},
})

// https://vite.dev/config/
export default defineConfig(({ mode }) => ({
	plugins: [
		react(),
		devFaucet(mode),
		nodePolyfills({
			include: ["buffer"],
			globals: {
				Buffer: true,
			},
		}),
		wasm(),
	],
	build: {
		target: "esnext",
	},
	optimizeDeps: {
		exclude: ["@stellar/stellar-xdr-json"],
	},
	define: {
		global: "window",
	},
	envPrefix: "PUBLIC_",
	server: {
		proxy: {
			"/friendbot": {
				target: "http://localhost:8000/friendbot",
				changeOrigin: true,
			},
		},
	},
}))
