# Soroban Governance Parser

<p align="center">
  <b>Decode Soroban governance without trusting a UI.</b><br>
  Raw <code>ScVal</code> events, proposal calldata and dry-run simulation become human-readable, risk-classified JSON.
</p>
<p align="center">
  <a href="https://github.com/Stellar-Governance-Guardians/soroban-governance-parser/actions/workflows/ci.yml"><img src="https://github.com/Stellar-Governance-Guardians/soroban-governance-parser/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT license"></a>
</p>
<p align="center">
  <a href="https://stellar-governance-guardians.github.io/soroban-governance-parser/"><strong>Documentation</strong></a> ·
  <a href="#quick-start"><strong>Quick start</strong></a> ·
  <a href="#verified-evidence-live-stellar-testnet-2026-10-05"><strong>Evidence</strong></a> ·
  <a href="https://github.com/Stellar-Governance-Guardians/soroban-governance-parser/issues"><strong>Issues</strong></a>
</p>

> [!IMPORTANT]
> **Testnet evidence, not a mainnet DAO.** Every claim in this repository is backed by a
> committed raw RPC capture or an offline check; the live tier only reports and never gates a
> merge. Both governor adapters ship: Script3 (capture-verified) and OpenZeppelin (proposal
> state capture-verified, event layouts source-verified). No mainnet deployment is claimed, and
> dry-run output is an estimate, not an execution. Governor-specific decoding lives behind the
> `GovernorAdapter` boundary.

