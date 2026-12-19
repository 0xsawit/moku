import {
	allowHttp,
	networkPassphrase,
	rpcUrl,
} from "@stellar-scaffold/app-lib/env"
import { Client as MarketClient } from "credit-market"
import { Client as OracleClient } from "guard-oracle"
import { Client as RegistryClient } from "issuer-registry"
import { Client as QueueClient } from "redemption-queue"
import { deployment } from "../config/deployment"

/**
 * Contract clients built from deployments/testnet.json. The shared instances
 * in `@stellar-scaffold/app-lib/clients` have no source account, which is fine
 * for reads; a transaction needs one, so `clientsFor(address)` builds a set
 * per wallet.
 */
export interface Clients {
	market: MarketClient
	oracle: OracleClient
	registry: RegistryClient
	queue: QueueClient
}

const build = (publicKey?: string): Clients => {
	const base = { networkPassphrase, rpcUrl, allowHttp, publicKey }
	return {
		market: new MarketClient({ ...base, contractId: deployment.market }),
		oracle: new OracleClient({ ...base, contractId: deployment.oracle }),
		registry: new RegistryClient({ ...base, contractId: deployment.registry }),
		queue: new QueueClient({ ...base, contractId: deployment.queue }),
	}
}

/** Read-only clients (simulation runs from a placeholder account). */
export const reader = build()

const byAddress = new Map<string, Clients>()

/** Clients whose transactions use `address` as the source account. */
export const clientsFor = (address: string): Clients => {
	let clients = byAddress.get(address)
	if (!clients) {
		clients = build(address)
		byAddress.set(address, clients)
	}
	return clients
}

/** Contract ID → label, for errors and explorer links. */
export const CONTRACT_LABEL: Record<string, string> = {
	[deployment.market]: "market",
	[deployment.oracle]: "oracle",
	[deployment.registry]: "registry",
	[deployment.queue]: "queue",
	[deployment.ttbill]: "tTBILL",
	[deployment.tusdc]: "USDC",
}
