#!/usr/bin/env bash
# Install step of the Vercel build (`installCommand` in app/vercel.json). The
# contract clients aren't committed and the lockfile expects them as
# workspaces, so they are generated before `npm ci`, like in CI.
set -euo pipefail
cd "$(dirname "$0")/../.."

# Keep the version in step with STELLAR_CLI_VERSION in .github/workflows/ci.yml
version=30.0.1
sha256=48c70074020e09af0a3ebbd2bf62d53c9aec47935e49a112d3cd90fb4e37658f

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -sSfL --retry 3 -o "$tmp/stellar.tar.gz" \
	"https://github.com/stellar/stellar-cli/releases/download/v$version/stellar-cli-$version-x86_64-unknown-linux-gnu.tar.gz"
echo "$sha256  $tmp/stellar.tar.gz" | sha256sum --check --quiet
tar xzf "$tmp/stellar.tar.gz" -C "$tmp" stellar
export PATH="$tmp:$PATH"
stellar --version

bash scripts/ci/gen-clients.sh --deployed
npm ci
for c in guard-oracle issuer-registry credit-market redemption-queue; do
	npm run build --workspace "$c"
done
