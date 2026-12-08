//! The committed seed-v3 corpus, normalized by the adapter for *that*
//! deployment.
//!
//! `seed_v3_events.rs` proves the captured `getEvents` bytes are the events the
//! transactions really emitted. This test proves the next link in the chain: the
//! Script3 adapter turns those bytes into `verified` payloads for the governor
//! that emitted them.
//!
//! The seed-v3 governor is a second deployment of the same `soroban-governor`
//! source as the seeded one, so it is decoded by the same adapter code and a
//! different contract id. Both facts are asserted: the parameterized adapter
//! accepts these events, and the pinned seed-v2 adapter rejects them.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;
use soroban_governance_core::adapter::{GovernorAdapter, RawEvent};
use soroban_governance_core::adapters::script3::{
    Script3Adapter, ADAPTER_NAME, GOVERNOR_CONTRACT_ID,
};
use soroban_governance_core::types::DecodingStatus;
use stellar_xdr::{Limits, ReadXdr, ScVal};

/// The `script3Governor` deployed by the seed-v3 capture at ledger 6091153;
/// the contract table in `tests/fixtures/seed-v3/README.md` records it with the
/// deploy transaction. It is deliberately absent from `deployments.json`, which
/// still lists only the seeded seed-v2 deployment, so this test binds the id
/// explicitly instead of pretending the registry knows it.
const SEED_V3_GOVERNOR: &str = "CAH7DDNS6BH5TI7ENGCXA54ONVQAI3DDF3JYPQLBHEAAVK34VQEQNBSI";

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/seed-v3")
}

fn load_json(path: &Path) -> Value {
    let raw = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{} is not JSON: {e}", path.display()))
}

fn scval(b64: &str) -> ScVal {
    ScVal::from_xdr_base64(b64, Limits::none())
        .unwrap_or_else(|e| panic!("fixture ScVal is not XDR: {e}"))
}

/// One captured event of the seed-v3 governor, as the adapter sees it.
struct Captured {
    ledger: u32,
    tx_hash: String,
    topics: Vec<ScVal>,
    value: ScVal,
}

impl Captured {
    fn raw<'a>(&'a self, contract_id: &'a str) -> RawEvent<'a> {
        RawEvent {
            contract_id,
            ledger: self.ledger,
            tx_hash: &self.tx_hash,
            topics: &self.topics,
            value: &self.value,
        }
    }
}

fn governor_events() -> Vec<Captured> {
    let dir = corpus_dir();
    let index = load_json(&dir.join("index.json"));
    let fixtures = index["fixtures"].as_array().expect("fixtures array");
    let mut out = Vec::new();
    for f in fixtures {
        if f["method"] != "getEvents" {
            continue;
        }
        let file = f["file"].as_str().expect("fixture file");
        let doc = load_json(&dir.join(file));
        let events = doc["response"]["result"]["events"]
            .as_array()
            .unwrap_or_else(|| panic!("{file}: getEvents response has no result.events"));
        for e in events {
            if e["contractId"].as_str() != Some(SEED_V3_GOVERNOR) {
                continue;
            }
            out.push(Captured {
                ledger: u32::try_from(e["ledger"].as_u64().expect("ledger")).expect("ledger fits"),
                tx_hash: e["txHash"].as_str().expect("txHash").to_owned(),
                topics: e["topic"]
                    .as_array()
                    .expect("topic array")
                    .iter()
                    .map(|t| scval(t.as_str().expect("topic string")))
                    .collect(),
                value: scval(e["value"].as_str().expect("value")),
            });
        }
    }
    assert!(
        !out.is_empty(),
        "corpus has no events from {SEED_V3_GOVERNOR}; regenerate the fixture corpus"
    );
    out
}

fn symbol_of(event: &Captured) -> String {
    match event.topics.first() {
        Some(ScVal::Symbol(s)) => s.to_string(),
        other => panic!("first topic is not a symbol: {other:?}"),
    }
}

#[test]
fn captured_governor_events_normalize_verified_for_their_own_contract() {
    let events = governor_events();
    let adapter = Script3Adapter::for_contract(SEED_V3_GOVERNOR);
    assert_eq!(adapter.governor_contract_id(), SEED_V3_GOVERNOR);

    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for event in &events {
        let raw = event.raw(SEED_V3_GOVERNOR);
        let kind = symbol_of(event);
        assert!(
            adapter.matches_event(&raw),
            "adapter did not claim {kind} in {}",
            event.tx_hash
        );
        let normalized = adapter
            .normalize_event(&raw)
            .unwrap_or_else(|e| panic!("{kind} in {} failed: {e}", event.tx_hash));
        assert_eq!(normalized.governor, ADAPTER_NAME);
        assert_eq!(normalized.contract_id, SEED_V3_GOVERNOR);
        assert_eq!(normalized.tx_hash, event.tx_hash);
        assert_eq!(normalized.ledger, event.ledger);
        assert_eq!(
            normalized.decoding,
            DecodingStatus::Verified,
            "{kind} in {} normalized unverified",
            event.tx_hash
        );
        assert!(
            normalized.payload.get("proposal_id").is_some(),
            "{kind} payload has no proposal_id: {}",
            normalized.payload
        );
        *kinds.entry(kind).or_default() += 1;
    }

    // Counts are the corpus, not a narrative: 6 proposals were created and 11
    // votes were cast by this governor before the capture ended.
    assert_eq!(kinds.get("proposal_created").copied().unwrap_or(0), 6);
    assert_eq!(kinds.get("vote_cast").copied().unwrap_or(0), 11);
    assert_eq!(events.len(), 17, "unexpected event total in the corpus");
}

#[test]
fn pinned_adapter_does_not_claim_another_deployment() {
    let events = governor_events();
    let pinned = Script3Adapter::pinned();
    assert_eq!(pinned.governor_contract_id(), GOVERNOR_CONTRACT_ID);
    for event in &events {
        assert!(
            !pinned.matches_event(&event.raw(SEED_V3_GOVERNOR)),
            "the seed-v2 adapter claimed a seed-v3 event in {}",
            event.tx_hash
        );
    }
    // And the parameterized adapter does not claim the seed-v2 governor.
    let seed_v3 = Script3Adapter::for_contract(SEED_V3_GOVERNOR);
    assert!(!seed_v3.matches_event(&events[0].raw(GOVERNOR_CONTRACT_ID)));
}

#[test]
fn vote_payloads_carry_support_and_amount_as_strings() {
    let adapter = Script3Adapter::for_contract(SEED_V3_GOVERNOR);
    let mut checked = 0usize;
    for event in &governor_events() {
        if symbol_of(event) != "vote_cast" {
            continue;
        }
        let normalized = adapter
            .normalize_event(&event.raw(SEED_V3_GOVERNOR))
            .expect("vote_cast normalizes");
        let support = normalized.payload["support"].as_u64().expect("support");
        assert!(support <= 2, "support is 0, 1 or 2, got {support}");
        let amount = normalized.payload["amount"]
            .as_str()
            .expect("amount is a decimal string so i128 survives JSON");
        amount.parse::<i128>().expect("amount parses as i128");
        assert!(
            normalized.payload["voter"]
                .as_str()
                .is_some_and(|v| v.starts_with('G')),
            "voter is a G... address: {}",
            normalized.payload["voter"]
        );
        checked += 1;
    }
    assert_eq!(checked, 11, "expected 11 vote_cast events in the corpus");
}