| | |
|---|---|
| What it is | Rust workspace: `ScVal` → human-readable, risk-classified JSON, governor-agnostic and fail-closed |
| Crates | `crates/core` (sans-IO pipeline), `crates/wasm` (bindings), `crates/cli` (`sgp` operator CLI) |
| Cross-repo contract | `schemas/governance-v1.graphql` + `schema-v1.json`, v1 additive-only |
| Supported governors | Script3 (calldata, events, tallies) and OpenZeppelin (calldata, proposal state) — [real deployments and what was verified](docs/supported-governors.md) |
| WASM package | `sgg-parser-wasm-0.1.0-alpha.4.tgz` — GitHub pre-release with a reproducible sha256, not on npm or crates.io |
| Evidence | 96 offline tests, captured testnet proposals 0–5 and OZ `o1`–`o6`, 259 raw RPC fixtures ([evidence table](#verified-evidence-live-stellar-testnet-2026-10-05)) |
| Documentation | <https://stellar-governance-guardians.github.io/soroban-governance-parser/> |
| Suite | [parser](https://github.com/Stellar-Governance-Guardians/soroban-governance-parser) → [indexer](https://github.com/Stellar-Governance-Guardians/governance-event-indexer) → [dashboard](https://github.com/Stellar-Governance-Guardians/delegate-portal-dashboard) |
| License | [MIT](LICENSE) |

## Overview

Rust workspace that decodes raw Soroban `ScVal` governance payloads (events,
proposal calldata, invocations) into human-readable, risk-classified JSON.
Governor-agnostic, fail-closed, zero mock data in production paths.

Part of the Stellar-Governance-Guardians suite:
[parser](https://github.com/Stellar-Governance-Guardians/soroban-governance-parser) →
[indexer](https://github.com/Stellar-Governance-Guardians/governance-event-indexer) →
[dashboard](https://github.com/Stellar-Governance-Guardians/delegate-portal-dashboard).

**Documentation site:**
<https://stellar-governance-guardians.github.io/soroban-governance-parser/> —
architecture, quickstarts, the generated CLI/API/risk-rule references, evidence
and the aggregated limitations. Every generated page is rebuilt in CI and the
build fails on any diff.

**Who it's for:** indexer/dashboard builders, delegate-tooling authors, and
anyone who needs to read Soroban governance without trusting a UI.

**Proven (offline, machine-checked):** the Script3 adapter decodes real captured
proposals 0–5 and reproduces their tallies; the OpenZeppelin adapter reproduces
the captured `proposal_state` reads for `o1`–`o6`; 96 tests pass; a frozen v1
schema; a WASM package published with a reproducible sha256; a dry-run parser
over real `simulateTransaction` captures. Dependency audit and a full-history `gitleaks`
scan are recorded in [`docs/hardening.md`](docs/hardening.md).

**Not proven / not built:** any mainnet DAO; rent estimates; and proposal-action
transaction assembly. OpenZeppelin event payloads have no `getEvents` capture yet,
so their layouts are source-verified while the proposal states are
capture-verified. `sgp simulate` accepts a fully assembled transaction envelope
and labels every result as an estimate. See "Honest limitations".

Phase status: the merged work covers **Phase 1a, Phase 1b (Script3), Phase 2
(WASM package + schema freeze) and Phase 4 (dry-run modeling)**. Seed v2 from
pinned upstream SHAs, the `Script3Adapter`, `RiskContext`, the
vote-power/checkpoint and tally/quorum replicas, the offline differential tests,
the published WASM package, the sans-IO dry-run parser, and the CLI simulation
boundary are done, and the OpenZeppelin adapter now ships for events, proposal
state and calldata. Pending: full proposal-action assembly, a captured
OpenZeppelin event stream, and rent research. Evidence below.

## What it does
- **ScVal → JSON**: total converter over the stellar-xdr 28 type set. Integers
  ≥ 64-bit become decimal strings (no precision loss). Non-representable
  constructs (e.g. non-string map keys) are errors, never coercions.
- **contractspecv0 extraction**: minimal fail-closed WASM custom-section parser
  + XDR spec parser (functions, structs, unions, enums, errors, events).
- **Argument decoding with verified names**: positional `ScVal` args are zipped
  with declared input names from the contract's own spec. Arity mismatch or a
  missing spec ⇒ explicit error / `decoding: "unverified"`, never guesses.
- **Risk classification**: exact-match published rule table
  (`crates/core/src/risk.rs`). Every classification exposes the rule that
  matched. Unknown functions are `unverified`, never silently `low`.
- **`GovernorAdapter` trait**: governor-specific decoding lands behind this
  trait. The **Script3 adapter is implemented**
  (`crates/core/src/adapters/script3.rs`): it identifies the pinned governor's
  events by contract id + symbol + exact topic arity, decodes
  `proposal_created`/`vote_cast`/`proposal_voting_closed`/…, reconstructs
  proposal state and tally from `get_proposal`/`get_proposal_votes`, and decodes
  the five `ProposalAction` variants (unknown variants are preserved, never
  guessed). The **OpenZeppelin adapter is implemented**
  (`crates/core/src/adapters/openzeppelin.rs`): it identifies the pinned
  governor's six event shapes (whose `vote_cast` topics order voter before
  proposal_id), decodes the macro's symbol-keyed **map** data payloads,
  reconstructs `ProposalState` from captured `proposal_state` reads, and
  projects `proposal_created` calldata — the only place this governor carries
  it — into risk-classified `DecodedProposal` calls. Event layouts are verified
  against the pinned upstream source and the governor's own embedded spec;
  proposal states are differentially tested against the committed `o1`–`o6`
  captures. A proposal id is format-checked, not recomputed from calldata.
- **Risk rules are data, not verdicts**: exact-match function-name rules
  (`crates/core/src/risk.rs`, positive + negative test per rule) plus contextual
  rules — `treasury_outflow`, `self_call`, `large_value`, `batched_actions` —
  that evaluate the decoded arguments and emit every fired rule with its
  evidence. No opaque composite score.
- **Power/tally replicas**: pure, IO-free replicas of the pinned Script3
  checkpoint power model (`crates/core/src/checkpoint.rs`) and the tally /
  quorum / outcome rules (`crates/core/src/tally.rs`), differentially tested
  against committed on-chain reads.

## Crates
| crate | purpose | IO |
|---|---|---|
| `crates/core` | sans-IO decode pipeline | none |
| `crates/wasm` | wasm-bindgen bindings for the dashboard | none |
| `crates/cli` (`sgp`) | operator CLI; network code in `src/rpc.rs` | Soroban JSON-RPC |

## Quick start
```bash
cargo build --release -p soroban-governance-cli

# RPC health / retention window
./target/release/sgp health

# Decode any ScVal (base64 XDR)
./target/release/sgp decode-scval AAAADwAAABBwcm9wb3NhbF9jcmVhdGVk
# => "proposal_created"

# Fetch a live contract's WASM and parse its contractspecv0
./target/release/sgp fetch-spec --contract CDJWPKSQ4NA67PKTNJEPI6R2Q3JEDXPX5EDPM3YOSEHBDGBZ5THBTOKE

# Parse a local WASM
./target/release/sgp spec-from-wasm path/to/contract.wasm

# Simulate a fully assembled TransactionEnvelope (estimate only)
./target/release/sgp simulate transaction.xdr --capture simulate-response.json
# Or read the base64 envelope from stdin
cat transaction.xdr | ./target/release/sgp simulate -

# Protocol 29 TTL: instance + code liveUntilLedger (fail closed if missing)
./target/release/sgp ttl --contract CDJWPKSQ4NA67PKTNJEPI6R2Q3JEDXPX5EDPM3YOSEHBDGBZ5THBTOKE
# Nightly-live-tier gate form: exit 1 if fewer than N ledgers remain
./target/release/sgp ttl --contract CDJWPKSQ4NA67PKTNJEPI6R2Q3JEDXPX5EDPM3YOSEHBDGBZ5THBTOKE --min-remaining 50000
```

### Development checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
```

CI also checks claims, schema compatibility, pinned artifacts, documentation,
and secret leakage. Network-dependent evidence is kept separate from the
deterministic pull-request checks.

## WASM package

The parser exposes its decode / risk / tally surface through `wasm-bindgen` for
both the `nodejs` and `web` targets, packaged in one archive for the dashboard.

| | |
|---|---|
| release | GitHub **pre-release** `v0.1.0-alpha.4` (not on npm or crates.io) |
| asset | `sgg-parser-wasm-0.1.0-alpha.4.tgz` |
| sha256 | `1b6aaf62e14085586b1980bb0a22ddb850dc23ab46160eb7622cea6123c414c0` |
| lock | [`releases/parser-wasm.lock.json`](releases/parser-wasm.lock.json) |

Rebuild it deterministically (sorted tar entries, zeroed mtimes, `gzip -n`), so
the sha256 is stable:

```bash
scripts/wasm/package-release.sh 0.1.0-alpha.4
sha256sum sgg-parser-wasm-0.1.0-alpha.4.tgz   # must equal the lock file
```

`scripts/check-wasm-release.py` (a PR-gate claim) checks that the README's
sha256 and asset name match the committed lock file, offline. Sibling repos pin
this lock file per the interface contract.

## Schemas (v1, frozen)

`schemas/governance-v1.graphql` (GraphQL SDL) and `schemas/schema-v1.json`
(JSON Schema) are the cross-repo contract. v1 is **additive-only**: see
[`schemas/CHANGELOG.md`](schemas/CHANGELOG.md), enforced by
`scripts/check-schema-additive.py` against the committed baseline
`schemas/governance-v1.baseline.graphql` (a PR-gate claim). Sibling repos pin
the SDL together with `releases/parser-wasm.lock.json`.

## Verified evidence (live Stellar testnet, 2026-10-05)
All items below are machine-checked by `scripts/check-claims.sh` (see
`claims.json`) and reproducible via `scripts/prove-phase1.sh`
(output: `tests/fixtures/phase1-proof.json`, provenance:
`tests/fixtures/README.md`).

| fact | evidence |
|---|---|
| SDF public testnet RPC retention window = 120,960 ledgers | `sgp health` vs deployments.json; getHealth capture in fixtures |
| contractspecv0 parse works on a real deployed contract | fixture governor `CDJWPKSQ4NA67PKTNJEPI6R2Q3JEDXPX5EDPM3YOSEHBDGBZ5THBTOKE` (deploy tx `a37b875d…`, ledger 5035901); spec functions `propose/vote/get_proposal` parsed from live WASM |
| real governance events decode correctly | `proposal_created` tx `34dd7cef…` ledger 5035906, `vote_cast` tx `ddef3540…` ledger 5035908 — topics/values decoded to `("Fund parser audit", u128 1000000)` and `(1, u128 1000000)` |
| fail-closed on non-WASM contracts | `sgp fetch-spec` on the testnet SAC contract exits non-zero with "contract is not WASM-backed … no contractspecv0 available" |
| 96 tests pass (unit + differential + proptest + dry-run); clippy pedantic `-D warnings` clean | `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` |
| the Script3 adapter reproduces real chain state | differential tests decode committed `simulateTransaction` captures for proposals 0–5 (`get_proposal`, `get_proposal_votes`, `get_past_votes`, `get_past_total_supply`) and assert equality; `crates/core/tests/differential.rs` |
| real upstream governors live on testnet | seed v2 deployed pinned Script3 + OpenZeppelin governors and captured 259 raw RPC fixtures (ledgers 5083606–5086043); `docs/seed-v2.md`, `tests/fixtures/seed-v2/` |
| OpenZeppelin proposal states reproduce captured reads | committed `proposal_state` captures covering all six `o1`–`o6` proposals decode to the exact state recorded on chain (`o1`/`o3`/`o5` Active, `o2`/`o4`/`o6` Defeated); the deployed governor's embedded spec declares every event the adapter matches except the spec-shaken `proposal_queued`; `crates/core/tests/openzeppelin_differential.rs` |
| dry-run models real `simulateTransaction` responses | `crates/core/src/simulate.rs` + `crates/core/tests/simulate.rs` parse committed captures: `estimate:true`, `simulated_at_ledger`, `min_resource_fee_stroops`; `cost` was never observed so `cpu_instructions`/`memory_bytes` are `null` |
| stellar-xdr pinned 28.0.1 | `Cargo.lock` |

## Honest limitations
- **OpenZeppelin events are source-verified, not capture-verified.** The corpus
  has no `getEvents` capture for the OZ governor, so its map-form payload
  layouts are transcribed from the pinned upstream source and checked against
  the embedded spec; the `proposal_state` reads are differentially tested.
  Governor attribution for any contract that is not one of the two pinned
  governors stays `unverified` — by design. OZ proposal ids are format-checked,
  not re-derived from a proposal-id hash.
- **Differential coverage is proposals 0–5 (Script3) and `proposal_state` for
  `o1`–`o6` (OpenZeppelin)**, from a single seeded deployment of each governor
  — not other deployments, not mainnet DAOs. The corpus contains no `Against`
  votes, and OZ proposals `o2`/`o4`/`o6` carry no votes.
- Event shapes in `docs/adapters/` were originally read from upstream source
  rather than observed on live deployments. **That changed with seed v2**: the
  pinned upstream Script3 and OpenZeppelin governors are now deployed on live
  testnet and their real proposals, votes and delegations are captured as raw
  RPC fixtures under `tests/fixtures/seed-v2/`. See
  [`docs/seed-v2.md`](docs/seed-v2.md). These are testnet deployments of the
  pinned upstream commits, **not** mainnet DAOs — no mainnet deployment of
  either governor is claimed.
- The public testnet RPC times out on wide `getEvents` ranges (>~1000 ledgers);
  consumers must page in small windows. Retention is ~7 days — historical
  backfill (Galexie/Hubble) is an indexer-phase concern.
- **Dry-run is an estimate, not proposal execution.** `sgp simulate` accepts a
  fully assembled transaction envelope and reads the fields observed in
  committed `simulateTransaction` captures. It does not guess proposal action
  assembly, and rent is not modeled ([`docs/dry-run.md`](docs/dry-run.md)).
- Vote-weight decay: **not implemented here.** A source reading of both pinned
  governors — Script3 `contracts/votes/src/checkpoints.rs`
  (`get_past_votes`) and OpenZeppelin
  `packages/governance/src/votes/storage.rs` (`get_votes_at_checkpoint`), at the
  SHAs pinned in `scripts/upstream/upstream.lock.json` — found no time-decay
  term: power is a stored checkpoint read. This is a **source reading, not a
  live-verified claim** (reproduce with `scripts/upstream/fetch-references.sh`
  plus a full-text search), so no decay is modeled.
- The fixture deployer key is a throwaway testnet key; its secret is not in
  this repo. The fixture contract holds no value and is not a governor.

## Testnet contracts can vanish; the fixtures are the evidence

The contract ids in `deployments.json` were real on public testnet on the date
recorded next to each entry. **Testnet is periodically reset and contracts have a
TTL, so those ids can stop resolving at any time without warning.** A reset
typically leaves the ids *addressable but empty*, because a contract id is
derived from the deploy salt rather than the ledger history.

That is exactly why every claim in this repo is backed by a **committed raw RPC
response** under `tests/fixtures/`, not by a live query:

- Offline tests, claims and the parser must keep working with the network
  disabled. They read the fixtures, never testnet.
- `deployments.json` is not trusted on its own:
  `scripts/check-deployments.py` re-derives every registered entry from the
  committed fixtures and the pinned `upstream.lock.json`, and runs in the PR
  gate.
- The nightly live tier only *reports* on TTL; it never blocks a merge.

If a registered contract has expired or a reset has wiped it, re-seed rather than
hand-editing the registry:

```bash
scripts/upstream/fetch-references.sh          # pinned upstream SHAs into references/
scripts/upstream/build-upstream.sh            # rebuild + verify pinned wasm hashes
cd scripts/seed-v2 && npm ci
node deploy.js && node seed.js && node settle.js
node snapshot-power.js                    # power-at-snapshot reads (N3 evidence)
node capture-fixtures.js                      # refresh committed fixtures + index.json
node verify.js                                # offline integrity of recorded hashes
python3 ../../scripts/check-deployments.py    # registry must match the new fixtures
```

If the contracts are merely **expired but still present**, extend their TTL
instead of re-deploying — this is idempotent and skips healthy entries:

```bash
bash scripts/ttl/extend-seed-contracts.sh      # reads ids from .seed/state.json
```

**TTL extension is not run in CI.** It needs a funded signer, so it only runs on
the self-hosted soak runner that carries the gitignored `.seed/` working area
(where the keys live). Hosted CI, including the nightly live tier, only *reads*
TTL over public RPC — reading TTL needs no secrets at all. That split is
deliberate: CI can never acquire the authority to sign.

## Codespaces / dev container

Open in Codespaces: <https://codespaces.new/Stellar-Governance-Guardians/soroban-governance-parser>

`.devcontainer/` provisions Rust 1.96 (per `rust-toolchain.toml`) with both wasm
targets, Node 24, Docker-in-Docker and the GitHub CLI, and
`.devcontainer/post-create.sh` adds `wasm-pack`, `gitleaks` and `stellar-cli`.

- **Secrets never live in the repo.** Funded testnet keys for the seed-v2
  workflow and any DB URLs come only from Codespaces secrets / env vars.
  `.seed/` and `.env*` are gitignored.
- Run `gitleaks detect --source .` before every push.
- Codespaces sleep when idle, so do **not** run anything that must stay up
  (the seed-v2 soak/activity loop) inside one; host it on a VPS instead.

## Layout
```
crates/core      sans-IO decode pipeline (ScVal, WASM, spec, risk, adapters)
crates/wasm      wasm-bindgen surface
crates/cli       sgp binary + RPC client (only IO layer)
schemas/         cross-repo source of truth (schema-v1.json, governance-v1.graphql)
docs/adapters/   per-governor research + source-to-behavior mapping
                 (Script3 and OpenZeppelin implemented)
scripts/         prove-phase1.sh, check-claims.sh, check-proof.py, check-deployments.py,
                 list-registered-contracts.sh, seed-testnet/ (fixture governor),
                 ttl/extend-fixture-ttl.sh (idempotent TTL extension)
tests/fixtures/  live-captured testnet data + provenance README
claims.json      machine-checkable claims ledger (charter rule 8)
deployments.json deployment registry (real tx hashes and ledgers only)
```

## 🤝 Community & maintainers

Join the discussion and get support:

- **Telegram**: [t.me/+OmwD30ukO0wzZWU0](https://t.me/+OmwD30ukO0wzZWU0)
- **Discord**: [discord.gg/UPbr5FFjX](https://discord.gg/UPbr5FFjX)
- **Issues and task work**: [soroban-governance-parser issues](https://github.com/Stellar-Governance-Guardians/soroban-governance-parser/issues)
- **Documentation hub**: <https://stellar-governance-guardians.github.io/soroban-governance-parser/>
- **The other repositories**: [governance-event-indexer](https://github.com/Stellar-Governance-Guardians/governance-event-indexer)
  (indexing and GraphQL) and [delegate-portal-dashboard](https://github.com/Stellar-Governance-Guardians/delegate-portal-dashboard)
  (read-only dashboard)

| Maintainer | Role | Scope |
|---|---|---|
| [ojuotimi932](https://github.com/ojuotimi932) | Project maintainer | Project direction and maintainer contact; code ownership remains via [CODEOWNERS](.github/CODEOWNERS) |

The repository is maintained in the `Stellar-Governance-Guardians` organization;
`ojuotimi932` is the named maintainer contact for this project.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. Keep
changes scoped, add or update tests for behavior changes, and update the claims
ledger when a README or documentation claim changes. Security reports belong in
[SECURITY.md](SECURITY.md), not in a public issue.

## Contributors

[![Contributors](https://contrib.rocks/image?repo=Stellar-Governance-Guardians/soroban-governance-parser)](https://github.com/Stellar-Governance-Guardians/soroban-governance-parser/graphs/contributors)

## Development
```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
scripts/check-claims.sh     # all claims; OFFLINE=1 (PR gate) or ONLINE_ONLY=1 (live tier)
scripts/check-proof.py      # verify the recorded proof supports the evidence table
scripts/prove-phase1.sh     # live testnet proof (needs network)
```
Rust toolchain: pinned via `rust-toolchain.toml`. Contract fixture builds with
`stellar contract build` (wasm32v1-none — soroban-sdk 28 rejects
wasm32-unknown-unknown on Rust ≥ 1.82).

## License
MIT — see [LICENSE](LICENSE).
