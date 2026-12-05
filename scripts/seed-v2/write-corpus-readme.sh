#!/usr/bin/env bash
# write-corpus-readme.sh — generate tests/fixtures/<corpus>/README.md from the
# provenance manifest of the run that just finished.
#
# Every number in the README is read from index.json / events-verification.json
# / .seed/events-summary.json, so the document cannot drift from the capture it
# describes. Fails closed if any input is missing.
set -euo pipefail
cd "$(dirname "$0")/../.."

CORPUS="${SGP_FIXTURES_SUBDIR:-seed-v3}"
DIR="tests/fixtures/${CORPUS}"

for f in "$DIR/index.json" "$DIR/events-verification.json" .seed/events-summary.json; do
  if [ ! -s "$f" ]; then
    echo "FAIL: missing $f — run capture-fixtures.js and verify-events.js first" >&2
    exit 1
  fi
done

CORPUS="$CORPUS" DIR="$DIR" GITHUB_RUN_ID="${GITHUB_RUN_ID:-local}" node - <<'NODE'
const fs = require('node:fs');
const dir = process.env.DIR;
const index = JSON.parse(fs.readFileSync(`${dir}/index.json`, 'utf8'));
const verify = JSON.parse(fs.readFileSync(`${dir}/events-verification.json`, 'utf8'));
const summary = JSON.parse(fs.readFileSync('.seed/events-summary.json', 'utf8'));

const byMethod = {};
for (const f of index.fixtures) byMethod[f.method] = (byMethod[f.method] ?? 0) + 1;
const eventEntries = index.fixtures.filter((f) => f.method === 'getEvents');
const eventCount = eventEntries.reduce((n, f) => n + (f.eventCount ?? 0), 0);
const txEntries = index.fixtures.filter((f) => f.method === 'getTransaction');
const success = txEntries.filter((f) => f.status === 'SUCCESS').length;
const failed = txEntries.filter((f) => f.status === 'FAILED');

const rows = Object.entries(summary.contracts)
  .map(([name, c]) => `| \`${name}\` | \`${c.contractId}\` | ${c.deployedAtLedger} | ${c.events} |`)
  .join('\n');

const readme = `# tests/fixtures/${process.env.CORPUS} — provenance ledger (seed ${process.env.CORPUS.replace('seed-', '')})

Every \`rpc/*.json\` file here is a **verbatim raw Soroban RPC response** captured
from live Stellar testnet, written by \`scripts/seed-v2/capture-fixtures.js\` from
\`.seed/capture/\` (gitignored) without modification. No file is hand-written or
edited. This corpus exists because the RPC only serves events from the last
120,960 ledgers: once a capture is committed it remains decodable forever.

Capture run: \`${process.env.GITHUB_RUN_ID}\` (GitHub Actions, \`seed-capture\` workflow)
Generated at (UTC): ${index.generatedAtUtc}
RPC: \`${summary.rpcUrl}\`
Ledger window at capture time: oldest served ${summary.oldestLedger}, latest ${summary.latestLedger}
Scan window: ${summary.windowLedgers} ledgers per request

## What is here

| method | files |
|---|---|
${Object.entries(byMethod)
  .sort()
  .map(([m, n]) => `| \`${m}\` | ${n} |`)
  .join('\n')}

- \`getEvents\`: ${eventEntries.length} requests, ${eventCount} governance events across the seeded contracts (${summary.totals.requests} RPC requests in total).
- \`getTransaction\`: ${txEntries.length} captures, ${success} SUCCESS${failed.length ? `, ${failed.length} documented FAILED` : ''}.
- \`simulateTransaction\`: on-chain reads used as differential evidence (proposal state, tallies, voting power).
- \`index.json\`: provenance for every response (method, note, capture time, and derived txHash/status/ledger/event count).
- \`events-verification.json\`: **derived** report (not a raw response) from \`verify-events.js\`: ${verify.checks.total} checks, ${verify.checks.failed} failures, ${verify.counts.events} events over ${verify.counts.distinctTransactions} transactions.

| contract | id | deployed at ledger | events served |
|---|---|---|---|
${rows}

## How the corpus was produced

\`.github/workflows/seed-capture.yml\` runs, on a fresh GitHub runner:

\`\`\`bash
python3 scripts/check-wasm-fixtures.py          # committed wasm == upstream.lock.json
cd scripts/seed-v2 && npm ci
node deploy.js                                  # deploy SHA-pinned upstream governors
node seed.js                                    # mint, delegate, propose, vote (real txs)
node capture-events.js                          # verbatim getEvents, <=1000-ledger windows
node capture-fixtures.js                        # curate into tests/fixtures/${process.env.CORPUS}
node verify-events.js                           # cross-check events vs transaction captures
\`\`\`

Keys are generated inside the job and funded from the public testnet friendbot.
They are never printed, stored in the repository, or reused; \`.seed/\` is
gitignored. No repository secret is involved, so this is reproducible by anyone.

## Verification

\`verify-events.js\` asserts, on the captured values:

- every served event has \`inSuccessfulContractCall=true\`;
- every event's transaction has a committed \`getTransaction\` capture, with status \`SUCCESS\` and the same ledger;
- every seeded proposal and vote transaction appears in \`getEvents\`;
- every support path (for / against / abstain) is present;
- both governors (Script3 and OpenZeppelin) appear.

The byte-level check — decoding every governance event out of the transaction
meta with \`stellar_xdr\` and comparing topics/value with the \`getEvents\` bytes —
runs offline in \`crates/core/tests/seed_v3_events.rs\` as part of \`cargo test\`.

## Honest limitations

- Testnet only. These contracts are throwaway; they will expire, and their
  events will leave the RPC retention window. The committed responses are the
  record.
- Votes are cast immediately after creation inside the vote window; proposals
  are not settled, so no \`Executed\`/\`Defeated\` terminal state is captured.
- Snapshot voting power uses the governor's own recorded ledger, captured as a
  read-only simulation; it is not a governance action.
`;

fs.writeFileSync(`${dir}/README.md`, readme);
console.log(`wrote ${dir}/README.md`);
NODE
