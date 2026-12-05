// capture-events.js — capture verbatim `getEvents` responses for the seeded
// contracts, immediately after the seed run so the events are inside the RPC
// retention window.
//
// Why this exists: the seed-v2 corpus has no `getEvents` capture (only
// getTransaction / simulateTransaction / getHealth), so nothing proves that the
// parser's decoded events agree with what the RPC actually returned. This
// script fills that gap for a fresh run. Every response goes through
// `rpcRaw`, which writes the raw JSON-RPC answer to `.seed/capture/` and
// appends its provenance line to `.seed/capture/index.jsonl`; nothing is edited
// between the wire and the file.
//
// The scan is bounded per request: `startLedger` advances in windows of
// SGP_EVENT_WINDOW ledgers (default 1000), events are deduplicated by id across
// windows, and pagination stops when the RPC returns no cursor progress. Any
// RPC error, missing field or empty capture fails the run loudly.
//
// Usage: node capture-events.js
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { loadState } from './lib/state.js';
import { rpcRaw, health } from './lib/rpc.js';
import { SEED_DIR } from './lib/config.js';

const WINDOW = Number(process.env.SGP_EVENT_WINDOW ?? 1000);
const PAGE_LIMIT = 200;
const MAX_PAGES_PER_WINDOW = 50;

if (!Number.isSafeInteger(WINDOW) || WINDOW < 1 || WINDOW > 10000) {
  throw new Error(`SGP_EVENT_WINDOW must be an integer in 1..10000, got ${process.env.SGP_EVENT_WINDOW}`);
}

function contracts(state) {
  const out = [];
  for (const [name, rec] of Object.entries(state.contracts ?? {})) {
    if (!rec?.contractId) throw new Error(`contract ${name} has no contractId — run deploy.js first (fail closed)`);
    const deployedAtLedger = Number(rec.deployedAtLedger);
    if (!Number.isSafeInteger(deployedAtLedger) || deployedAtLedger < 1) {
      throw new Error(`contract ${name} has no numeric deployedAtLedger (fail closed)`);
    }
    out.push({ name, contractId: rec.contractId, deployedAtLedger });
  }
  if (out.length === 0) throw new Error('state.contracts is empty — run deploy.js first');
  return out;
}

/**
 * One contract, window by window. Returns every distinct event the RPC served,
 * plus the number of requests made (so the summary records scan breadth).
 */
async function captureContractEvents({ name, contractId, deployedAtLedger }, latest) {
  const seen = new Map();
  let requests = 0;
  let start = deployedAtLedger;
  while (start <= latest) {
    const windowEnd = Math.min(start + WINDOW - 1, latest);
    let cursor = null;
    let pages = 0;
    for (;;) {
      const pagination = cursor ? { limit: PAGE_LIMIT, cursor } : { limit: PAGE_LIMIT };
      const params = cursor
        ? { filters: [{ type: 'contract', contractIds: [contractId] }], pagination }
        : {
            startLedger: start,
            filters: [{ type: 'contract', contractIds: [contractId] }],
            pagination,
          };
      const note = `events-${name}-${start}-p${pages + 1}`;
      const res = await rpcRaw('getEvents', params, { note });
      requests += 1;
      if (res.error) {
        throw new Error(`getEvents(${name}, window ${start}..${windowEnd}) failed: ${JSON.stringify(res.error)}`);
      }
      const result = res.result;
      if (!result || !Array.isArray(result.events)) {
        throw new Error(`getEvents(${name}, window ${start}) returned no result.events (fail closed)`);
      }
      for (const ev of result.events) {
        if (typeof ev.id !== 'string' || typeof ev.txHash !== 'string' || !Number.isSafeInteger(ev.ledger)) {
          throw new Error(`getEvents(${name}) returned a malformed event: ${JSON.stringify(ev).slice(0, 200)}`);
        }
        if (ev.ledger > windowEnd) continue; // next window owns it
        seen.set(ev.id, ev);
      }
      const next = result.cursor;
      pages += 1;
      if (!next || result.events.length === 0 || next === cursor) break;
      if (pages >= MAX_PAGES_PER_WINDOW) {
        throw new Error(`getEvents(${name}, window ${start}) exceeded ${MAX_PAGES_PER_WINDOW} pages (fail closed)`);
      }
      cursor = next;
    }
    console.log(`  ${name}: window ${start}..${windowEnd} -> ${seen.size} distinct events so far (${requests} requests)`);
    start = windowEnd + 1;
  }
  return { events: [...seen.values()], requests };
}

async function main() {
  console.log('== seed v2: capture getEvents ==');
  const state = loadState();
  if (!state) throw new Error('no .seed/state.json — run deploy.js and seed.js first');

  const h = await health('events-health');
  const latest = Number(h.result?.latestLedger);
  if (!Number.isSafeInteger(latest) || latest < 1) {
    throw new Error('getHealth returned no numeric latestLedger (fail closed)');
  }
  const oldest = Number(h.result?.oldestLedger);
  console.log(`  latest ledger ${latest} (oldest served ${oldest})`);

  const summary = {
    $comment:
      'Derived summary of the getEvents scan in this run. The raw responses are the evidence; this file only counts them and is not a fixture.',
    generatedAtUtc: new Date().toISOString(),
    rpcUrl: 'https://soroban-testnet.stellar.org',
    latestLedger: latest,
    oldestLedger: Number.isSafeInteger(oldest) ? oldest : null,
    windowLedgers: WINDOW,
    contracts: {},
    totals: { events: 0, requests: 0 },
  };

  for (const c of contracts(state)) {
    if (c.deployedAtLedger < oldest) {
      throw new Error(
        `contract ${c.name} deployed at ${c.deployedAtLedger}, older than the RPC retention floor ${oldest}: ` +
          'its events can no longer be served (fail closed rather than capture a partial window)',
      );
    }
    const { events, requests } = await captureContractEvents(c, latest);
    summary.contracts[c.name] = {
      contractId: c.contractId,
      deployedAtLedger: c.deployedAtLedger,
      requests,
      events: events.length,
      txHashes: [...new Set(events.map((e) => e.txHash))].sort(),
    };
    summary.totals.events += events.length;
    summary.totals.requests += requests;
  }

  if (summary.totals.events === 0) {
    throw new Error('getEvents returned zero events for every seeded contract (fail closed: nothing to prove)');
  }

  const out = join(SEED_DIR, 'events-summary.json');
  writeFileSync(out, `${JSON.stringify(summary, null, 2)}\n`);
  console.log(`wrote ${out}: ${summary.totals.events} events from ${summary.totals.requests} requests`);
}

main().catch((e) => {
  console.error(`CAPTURE EVENTS FAILED: ${e.stack ?? e.message}`);
  process.exit(1);
});
