# Supported governors and real deployments

Status as of **2026-12-05**. Every row below was checked against a primary
source (the upstream repository, the project's own app config, or Soroban RPC),
and the negative results are recorded too — a "no events" answer is only useful
if it says when and where it was asked.

## Adapters in this repository

| governor | decoder status | evidence |
|---|---|---|
| Script3 `soroban-governor` @ `a2ac6de` | proposal calldata, events, tallies, voting power | committed testnet captures of proposals 0–5 (`tests/fixtures/seed-v2/`), offline differential tests |
| OpenZeppelin `stellar-contracts` governor @ `b40c5ea` | proposal calldata, proposal state | committed testnet captures of `o1`–`o6` proposal states; event layouts are source-verified only |

Both adapters are pinned to an upstream commit and built byte-reproducibly; the
hashes live in `scripts/upstream/upstream.lock.json` and are verified by
`scripts/check-wasm-fixtures.py` in CI.

## Deployments found in research

### Script3 governor

Script3 announced the governor on mainnet on 2024-04-29
(<https://x.com/script3official/status/1785027789319463327>), and the project app
runs at <https://mainnet.governance.script3.io/> and
<https://testnet.governance.script3.io/>. The upstream repository has an
independent audit by OtterSec (June 2024,
<https://github.com/script3/soroban-governor/tree/main/audits>).

| network | DAO | governor contract | source | activity seen inside the RPC retention window on 2026-12-05 |
|---|---|---|---|---|
| mainnet | YieldBlox DAO | `CANSYFVMIP7JVYEZQ463Y2I2VLEVNLDJJ4QNZTDBGLOOGKURPTW4A6FQ` | the app's JS config; <https://stellar.expert/explorer/public/contract/CAZ2U7Z2LS3N72NKMOR34HOV4WFDCMA2TPWD3KU4EA2VKZARFPMLF3LI> | none |
| testnet | Testnet XLM Governor | `CCHDCD6EPFGNAFJ5DLTFDXU3XWMMYSARLCYCIYKU5CRCLW4PGRXUFKYM` (votes: `CD7LHB2EGPVWUFL25UP5YAY4YXV2E7UKWVOYT7JGJLQ5MHA4XEPOXU2P`) | <https://testnet.governance.script3.io/> app config, 2026-12-05 | none |
| testnet | Stellar Community Fund | `CB6US2KORH55PWF7E6IVW5ZLQYNOPER6GOQDO3QIBSGIG4UFFNAEUBGY` (votes: `CBKHMG7U36ROCBIYB3XAW7Q26QOUJTNMNRB2VJ7AA7PHUHHPJRLSNE2D`) | <https://testnet.governance.script3.io/> app config, 2026-12-05 | none |

What "none" means, exactly: a `getEvents` call with `startLedger` set to the
RPC's advertised `oldestLedger` and a contract filter for the governor address
returned zero events. Soroban RPC serves ~120,960 ledgers (about seven days) of
events, so older activity is not observable through that API at all.

The YieldBlox governor does have recent observable activity outside that window:
stellar.expert shows a `vote` on proposal 52 at 2026-11-10 17:38 UTC, about 25
days before this check. That is why the repository keeps committed captures
instead of querying live: a governance decision older than a week is already
gone from the RPC.

### OpenZeppelin governor

The module is documented and audited
(<https://docs.openzeppelin.com/stellar-contracts/governance/governor>,
<https://www.openzeppelin.com/news/stellar-contracts-rc-v0.7.0-audit>), and it is
the second adapter here. **No public deployment with real proposals was
verified**, on mainnet or testnet. The evidence in this repository comes from
our own testnet deployment of the pinned upstream artifact, which is why it is
labelled as a seeded capture and never as "live DAO data".

## What this means for the product

- Neither adapter can be demonstrated against a live public DAO *today*: nothing
  public has governance events inside the retention window at the time of
  checking.
- Re-checking takes one RPC call per contract, and the capture workflow
  (`.github/workflows/seed-capture.yml`) produces a current, verified corpus on
  demand rather than waiting for someone else's DAO to vote.
- If a public governor does vote, the indexer's follow mode ingests from the
  retention floor onward and labels those rows `source=live`; nothing in this
  repository hard-codes a "live" claim that has not been observed.

## Reproduce the negative result

```bash
RPC=https://mainnet.sorobanrpc.com
START=$(curl -s -X POST "$RPC" -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"getHealth","params":{}}' \
  | jq -r '.result.oldestLedger')
curl -s -X POST "$RPC" -H 'content-type: application/json' -d "{
  \"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getEvents\",\"params\":{
    \"startLedger\":$START,
    \"filters\":[{\"type\":\"contract\",\"contractIds\":[\"CANSYFVMIP7JVYEZQ463Y2I2VLEVNLDJJ4QNZTDBGLOOGKURPTW4A6FQ\"]}],
    \"pagination\":{\"limit\":10}}}" | jq '.result.events | length'
```

Expect `0` while yieldblox has not voted in the last ~7 days; a non-zero answer
means there is fresh activity worth capturing.
