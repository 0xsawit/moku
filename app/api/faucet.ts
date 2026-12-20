/**
 * POST /api/faucet  { "address": "G…" }
 *
 * Serverless entry point in Vercel's api/ convention, using the Web-standard
 * `fetch` export (Request in, Response out). Set FAUCET_TBILL_ISSUER_SECRET
 * and FAUCET_USDC_ISSUER_SECRET in the host's environment. vite dev serves
 * the same handler (see vite.config.ts).
 */
import { FaucetError, runFaucet } from "../server/faucet.js"

const json = (body: unknown, status = 200) =>
	new Response(JSON.stringify(body), {
		status,
		headers: { "content-type": "application/json" },
	})

const handle = async (request: Request): Promise<Response> => {
	if (request.method !== "POST") return json({ error: "POST only" }, 405)
	let address: unknown
	try {
		;({ address } = (await request.json()) as { address?: unknown })
	} catch {
		return json({ error: "Send JSON: { address }" }, 400)
	}
	try {
		return json(await runFaucet(String(address ?? ""), process.env))
	} catch (err) {
		if (err instanceof FaucetError)
			return json({ error: err.message }, err.status)
		console.error(err)
		return json({ error: "The faucet hit an unexpected error." }, 500)
	}
}

export default { fetch: handle }
