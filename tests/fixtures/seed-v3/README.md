# tests/fixtures/seed-v3 — provenance ledger (seed v3)

Every `rpc/*.json` file here is a **verbatim raw Soroban RPC response** captured
from live Stellar testnet, written by `scripts/seed-v2/capture-fixtures.js` from
`.seed/capture/` (gitignored) without modification. No file is hand-written or
edited. This corpus exists because the RPC only serves events from the last
120,960 ledgers: once a capture is committed it remains decodable forever.

Capture run: `47527667264` (GitHub Actions, `seed-capture` workflow)
Generated at (UTC): 2026-12-05T14:14:11.952Z
RPC: `https://soroban-testnet.stellar.org`
Ledger window at capture time: oldest served 5970321, latest 6091280
Scan window: 1000 ledgers per request

## What is here

| method | files |
|---|---|
| `getEvents` | 11 |
| `getHealth` | 3 |
| `getTransaction` | 68 |
| `simulateTransaction` | 79 |

- `getEvents`: 11 requests, 80 governance events across the seeded contracts (11 RPC requests in total).
- `getTransaction`: 68 captures, 68 SUCCESS.
- `simulateTransaction`: on-chain reads used as differential evidence (proposal state, tallies, voting power).
- `index.json`: provenance for every response (method, note, capture time, and derived txHash/status/ledger/event count).
- `events-verification.json`: **derived** report (not a raw response) from `verify-events.js`: 28 checks, 0 failures, 80 events over 59 transactions.

| contract | id | deployed at ledger | events served |
|---|---|---|---|
| `script3Votes` | `CCBU4V3H7SCRT6BSZTFPWGFN76U7NOGDOKDBTOHXWIMVFRLH2KSSMQ4I` | 6091152 | 20 |
| `script3Governor` | `CAH7DDNS6BH5TI7ENGCXA54ONVQAI3DDF3JYPQLBHEAAVK34VQEQNBSI` | 6091153 | 17 |
| `script3MockSubcall` | `CBHRCVFKD5UG5ZUJLCUVHCRF2XFKWSIAB2YKLSKZGHJQCNTY5WXBJ3CY` | 6091154 | 0 |
| `ozToken` | `CA6XYOYTBBO7RXCYRIEXZYDJBPHSVUWR2ZXZ4OVUHPBSMPXQE5XHSZBM` | 6091155 | 25 |
| `ozGovernor` | `CAGEKEWQV7GW3ARWIQYIZ4GAWY47G7G6AKWU7HZ3X7FJ3UHMTCXABPSO` | 6091156 | 18 |
| `ozUpgradeableV1` | `CB5N6VDOSBVJQWPXJTE226C4ZO7C7NVN6J4PL3L66RONA6BM66GG5X6O` | 6091157 | 0 |
| `ozMockSubcall` | `CAXAKWBWCYVWERFLBODZ75RGWBWVUMCEL2PHGOOVYB6C34C2ED2TJSFB` | 6091158 | 0 |

## How the corpus was produced

`.github/workflows/seed-capture.yml` runs, on a fresh GitHub runner:

```bash
python3 scripts/check-wasm-fixtures.py          # committed wasm == upstream.lock.json
cd scripts/seed-v2 && npm ci
node deploy.js                                  # deploy SHA-pinned upstream governors
node seed.js                                    # mint, delegate, propose, vote (real txs)
node capture-events.js                          # verbatim getEvents, <=1000-ledger windows
node capture-fixtures.js                        # curate into tests/fixtures/seed-v3
node verify-events.js                           # cross-check events vs transaction captures
```

Keys are generated inside the job and funded from the public testnet friendbot.
They are never printed, stored in the repository, or reused; `.seed/` is
gitignored. No repository secret is involved, so this is reproducible by anyone.

## Verification

`verify-events.js` asserts, on the captured values:

- every served event has `inSuccessfulContractCall=true`;
- every event's transaction has a committed `getTransaction` capture, with status `SUCCESS` and the same ledger;
- every seeded proposal and vote transaction appears in `getEvents`;
- every support path (for / against / abstain) is present;
- both governors (Script3 and OpenZeppelin) appear.

The byte-level check — decoding every governance event out of the transaction
meta with `stellar_xdr` and comparing topics/value with the `getEvents` bytes —
runs offline in `crates/core/tests/seed_v3_events.rs` as part of `cargo test`.

## Honest limitations

- Testnet only. These contracts are throwaway; they will expire, and their
  events will leave the RPC retention window. The committed responses are the
  record.
- Votes are cast immediately after creation inside the vote window; proposals
  are not settled, so no `Executed`/`Defeated` terminal state is captured.
- Snapshot voting power uses the governor's own recorded ledger, captured as a
  read-only simulation; it is not a governance action.
