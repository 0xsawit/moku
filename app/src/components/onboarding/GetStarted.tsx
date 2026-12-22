import { useQueryClient } from "@tanstack/react-query"
import { useState, type ReactNode } from "react"
import { TTBILL, TUSDC } from "../../config/deployment"
import { useWalletAssets } from "../../data/account"
import { keys } from "../../data/protocol"
import { useTx } from "../../data/useTx"
import { useNotification } from "../../hooks/useNotification"
import { useWallet } from "../../hooks/useWallet"
import { describeError } from "../../lib/errors"
import { fundWithFriendbot, requestTestTokens } from "../../lib/faucet"
import { addTrustlines, EXPLORER_URL } from "../../lib/stellar"
import { CheckList, type Check } from "../ui/CheckList"
import { Collapse } from "../ui/Collapse"
import { Spinner } from "../ui/Spinner"
import styles from "./GetStarted.module.css"

type Step = "fund" | "trust" | "tokens"

const LABEL: Record<Step, string> = {
	fund: "Fund with test XLM",
	trust: "Add trustlines",
	tokens: "Get test tokens",
}

const STORAGE_KEY = "moku:onboarded:v1"
const legacyDismissKey = (address: string) => `moku-onboarded-${address}`

/** In-memory cache of dismissed addresses to avoid repeated localStorage reads. */
let dismissedCache: Set<string> | null = null

const getDismissedSet = (): Set<string> => {
	if (dismissedCache) return dismissedCache
	const set = new Set<string>()
	try {
		const raw = localStorage.getItem(STORAGE_KEY)
		if (raw) {
			const parsed: unknown = JSON.parse(raw)
			if (Array.isArray(parsed)) {
				for (const item of parsed) {
					if (typeof item === "string") set.add(item)
				}
			}
		}
	} catch {
		// Private mode, disabled storage, or corrupted value: fall back safely.
	}
	dismissedCache = set
	return set
}

const isAddressDismissed = (address: string): boolean => {
	const set = getDismissedSet()
	if (set.has(address)) return true
	try {
		if (localStorage.getItem(legacyDismissKey(address)) === "1") {
			set.add(address)
			localStorage.setItem(STORAGE_KEY, JSON.stringify([...set]))
			localStorage.removeItem(legacyDismissKey(address))
			return true
		}
	} catch {
		// Ignore storage restrictions.
	}
	return false
}

const markAddressDismissed = (address: string) => {
	const set = getDismissedSet()
	set.add(address)
	try {
		localStorage.setItem(STORAGE_KEY, JSON.stringify([...set]))
	} catch {
		// Private mode or quota exceeded: dismissal still holds for this session.
	}
}

/**
 * Three steps from a fresh wallet to one that can use Moku on testnet:
 * XLM from Friendbot, tTBILL and USDC trustlines (the wallet signs), then
 * the faucet allowlists the wallet and sends 1,000 tTBILL and 5,000 tUSDC.
 * Null unless a step is missing for the connected wallet.
 */
const useGetStartedCard = (): ReactNode => {
	const { address, watching, ensureNetwork } = useWallet()
	const wallet = useWalletAssets(address)
	const { track } = useTx()
	const { addNotification } = useNotification()
	const queryClient = useQueryClient()
	const [running, setRunning] = useState<Step>()
	// hidden for this wallet: clicked here, or on an earlier visit
	const [hiddenFor, setHiddenFor] = useState<string>()
	const dismissed =
		Boolean(address) &&
		(hiddenFor === address || (address ? isAddressDismissed(address) : false))

	const w = wallet.data
	if (!address || watching || !w || dismissed) return null

	const tbill = w.trustlines[TTBILL.code]
	const usdc = w.trustlines[TUSDC.code]
	const done: Record<Step, boolean> = {
		fund: w.funded,
		trust: Boolean(tbill?.exists && usdc?.exists),
		tokens:
			Boolean(tbill?.authorized) &&
			((tbill?.balance ?? 0n) > 0n || (usdc?.balance ?? 0n) > 0n),
	}
	const next = (["fund", "trust", "tokens"] as const).find((s) => !done[s])
	if (!next) return null

	const refresh = () =>
		queryClient.invalidateQueries({ queryKey: keys.wallet(address) })

	const runStep = async (step: Step): Promise<boolean> => {
		setRunning(step)
		try {
			if (step === "fund") {
				await fundWithFriendbot(address)
				addNotification("Funded with 10,000 test XLM.", "success")
			} else if (step === "trust") {
				const missing = [TTBILL, TUSDC].filter(
					(a) => !w.trustlines[a.code]?.exists,
				)
				const outcome = await track(
					"Add trustlines",
					async (from, sign) => ({
						value: undefined,
						hash: await addTrustlines(from, missing, sign),
					}),
					[keys.wallet(address)],
				)
				if (!outcome.ok) return false
			} else {
				const res = await requestTestTokens(address)
				addNotification(
					`Allowlisted for tTBILL. Received ${Number(res.sent.tbill).toLocaleString()} tTBILL and ${Number(res.sent.usdc).toLocaleString()} tUSDC.`,
					"success",
					res.hash
						? { href: `${EXPLORER_URL}/tx/${res.hash}`, label: "View" }
						: undefined,
				)
			}
			await refresh()
			return true
		} catch (err) {
			addNotification(describeError(err), "error")
			return false
		} finally {
			setRunning(undefined)
		}
	}

	/** Runs every missing step in order, stopping at the first failure. */
	const runAll = async () => {
		// before Friendbot: a wallet that can't sign here has no use for the XLM
		if (!(await ensureNetwork())) return
		for (const step of ["fund", "trust", "tokens"] as const) {
			if (done[step]) continue
			if (!(await runStep(step))) return
		}
	}

	const state = (step: Step): Check["state"] =>
		done[step] ? "ok" : running === step ? "wait" : "warn"

	return (
		<section className={`glass ${styles.card}`} aria-label="Get started">
			<div className={styles.text}>
				<span className={styles.title}>New here? Get test tokens</span>
				<span className="small muted">
					Moku currently runs on Stellar testnet with mock assets. Three quick
					steps and this wallet can borrow, lend and repay.
				</span>
			</div>
			<CheckList
				checks={[
					{ label: "Test XLM for fees", state: state("fund") },
					{ label: "tTBILL and USDC trustlines", state: state("trust") },
					{
						label: "Allowlisted, 1,000 tTBILL + 5,000 tUSDC",
						state: state("tokens"),
					},
				]}
			/>
			<div className={styles.actions}>
				<button
					type="button"
					className="btn btn-gold"
					disabled={running !== undefined}
					onClick={() => void runAll()}
				>
					{running && <Spinner />}
					{running ? `${LABEL[running]}…` : LABEL[next]}
				</button>
				<button
					type="button"
					className="btn btn-sm"
					onClick={() => {
						markAddressDismissed(address)
						setHiddenFor(address)
					}}
				>
					Hide
				</button>
			</div>
		</section>
	)
}

/** The onboarding card. The page below makes room for it, and closes up after. */
export const GetStarted = () => {
	const card = useGetStartedCard()
	return (
		<Collapse open={card !== null} gap={24}>
			{card}
		</Collapse>
	)
}
