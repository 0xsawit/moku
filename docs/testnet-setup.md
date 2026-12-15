# Testnet setup: oracles and the tTBILL / tUSDC assets

Research notes for the first testnet borrow. Everything marked **verified** was
checked against Stellar testnet on 2026-12-15 (protocol 30, Stellar CLI 30.0.1)
by calling the contracts directly or by running the commands below with
throwaway keys. Testnet is reset roughly once a quarter, so re-check contract
IDs after a reset.

- [1. Price oracles on testnet](#1-price-oracles-on-testnet)
  - [Reflector (SEP-40)](#reflector-sep-40)
  - [RedStone](#redstone)
  - [Chainlink Data Feeds](#chainlink-data-feeds)
  - [Others](#others-not-planned)
  - [What this means for guard-oracle](#what-this-means-for-guard-oracle)
  - [Calling the feeds from soroban-sdk 28](#calling-the-feeds-from-soroban-sdk-28)
- [2. Issuing tTBILL and tUSDC](#2-issuing-ttbill-and-tusdc)
  - [How the flags behave with contracts (verified)](#how-the-flags-behave-with-contracts-verified)
  - [Step by step with the Stellar CLI](#step-by-step-with-the-stellar-cli)
  - [Same thing with the JS SDK](#same-thing-with-the-js-sdk)
  - [Design notes for credit-market and issuer-registry](#design-notes-for-credit-market-and-issuer-registry)

---

## 1. Price oracles on testnet

Source list: <https://developers.stellar.org/docs/data/oracles/oracle-providers>.

### Reflector (SEP-40)

| Feed | Testnet contract | Base | Assets (verified) |
| --- | --- | --- | --- |
| External CEX & DEX | `CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63` | `Other(USD)` | BTC, ETH, USDT, XRP, SOL, **USDC**, ADA, AVAX, DOT, MATIC, LINK, DAI, ATOM, **XLM**, UNI, **EURC** |
| Stellar DEX | `CAVLP5DH2GJPZMVO7IJY4CVOD5MWEFTJFVPD2YY2FQXOQHRGHK4D6HLP` | `Stellar(CA2E53…JGHY7)` | 9 assets, keyed by SAC address `Stellar(C…)` |
| Fiat FX | `CCSSOHTBL3LEWUCBBEB5NJFC2OKFRC74OWEIJIZLRJBGAAU4VMU5NV4W` | `Other(USD)` | EUR, GBP, CHF, CAD, MXN, ARS, BRL, THB, XAU |

Verified properties (all three contracts, contract `version` = 7):

- `decimals()` = **14**. Example: `lastprice(Other("XLM"))` returned
  `11884094190812` = 0.11884 USD; USDC returned `99991111724958` = 0.99991.
- `resolution()` = **300** seconds. A new price every 5 minutes; the latest one
  was about 4 minutes old when checked.
- `history_retention_period()` = 86400 (24 h).
- **There is no `twap` function in v7.** The read functions are `lastprice`,
  `price(asset, timestamp)` and `prices(asset, records)`. Compute a TWAP in our
  contract from `prices(asset, n)`. (Asking for 5 records returned 6, so do not
  rely on the exact count; loop over what comes back.)
- Reads are free: simulation needs no auth and no fee. The `fee_config`
  (`Some(CBULLEX…, 100)`) only applies to `extend_asset_ttl`, which sponsors how
  long an asset feed is kept. `expires()` for XLM/USDC/EURC is far in the
  future, so we don't need to pay anything.
- The CEX/DEX feed keys assets by **symbol** (`Asset::Other(symbol)`), not by
  SAC address. Our own tTBILL is of course not listed anywhere.

### RedStone

RedStone on Stellar is a **push** model. Testnet has no SEP-40 contract (the
SEP-40 one is mainnet only), but there is a multi-feed adapter.

| Contract | Testnet ID |
| --- | --- |
| Multi-feed adapter (BTC, ETH, XLM, USDC, PYUSD, SolvBTC) | `CBIHT4HVRIT5OMVLSXZ44J2ZAXYBDDGOSCN3LTN2DOC6SWHDS5IP6BK3` |
| BTC/USD feed | `CA4ANRUJLWRNEY6JT46LP2O7YM2R7HJWYWWIQUPW3WQEYXTV7GHIPC3L` |
| ETH/USD feed | `CBCT7A5D5SBYUNXYD223N7ODZGENYJPEK32XNVWM3DJ4YFIWQGZUHWIM` |

Verified on the adapter:

- `read_price_data_for_feed(feed_id: String) -> PriceData { price: U256, package_timestamp: u64, write_timestamp: u64 }`
  works with feed IDs `"XLM"`, `"USDC"`, `"BTC"`.
- **8 decimals** (`USDC` = `99980963` = 0.9998).
- **Timestamps are in milliseconds**, not seconds. Divide by 1000 before
  comparing with `env.ledger().timestamp()`.
- The value was about **1.5 hours old** when checked. Updates are driven by
  deviation or a 12 to 24 h heartbeat, so a quiet stablecoin can be many hours
  old.
- Batch read: `read_price_data(feed_ids: Vec<String>) -> Vec<PriceData>`.

### Chainlink Data Feeds

One proxy serves every feed. It is **not SEP-40**; you pick a feed by its
32-byte `data_id`.

- Testnet proxy: `CBUF6IADAWPWIDWRTHJNINKXHG2UTIQ6TU2F2HRAXWAI7OT3KJPKK6O4`
- `latest_round(data_id: BytesN<32>, decimals: u32) -> Result<Round, ProxyReadError>`
  where `Round { answer: I256, round_id: u64, timestamp: u64 }` (seconds).
- You choose the output `decimals`; the proxy rescales. Most feeds accept 8 or
  more; the NAV / reference-rate feeds need at least 18 (`get_min_decimals`),
  otherwise error `#51 InvalidDecimals`.

Testnet feeds (verified with `description` and `latest_round`):

| Feed | `data_id` | Age when checked |
| --- | --- | --- |
| XLM/USD | `017be2f55a000332000000000000000000000000000000000000000000000000` | ~1.9 h |
| USDC/USD | `01a80ff216000332000000000000000000000000000000000000000000000000` | ~16 h |
| USDT/USD | `016d06ebb6000332000000000000000000000000000000000000000000000000` | ~16 h |
| EURC/USD | `01962615c3000332000000000000000000000000000000000000000000000000` | ~21 h |
| BTC/USD | `01a0b4d920000332000000000000000000000000000000000000000000000000` | ~1.9 h |
| ETH/USD | `01d585327c000332000000000000000000000000000000000000000000000000` | ~1.6 h |
| LINK/USD | `0101199b3b000332000000000000000000000000000000000000000000000000` | ~1 h |
| **USPC NAV** (tokenized fund NAV, min 18 decimals) | `016e06407e000332000000000000000000000000000000000000000000000000` | ~19 h, value 1.0410 |
| XAUM reference rate (min 18 decimals) | `0197aabf9c000332000000000000000000000000000000000000000000000000` | ~0.6 h |

The USPC NAV feed is interesting for the pitch: it is a real NAV feed for a
tokenized fund on Stellar testnet, which is exactly the kind of data Moku's
NAV path consumes.

### Others (not planned)

- **Band**: testnet `CBRV5ZEQSSCQ4FFO64OF46I3UASBVEJNE5C2MCFWVIXL4Z7DMD7PJJMF`.
- **DIA**: testnet `CAEDPEZDRCEJCF73ASC5JGNKCIJDV2QJQSW6DJ6B74MYALBNKCJ5IFP4` (USDC, BTC, DIA only).
- **Pyth**: verifier `CAYFT5JE3UQTKT4Q6ZOZK4FXVYVT6RE3MFC7STA4UB6WAEGBT65MRU52`; pull model and needs a paid subscription for data. Stays a stretch goal.

### What this means for guard-oracle

1. **No public oracle prices tTBILL.** It is our own testnet asset. The
   external feeds can only price things like USDC/USD (the debt asset) and XLM.
   tTBILL's price has to come from the **issuer NAV feed** that guard-oracle
   stores itself. Proposal: median of Reflector + RedStone + Chainlink for
   **USDC/USD**, and the issuer NAV (bounded by the deviation guard) for
   **tTBILL/USD**; collateral value = `nav_tbill / median_usdc`.
2. **Unit mismatch.** Normalize everything to one internal scale (for example
   14 decimals, matching Reflector) before taking a median:
   Reflector 14 dp `i128`, RedStone 8 dp `U256` with ms timestamps, Chainlink
   caller-chosen dp `I256`.
3. **Freshness conflicts with the PRD parameter "max feed age 15 min".** Only
   Reflector meets that on testnet. RedStone and Chainlink stable feeds are
   often hours old because of their heartbeats. With a single 15 min limit,
   quorum "2 of 4" would usually fail. Options: a per-source max age (Reflector
   15 min, RedStone and Chainlink 24 h for stablecoins), or keep 15 min and
   accept that the demo runs on Reflector + NAV only.
   **Decided (Harun, 2026-12-15): per-source max age.** Reflector 15 min,
   RedStone and Chainlink 24 h for stablecoin feeds. The 200 bps deviation
   guard and the 2-of-4 quorum still apply on top.

### Calling the feeds from soroban-sdk 28

Declare the foreign interface with `#[contractclient]` and mirror the types.
Type and variant names must match exactly (`Asset::Stellar` / `Asset::Other`,
field names), because they are encoded by name.

```rust
use soroban_sdk::{contractclient, contracterror, contracttype, Address, BytesN, Env, String, Symbol, Vec, I256, U256};

// ---- Reflector (SEP-40) ----
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Asset {
    Stellar(Address),
    Other(Symbol),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceData {
    pub price: i128,     // 14 decimals on testnet
    pub timestamp: u64,  // seconds
}

#[contractclient(name = "ReflectorClient")]
pub trait Sep40 {
    fn decimals(env: Env) -> u32;
    fn resolution(env: Env) -> u32;
    fn lastprice(env: Env, asset: Asset) -> Option<PriceData>;
    fn prices(env: Env, asset: Asset, records: u32) -> Option<Vec<PriceData>>;
}

// usage
// let p = ReflectorClient::new(&env, &reflector_id)
//     .lastprice(&Asset::Other(Symbol::new(&env, "USDC")))
//     .ok_or(Error::NoPrice)?;

// ---- RedStone adapter ----
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedStonePriceData {          // struct name is free; field names must match
    pub package_timestamp: u64,         // milliseconds
    pub price: U256,                    // 8 decimals
    pub write_timestamp: u64,           // milliseconds
}

#[contractclient(name = "RedStoneClient")]
pub trait RedStoneAdapter {
    fn read_price_data_for_feed(env: Env, feed_id: String) -> RedStonePriceData;
}

// ---- Chainlink proxy ----
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Round {
    pub answer: I256,
    pub round_id: u64,
    pub timestamp: u64, // seconds
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ProxyReadError {
    NoDataPresent = 50,
    InvalidDecimals = 51,
    RoundsToZero = 52,
}

#[contractclient(name = "ChainlinkProxyClient")]
pub trait DataFeedsProxy {
    fn latest_round(env: Env, data_id: BytesN<32>, decimals: u32) -> Result<Round, ProxyReadError>;
}
```

Notes:

- A plain `client.method()` call traps if the foreign contract errors. Use
  `try_lastprice` / `try_latest_round` / `try_read_price_data_for_feed` when one
  failing source should only drop out of the median instead of reverting the
  whole call.
- `U256` / `I256` to `i128`: use `.to_u128()` / `.to_i128()` (returns
  `Option`) after rescaling.
- For unit tests, deploy a small mock contract with the same function names;
  the real feeds are only on testnet.

Handy CLI reads:

```bash
stellar contract invoke --network testnet --id CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63 \
  --source-account harun --send=no -- lastprice --asset '{"Other":"USDC"}'

stellar contract invoke --network testnet --id CBIHT4HVRIT5OMVLSXZ44J2ZAXYBDDGOSCN3LTN2DOC6SWHDS5IP6BK3 \
  --source-account harun --send=no -- read_price_data_for_feed --feed_id USDC

stellar contract invoke --network testnet --id CBUF6IADAWPWIDWRTHJNINKXHG2UTIQ6TU2F2HRAXWAI7OT3KJPKK6O4 \
  --source-account harun --send=no -- latest_round \
  --data_id 01a80ff216000332000000000000000000000000000000000000000000000000 --decimals 8

# full interface of any contract
stellar contract info interface --network testnet --id <CONTRACT_ID> --output rust
```

---

## 2. Issuing tTBILL and tUSDC

tTBILL is a **classic Stellar asset** with real issuer controls, wrapped by its
Stellar Asset Contract (SAC) so Soroban contracts can hold it. tUSDC is a
plain mock asset we mint ourselves (Harun's decision: self-minted, labelled
as mock). Circle's real testnet USDC also exists
(`USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5`, SAC
`CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA`) but we can't
mint it, so the mock is easier for seeding the lending pool.

Issuer flags on tTBILL:

| Flag | Effect |
| --- | --- |
| `AUTH_REQUIRED` | Every holder (account trustline or contract balance) must be authorized by the issuer before it can receive. |
| `AUTH_REVOCABLE` | Issuer can de-authorize (freeze) a holder. Required for clawback. |
| `AUTH_CLAWBACK_ENABLED` | Issuer can claw back. Must be set **before** trustlines exist; it only applies to trustlines created afterwards. |

### How the flags behave with contracts (verified)

Tested with a throwaway issuer, a holder account and two deployed contracts:

| Action | Result |
| --- | --- |
| Transfer tTBILL to a contract that was never authorized | fails, SAC error `#11` (`BalanceDeauthorizedError`) |
| `set_authorized(contract, true)`, then transfer | works |
| Issuer `mint` to an authorized contract | works |
| `set_authorized(account, false)` (freeze), then that account sends | fails `#11` |
| Issuer `mint` to a frozen account | fails `#11` |
| Transfer **into** a frozen contract | fails `#11` |
| `clawback` from a **frozen** contract | **works** (clawback ignores the freeze) |
| `clawback` more than the balance | fails `#10` (`BalanceError`) |
| `authorized(id)` view on the SAC | returns the current flag |

Takeaways for Moku:

- The **credit-market contract itself must be authorized** on tTBILL
  (`set_authorized(credit_market, true)`), or no borrower can deposit
  collateral. Same for redemption-queue and every liquidator contract or
  account that may receive tTBILL.
- If the issuer freezes the credit-market contract, **all** tTBILL inside it is
  stuck (it cannot send either). So the "freeze a borrower" circuit breaker
  should be a per-position flag inside credit-market that the issuer (through
  issuer-registry) can set, not a SAC freeze of the market.
- Clawback from the market's pooled balance works even while frozen; Moku must
  reduce the specific borrower's recorded collateral in the same flow so the
  books stay consistent (the planned auto-repay from the issuer bond).

### Step by step with the Stellar CLI

Amounts on the CLI are in the smallest unit (7 decimals): `10000000000` =
1,000 tokens.

```bash
export STELLAR_NETWORK=testnet

# 0. Keys (Friendbot funds them)
stellar keys generate tbill-issuer --fund
stellar keys generate usdc-issuer  --fund
stellar keys generate alice        --fund     # borrower
stellar keys generate bob          --fund     # lender / liquidator
I=$(stellar keys address tbill-issuer)
U=$(stellar keys address usdc-issuer)

# 1. Issuer flags. Do this FIRST, before anyone opens a trustline.
stellar tx new set-options --source-account tbill-issuer \
  --set-required --set-revocable --set-clawback-enabled

# 2. Deploy the SACs (anyone may do it; the SAC admin defaults to the issuer)
stellar contract asset deploy --source-account tbill-issuer --asset TBILL:$I --alias ttbill
stellar contract asset deploy --source-account usdc-issuer  --asset USDC:$U  --alias tusdc
stellar contract id asset --asset TBILL:$I     # prints the same C... id

# 3. Classic account holders: trustline + issuer authorization
stellar tx new change-trust --source-account alice --line TBILL:$I
stellar tx new set-trustline-flags --source-account tbill-issuer \
  --trustor $(stellar keys address alice) --asset TBILL:$I --set-authorize
#    (or via the SAC: stellar token set-authorized --id ttbill --account alice --authorize true --source-account tbill-issuer)

# 4. Issue tTBILL to alice (classic payment from the issuer = mint)
stellar tx new payment --source-account tbill-issuer \
  --destination $(stellar keys address alice) --asset TBILL:$I --amount 10000000000

# 5. Contracts: no trustline needed, only authorization (after deploying Moku)
stellar token set-authorized --id ttbill --account <CREDIT_MARKET_ID> --authorize true --source-account tbill-issuer
stellar token set-authorized --id ttbill --account <REDEMPTION_QUEUE_ID> --authorize true --source-account tbill-issuer

# 6. Freeze / unfreeze a holder
stellar token set-authorized --id ttbill --account alice --authorize false --source-account tbill-issuer
stellar token set-authorized --id ttbill --account alice --authorize true  --source-account tbill-issuer
stellar contract invoke --id ttbill --source-account alice --send=no -- authorized --id <ADDRESS>

# 7. Clawback (works on accounts and contracts, frozen or not)
stellar token clawback --id ttbill --from <ADDRESS> --amount 4000000000 --source-account tbill-issuer

# 8. Mock tUSDC: no flags, mint freely to the lender
stellar tx new change-trust --source-account bob --line USDC:$U
stellar tx new payment --source-account usdc-issuer \
  --destination $(stellar keys address bob) --asset USDC:$U --amount 1000000000000
stellar token mint --id tusdc --to <CONTRACT_ID> --amount 1000000000000 --source-account usdc-issuer

# Balances and transfers through the SAC (signer is --from)
stellar token balance  --id ttbill --account <ADDRESS>
stellar token transfer --id ttbill --from alice --to <CREDIT_MARKET_ID> --amount 1000000000
```

Optional: `stellar token set-admin --id ttbill --new-admin <ISSUER_REGISTRY_ID>`
hands the SAC admin role (mint, set_authorized, clawback) to a contract, so
issuer-registry could freeze or claw back on-chain without the issuer key
signing each time. The classic issuer account keeps its own powers. This is a
design choice, not needed for the first borrow.

### Same thing with the JS SDK

Not run end to end here (the CLI path above was), but these are the
`@stellar/stellar-sdk` 17.x building blocks. Useful later for `npm run demo`.

```ts
import { Asset, AuthClawbackEnabledFlag, AuthRequiredFlag, AuthRevocableFlag, Horizon, Keypair,
         Networks, Operation, TransactionBuilder, rpc } from "@stellar/stellar-sdk";

const horizon = new Horizon.Server("https://horizon-testnet.stellar.org");
const server = new rpc.Server("https://soroban-testnet.stellar.org");
const issuer = Keypair.fromSecret(process.env.TBILL_ISSUER_SECRET!);
const TBILL = new Asset("TBILL", issuer.publicKey());

async function submit(source: Keypair, ...ops: any[]) {
  const acct = await horizon.loadAccount(source.publicKey());
  const tx = new TransactionBuilder(acct, { fee: "1000", networkPassphrase: Networks.TESTNET })
    .addOperation(ops[0]); ops.slice(1).forEach((o) => tx.addOperation(o));
  const built = tx.setTimeout(60).build();
  built.sign(source);
  return horizon.submitTransaction(built);
}

// 1. flags
await submit(issuer, Operation.setOptions({
  setFlags: (AuthRequiredFlag | AuthRevocableFlag | AuthClawbackEnabledFlag) as any,
}));

// 2. trustline (holder) + authorize (issuer) + issue
await submit(alice, Operation.changeTrust({ asset: TBILL }));
await submit(issuer, Operation.setTrustLineFlags({
  trustor: alice.publicKey(), asset: TBILL, flags: { authorized: true },
}));
await submit(issuer, Operation.payment({ destination: alice.publicKey(), asset: TBILL, amount: "1000" }));

// 3. deploy the SAC (Soroban op: simulate, then send through RPC)
const acct = await server.getAccount(issuer.publicKey());
let tx = new TransactionBuilder(acct, { fee: "1000", networkPassphrase: Networks.TESTNET })
  .addOperation(Operation.createStellarAssetContract({ asset: TBILL }))
  .setTimeout(60).build();
tx = await server.prepareTransaction(tx);
tx.sign(issuer);
await server.sendTransaction(tx);
const tbillSac = TBILL.contractId(Networks.TESTNET);

// 4. set_authorized / clawback on contracts go through the SAC:
//    new Contract(tbillSac).call("set_authorized", Address(id).toScVal(), xdr.ScVal.scvBool(true))
//    new Contract(tbillSac).call("clawback", Address(from).toScVal(), nativeToScVal(amount, { type: "i128" }))
//    Classic accounts can also use Operation.setTrustLineFlags({ flags: { authorized: false } })
//    and Operation.clawback({ asset: TBILL, from, amount }).
```

### Design notes for credit-market and issuer-registry

- Use the SAC through `soroban_sdk::token::TokenClient` (transfer, balance) and
  `soroban_sdk::token::StellarAssetClient` (admin functions: `set_authorized`,
  `authorized`, `clawback`, `mint`).
- Before accepting collateral, credit-market can check
  `StellarAssetClient::new(&env, &tbill).authorized(&borrower)` and return a
  clear error instead of letting the SAC fail with `#11`.
- Seeding order for the demo: flags, then SACs, then deploy Moku contracts,
  then `set_authorized` for every Moku contract and every allowlisted
  liquidator, then trustlines and authorizations for the demo accounts, then
  issue tTBILL and mint tUSDC.
