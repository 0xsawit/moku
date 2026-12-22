// Prepays storage rent for the Moku contracts, so ordinary calls don't have to.
//
// Every call extends the contract code, instance and entries it touches to 30
// days once less than 29 days are left, and the caller pays that rent. It is
// normally a few XLM, but when testnet's Soroban state grows past its target
// size the rent price jumps by 100x or more, and calls no longer fit in a
// transaction (max fee 429 XLM). This script extends everything to 29 days
// plus [days], so calls pay no rent on it for [days].
//
// Anyone may extend an entry, so it uses throwaway accounts funded by Friendbot
// and none of the moku-* keys. A fee above 429 XLM only fits in a fee bump.
//
// usage: node scripts/testnet/extend-ttl.mjs [days] [--only market,oracle] [--send]
//   days    calls that stay free of rent, default 14 (max 150)
//   --only  contracts to cover, default market,oracle,registry,queue
//   --send  send the transactions; without it only the cost is shown

import { readFileSync } from "node:fs"
import { parseArgs } from "node:util"
import {
	Account,
	Address,
	BASE_FEE,
	Contract,
	Keypair,
	Networks,
	Operation,
	SorobanDataBuilder,
	Transaction,
	TransactionBuilder,
	nativeToScVal,
	rpc,
	xdr,
} from "@stellar/stellar-sdk"

const DAY = 17_280 // ledgers
// PERSISTENT_THRESHOLD and INSTANCE_THRESHOLD in contracts/moku-types; the
// Stellar Asset Contract uses the same for balances and 6 days for its instance.
const THRESHOLD_DAYS = 29
const SAC_INSTANCE_THRESHOLD_DAYS = 6
const XLM = 10_000_000
const FRIENDBOT_XLM = 10_000
// The rent price moves every ~5 min, so bid 5% more; the network refunds the rest.
const MARGIN = 1.05
const MAX_BID = (FRIENDBOT_XLM - 5) * XLM

const { values: opts, positionals } = parseArgs({
	allowPositionals: true,
	options: {
		only: { type: "string", default: "market,oracle,registry,queue" },
		send: { type: "boolean", default: false },
	},
})
const days = Number(positionals[0] ?? 14)
const contracts = opts.only.split(",")
if (!(days >= 1 && days <= 150)) throw new Error("days must be 1 to 150")
for (const c of contracts)
	if (!["market", "oracle", "registry", "queue"].includes(c))
		throw new Error(`unknown contract: ${c}`)

const dep = JSON.parse(
	readFileSync(new URL("../../deployments/testnet.json", import.meta.url)),
)
const server = new rpc.Server("https://soroban-testnet.stellar.org")
const xlm = (stroops) => `${(Number(stroops) / XLM).toFixed(2)} XLM`
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

// The public RPC drops or stalls a request now and then.
async function retry(fn) {
	for (let i = 1; ; i++) {
		let timer
		const timeout = new Promise((_, reject) => {
			timer = setTimeout(
				() => reject(new Error("no answer from testnet")),
				10_000,
			)
		})
		try {
			return await Promise.race([fn(), timeout])
		} catch (err) {
			if (i === 5) throw err
			await sleep(1000 * i)
		} finally {
			clearTimeout(timer)
		}
	}
}

// ---- What to extend ----

const addr = (a) => new Address(a).toScVal()
const u32 = (n) => nativeToScVal(n, { type: "u32" })
const vec = (name, ...args) =>
	xdr.ScVal.scvVec([xdr.ScVal.scvSymbol(name), ...args])
const entry = (contract, key) =>
	xdr.LedgerKey.contractData(
		new xdr.LedgerKeyContractData({
			contract: new Address(contract).toScAddress(),
			key,
			durability: xdr.ContractDataDurability.persistent(),
		}),
	)
const balance = (token, who) => entry(token, vec("Balance", addr(who)))

