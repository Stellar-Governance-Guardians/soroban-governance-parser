// verify-events.js — cross-check a fresh getEvents capture against the
// transaction captures from the same run, and assert the corpus is big enough
// to be evidence.
//
// This is the semantic half of the Q2 check. The byte-level half (decode every
// governance event out of the transaction meta with `stellar_xdr`, a different
// XDR implementation than the parser's, and compare it with the getEvents
// topics/value) is the Rust test `crates/core/tests/seed_v3_events.rs`; this
// script proves the two sources describe the same transactions while the run is
// still in memory.
//
// Every assertion below is on a value read from a capture. If a value is
// missing the script exits 1; it never prints PASS without checking.
//
// Usage: node verify-events.js
import { readFileSync, existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { CAPTURE_DIR, FIXTURES_DIR } from './lib/config.js';
import { loadState } from './lib/state.js';
import { SUPPORT } from './lib/proposals.js';

const MIN = {
  // Q2 floor: at least six proposals and five funded delegates in the corpus.
  proposals: Number(process.env.SGP_MIN_PROPOSALS ?? 6),
  delegates: Number(process.env.SGP_MIN_DELEGATES ?? 5),
};

function readCaptures() {
  const indexPath = join(CAPTURE_DIR, 'index.jsonl');
  if (!existsSync(indexPath)) throw new Error(`no capture index at ${indexPath}`);
  const entries = readFileSync(indexPath, 'utf8')
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => JSON.parse(l));

  const getEvents = [];
  const txByHash = new Map();
  for (const entry of entries) {
    const path = join(CAPTURE_DIR, entry.file);
    if (!existsSync(path)) continue;
    const payload = JSON.parse(readFileSync(path, 'utf8'));
    const method = String(entry.method).replace(/-\d+$/, '');
    if (method === 'getEvents') getEvents.push({ entry, payload });
    if (method === 'getTransaction') {
      const r = payload.response?.result;
      if (r?.txHash) txByHash.set(r.txHash, { status: r.status, ledger: r.ledger });
    }
  }
  if (getEvents.length === 0) throw new Error('no getEvents captures in this run');
  return { getEvents, txByHash };
}

