// Formats Stellar CLI JSON output for the demo. Plain Node, no deps.
//
//   node fmt.mjs account '<account json>'   one readable line
//   node fmt.mjs field '<json>' <name>       raw value of a field, for bash
//   node fmt.mjs tok <raw i128>              7-decimal token amount
//   node fmt.mjs price <raw i128>            14-decimal price
//   node fmt.mjs bps <n>                     basis points as a percentage

const [, , cmd, a, b] = process.argv;

const unquote = (v) => String(v ?? "").replace(/^"|"$/g, "");
const big = (v) => BigInt(unquote(v) || "0");
const I128_MAX = (1n << 127n) - 1n;
// bash can't hold i128::MAX ("no debt" health factor)
const BASH_MAX = 9_000_000_000_000_000_000n;

function fixed(raw, decimals, shown) {
  let v = big(raw);
  const neg = v < 0n;
  if (neg) v = -v;
  const scale = 10n ** BigInt(decimals);
  const whole = (v / scale).toLocaleString("en-US");
  const frac = (v % scale).toString().padStart(decimals, "0").slice(0, shown);
  return `${neg ? "-" : ""}${whole}.${frac}`;
}

const tok = (raw) => fixed(raw, 7, 2);
const price = (raw) => fixed(raw, 14, 4);
const hf = (raw) => (big(raw) === I128_MAX ? "no debt" : fixed(raw, 7, 3));

switch (cmd) {
  case "account": {
    const x = JSON.parse(a);
    const frozen = x.frozen ? " (frozen)" : "";
    console.log(
      `collateral ${tok(x.collateral)} tTBILL (worth ${tok(x.collateral_value)} tUSDC)` +
        ` | debt ${tok(x.debt)} tUSDC | HF ${hf(x.health_factor)}` +
        ` | status ${x.status}${frozen}`,
    );
    break;
  }
  case "field": {
    const v = JSON.parse(a)[b];
    if (typeof v === "boolean" || typeof v === "string" && isNaN(Number(v))) {
      console.log(String(v));
    } else {
      const n = big(v);
      console.log(String(n > BASH_MAX ? BASH_MAX : n));
    }
    break;
  }
  case "tok":
    console.log(tok(a));
    break;
  case "price":
    console.log(price(a));
    break;
  case "bps":
    console.log(`${(Number(unquote(a)) / 100).toFixed(2)}%`);
    break;
  default:
    console.error(`unknown command ${cmd}`);
    process.exit(1);
}