const users = ["alice", "bob", "carol", "dave", "liquidator", "mallory"].map(
	(k) => dep[k],
)
const ttbill = addr(dep.ttbill)
const ttbillAsset = vec("Stellar", ttbill)
const entries = {
	market: [
		entry(dep.market, vec("TotalSupply")),
		...users.flatMap((u) => [
			entry(dep.market, vec("Position", addr(u))),
			balance(dep.market, u),
		]),
		balance(dep.tusdc, dep.market),
		balance(dep.ttbill, dep.market),
	],
	oracle: [
		entry(dep.oracle, vec("AssetCfg", ttbillAsset)),
		entry(
			dep.oracle,
			vec("AssetCfg", vec("Other", xdr.ScVal.scvSymbol("USDC"))),
		),
		entry(dep.oracle, vec("AssetAdmin", ttbillAsset)),
		...[1, 2, 3].map((id) =>
			entry(dep.oracle, vec("Pushed", ttbillAsset, u32(id))),
		),
	],
	// market calls read these too, so they are extended even without the registry code
	registry: [
		...["Issuer", "Bond", "Params", "Market", "Queue"].map((k) =>
			entry(dep.registry, vec(k, ttbill)),
		),
		entry(dep.registry, vec("Liquidator", ttbill, addr(dep.liquidator))),
		balance(dep.tusdc, dep.registry),
	],
	queue: [
		entry(dep.queue, vec("AllowedMarket", addr(dep.market))),
		balance(dep.ttbill, dep.queue),
		balance(dep.tusdc, dep.queue),
	],
}

// Live entries only: { key, ttl (ledgers left), bytes }
async function read(keys) {
	const res = await retry(() => server.getLedgerEntries(...keys))
	return res.entries.map((e) => ({
		key: e.key,
		val: e.val,
		ttl: e.liveUntilLedgerSeq - res.latestLedger,
	}))
}

// One group per transaction: small entries together, each contract's code alone.
async function plan() {
	const names = Object.keys(entries)
	const instances = await read(
		names.map((n) => new Contract(dep[n]).getFootprint()),
	)
	const instanceOf = (n) =>
		instances.find(
			(e) =>
				e.key.toXDR("base64") ===
				new Contract(dep[n]).getFootprint().toXDR("base64"),
		)
	const codeKey = (n) =>
		xdr.LedgerKey.contractCode(
			new xdr.LedgerKeyContractCode({
				hash: instanceOf(n)
					.val.contractData()
					.val()
					.instance()
					.executable()
					.wasmHash(),
			}),
		)
	const small = [
		...names.map((n) => instanceOf(n).key),
		...names.flatMap((n) => entries[n]),
	]
	const sac = [dep.tusdc, dep.ttbill].map((id) =>
		new Contract(id).getFootprint(),
	)
	const target = (THRESHOLD_DAYS + days) * DAY
	const groups = [
		{ name: "instances and entries", keys: small, target },
		{
			name: "token instances",
			keys: sac,
			target: (SAC_INSTANCE_THRESHOLD_DAYS + days) * DAY,
		},
		...contracts.map((n) => ({
			name: `${n} code`,
			keys: [codeKey(n)],
			target,
		})),
	]
	return Promise.all(
		groups.map(async (g) => {
			const live = await read(g.keys)
			return {
				...g,
				keys: live.map((e) => e.key),
				ttl: Math.min(...live.map((e) => e.ttl)),
			}
		}),
	)
}

// ---- Transactions ----

const extendTx = (account, keys, extendTo) =>
	new TransactionBuilder(account, {
		fee: BASE_FEE,
		networkPassphrase: Networks.TESTNET,
	})
		.addOperation(Operation.extendFootprintTtl({ extendTo }))
		.setSorobanData(new SorobanDataBuilder().setReadOnly(keys).build())
		.setTimeout(120)
		.build()

async function quote(keys, extendTo) {
	const tx = extendTx(
		new Account(Keypair.random().publicKey(), "0"),
		keys,
		extendTo,
	)
	const sim = await retry(() => server.simulateTransaction(tx))
	if (rpc.Api.isSimulationError(sim)) throw new Error(sim.error)
	return { fee: Number(sim.minResourceFee), data: sim.transactionData }
}

async function newPurse() {
	const kp = Keypair.random()
	await retry(async () => {
		const res = await fetch(
			`https://friendbot.stellar.org/?addr=${kp.publicKey()}`,
		)
		// 400: a retry after the account was already created
		if (!res.ok && res.status !== 400)
			throw new Error(`Friendbot: HTTP ${res.status}`)
	})
	return kp
}