function main() {
  const state = loadState();
  if (!state) throw new Error('no .seed/state.json');
  const { getEvents, txByHash } = readCaptures();

  const failures = [];
  let checksRun = 0;
  const check = (ok, message) => {
    checksRun += 1;
    if (!ok) failures.push(message);
  };

  const events = [];
  const eventRequests = [];
  for (const { entry, payload } of getEvents) {
    const res = payload.response?.result;
    eventRequests.push({
      request: payload.request?.params ?? null,
      capturedAtUtc: payload.capturedAtUtc ?? null,
      latestLedger: res?.latestLedger ?? null,
      events: Array.isArray(res?.events) ? res.events.length : null,
    });
    check(Array.isArray(res?.events), `${entry.file}: getEvents response has no result.events array`);
    if (Array.isArray(res?.events)) {
      for (const ev of res.events) events.push({ ...ev, captureFile: entry.file });
    }
  }
  check(events.length > 0, 'getEvents returned zero events across every capture');

  // 1. No served event may be marked as coming from a failed contract call.
  //    Soroban RPC omits `inSuccessfulContractCall` when it is true (observed
  //    2026-12-05 on testnet), so the check is on an explicit false; the report
  //    records how many events carried the field at all.
  const explicitlyFailed = events.filter((e) => e.inSuccessfulContractCall === false);
  const flaggedEvents = events.filter((e) => e.inSuccessfulContractCall === true);
  check(
    explicitlyFailed.length === 0,
    `${explicitlyFailed.length} events are marked inSuccessfulContractCall=false (ids: ${explicitlyFailed
      .slice(0, 3)
      .map((e) => e.id)
      .join(', ')})`,
  );

  // 2. Every event's transaction must be captured, SUCCESS, and at the same ledger.
  const missingTx = [];
  const ledgerMismatch = [];
  const notSuccess = [];
  for (const e of events) {
    const tx = txByHash.get(e.txHash);
    if (!tx) {
      missingTx.push(e.txHash);
      continue;
    }
    if (tx.status !== 'SUCCESS') notSuccess.push(`${e.txHash}=${tx.status}`);
    if (Number(tx.ledger) !== Number(e.ledger)) {
      ledgerMismatch.push(`${e.txHash}: event ${e.ledger} != tx ${tx.ledger}`);
    }
  }
  check(missingTx.length === 0, `${missingTx.length} event tx hashes have no committed getTransaction capture`);
  check(notSuccess.length === 0, `events reference non-SUCCESS transactions: ${notSuccess.slice(0, 3).join(', ')}`);
  check(ledgerMismatch.length === 0, `event ledger disagrees with transaction ledger: ${ledgerMismatch.slice(0, 3).join('; ')}`);

  // 3. The corpus must contain the seeded activity, and the seeded activity must
  //    be visible in getEvents (same tx hashes), for both governor flavors.
  const governorId = state.contracts?.script3Governor?.contractId;
  const ozGovernorId = state.contracts?.ozGovernor?.contractId;
  check(typeof governorId === 'string' && governorId.length > 0, 'state has no script3Governor contract id');
  check(typeof ozGovernorId === 'string' && ozGovernorId.length > 0, 'state has no ozGovernor contract id');

  const txHashes = new Set(events.map((e) => e.txHash));
  const script3 = state.script3?.proposals ?? {};
  const oz = state.oz?.proposals ?? {};
  const proposalRecs = [...Object.entries(script3), ...Object.entries(oz)].filter(([, rec]) => rec?.createTxHash);
  const voteRecs = [...Object.values(script3), ...Object.values(oz)].flatMap((rec) =>
    (rec?.votes ?? []).filter((v) => v?.txHash),
  );

  check(
    proposalRecs.length >= MIN.proposals,
    `only ${proposalRecs.length} proposals seeded (minimum ${MIN.proposals})`,
  );
  check(
    voteRecs.length >= 6,
    `only ${voteRecs.length} votes seeded (expected at least 6 for the three support paths)`,
  );
  check(
    (state.identities ? Object.keys(state.identities).length : 0) >= MIN.delegates,
    `only ${Object.keys(state.identities ?? {}).length} identities seeded (minimum ${MIN.delegates} including the deployer)`,
  );

  const missingCreate = proposalRecs.filter(([, rec]) => !txHashes.has(rec.createTxHash));
  check(
    missingCreate.length === 0,
    `proposal creation txs missing from getEvents: ${missingCreate.map(([k]) => k).join(', ')}`,
  );
  const missingVotes = voteRecs.filter((v) => !txHashes.has(v.txHash));
  check(missingVotes.length === 0, `${missingVotes.length} vote txs missing from getEvents`);

  const supports = new Set(voteRecs.map((v) => v.support));
  for (const [name, value] of Object.entries(SUPPORT)) {
    check(supports.has(value), `no ${name} vote (support=${value}) in the seeded corpus`);
  }

  // 4. Both governors must actually appear in the capture, not just one.
  const byContract = new Map();
  for (const e of events) {
    byContract.set(e.contractId, (byContract.get(e.contractId) ?? 0) + 1);
  }
  check(
    (byContract.get(governorId) ?? 0) > 0,
    `no events captured for the Script3 governor ${governorId}`,
  );
  check((byContract.get(ozGovernorId) ?? 0) > 0, `no events captured for the OpenZeppelin governor ${ozGovernorId}`);

  const report = {
    $comment:
      'DERIVED report, not a raw RPC response: verify-events.js summarizes the getEvents and getTransaction captures of one seed run. Evidence is the capture files; this file is a check result.',
    generatedAtUtc: new Date().toISOString(),
    minimums: MIN,
    counts: {
      getEventsRequests: getEvents.length,
      events: events.length,
      distinctTransactions: txHashes.size,
      proposals: proposalRecs.length,
      votes: voteRecs.length,
      votesBySupport: [...supports].sort(),
      eventsByContract: Object.fromEntries([...byContract.entries()].sort()),
      inSuccessfulContractCall: {
        fieldPresent: flaggedEvents.length,
        fieldOmitted: events.length - flaggedEvents.length,
        explicitFalse: explicitlyFailed.length,
      },
    },
    requests: eventRequests,
    checks: { total: checksRun, failed: failures.length },
    failures,
  };

  mkdirSync(FIXTURES_DIR, { recursive: true });
  const out = join(FIXTURES_DIR, 'events-verification.json');
  writeFileSync(out, `${JSON.stringify(report, null, 2)}\n`);

  if (failures.length > 0) {
    console.error(`VERIFY EVENTS FAILED (${failures.length}):`);
    for (const f of failures) console.error(`  - ${f}`);
    process.exit(1);
  }
  console.log(
    `VERIFY EVENTS OK: ${events.length} events across ${txHashes.size} transactions, ` +
      `${proposalRecs.length} proposals, ${voteRecs.length} votes, supports ${[...supports].sort().join(',')}`,
  );
  console.log(`wrote ${out}`);
}

main();
