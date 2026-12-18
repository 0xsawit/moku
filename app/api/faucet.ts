/**
 * POST /api/faucet  { "address": "G…" }
 *
 * Serverless entry point (Vercel's api/ convention, Web Request/Response;
 * other hosts with the same signature work too). Set FAUCET_TBILL_ISSUER_SECRET
 * and FAUCET_USDC_ISSUER_SECRET in the host's environment.
 */
import { FaucetError, runFaucet } from "../server/faucet"

const json = (body: unknown, status = 200) =>
	new Response(JSON.stringify(body), {
		status,
		headers: { "content-type": "application/json" },
	})

export async function POST(request: Request): Promise<Response> {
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