const spendable = async (kp) => {
	const e = await retry(() => server.getAccountEntry(kp.publicKey()))
	return Number(e.balance().toString()) - 2 * XLM
}

function buildTx(kp, account, keys, extendTo, data, bid) {
	const inner = extendTx(account, keys, extendTo)
	// The builder rejects a resource fee above uint32, so set it on the envelope.
	// Since protocol 23 the inner fee may be lower when a fee bump pays for it.
	const env = inner.toEnvelope()
	env
		.v1()
		.tx()
		.ext(new xdr.TransactionExt(1, data.setResourceFee(String(bid)).build()))
	const signedInner = new Transaction(env, Networks.TESTNET)
	signedInner.sign(kp)
	const tx = TransactionBuilder.buildFeeBumpTransaction(
		kp,
		BASE_FEE,
		signedInner,
		Networks.TESTNET,
	)
	tx.sign(kp)
	return tx
}

async function submit(tx) {
	for (let i = 0; ; i++) {
		const sent = await retry(() => server.sendTransaction(tx))
		if (sent.status === "PENDING" || sent.status === "DUPLICATE") break
		if (sent.status !== "TRY_AGAIN_LATER" || i === 5)
			throw new Error(
				`not accepted: ${sent.status} ${sent.errorResult?.result().switch().name ?? ""}`,
			)
		await sleep(5000)
	}
	const hash = tx.hash().toString("hex")
	let res
	const deadline = Date.now() + 150_000 // the transaction itself expires after 120 s
	do {
		await sleep(2000)
		res = await retry(() => server.getTransaction(hash))
	} while (res.status === "NOT_FOUND" && Date.now() < deadline)
	if (res.status !== "SUCCESS") throw new Error(`${res.status}: ${hash}`)
	const charged = Number(res.resultXdr.feeCharged().toString())
	return { hash, charged }
}

// Extends one group, in steps when the cost is more than one account holds.
async function extend(group) {
	let kp
	let spent = 0
	for (let ttl = group.ttl; ttl < group.target;) {
		let to = group.target
		let q = await quote(group.keys, to)
		if (q.fee * MARGIN > MAX_BID) {
			to = ttl + Math.floor(((to - ttl) * MAX_BID * 0.97) / (q.fee * MARGIN))
			q = await quote(group.keys, to)
		}
		const bid = Math.ceil(q.fee * MARGIN)
		if (!kp || (await spendable(kp)) < bid) kp = await newPurse()
		const account = await retry(() => server.getAccount(kp.publicKey()))
		const { hash, charged } = await submit(
			buildTx(kp, account, group.keys, to, q.data, bid),
		)
		spent += charged
		ttl = to
		console.log(
			`${group.name}: ${(to / DAY).toFixed(1)} days, ${xlm(charged)}, https://stellar.expert/explorer/testnet/tx/${hash}`,
		)
	}
	return spent
}

// ---- Main ----

const groups = await plan()
const quotes = await Promise.all(
	groups.map((g) => (g.ttl < g.target ? quote(g.keys, g.target) : { fee: 0 })),
)
let total = 0
groups.forEach((g, i) => {
	total += quotes[i].fee
	console.log(
		`${g.name.padEnd(24)} ${(g.ttl / DAY).toFixed(1).padStart(5)} -> ${(g.target / DAY).toFixed(1)} days  ${xlm(quotes[i].fee)}`,
	)
})
console.log(
	`${"total".padEnd(24)} ${xlm(total)}, for ${days} days without rent on these entries`,
)

if (!opts.send) {
	console.log(
		"Nothing sent. Add --send to pay this from new Friendbot accounts.",
	)
} else {
	const results = await Promise.allSettled(groups.map(extend))
	results.forEach((r, i) => {
		if (r.status === "rejected")
			console.error(`${groups[i].name} failed: ${r.reason.message}`)
	})
	const spent = results.reduce((sum, r) => sum + (r.value ?? 0), 0)
	console.log(`paid ${xlm(spent)}`)
	if (results.some((r) => r.status === "rejected")) {
		console.error(
			"Run it again: entries that are already extended cost nothing.",
		)
		process.exit(1)
	}
}
