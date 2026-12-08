//! wasm-bindgen surface for the parser core. Thin layer only: all logic and
//! all fail-closed behavior live in `soroban-governance-core`. Errors are
//! surfaced as JS exceptions with explicit messages — never silent defaults.

use soroban_governance_core::adapter::{select_adapter, GovernorAdapter, RawCall, RawEvent};
use soroban_governance_core::adapters::openzeppelin::OpenZeppelinAdapter;
use soroban_governance_core::adapters::script3::Script3Adapter;
use soroban_governance_core::{spec, DecodeError};
use stellar_xdr::{Limits, ReadXdr, ScVal};
use wasm_bindgen::prelude::*;

fn err_to_js(e: &DecodeError) -> JsValue {
    JsValue::from_str(&e.to_string())
}

/// Decode a base64 XDR `ScVal` into a JSON string.
#[wasm_bindgen]
pub fn decode_scval_base64(xdr_base64: &str) -> Result<String, JsValue> {
    let scval = ScVal::from_xdr_base64(xdr_base64, Limits::none())
        .map_err(|e| JsValue::from_str(&format!("input is not valid XDR base64 ScVal: {e}")))?;
    let json = soroban_governance_core::scval::scval_to_json(&scval).map_err(|e| err_to_js(&e))?;
    serde_json::to_string(&json).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Parse the `contractspecv0` custom section of contract WASM bytes into a
/// JSON string describing functions, structs, enums and errors.
#[wasm_bindgen]
pub fn parse_contract_spec(wasm_bytes: &[u8]) -> Result<String, JsValue> {
    let spec = spec::parse_contract_spec(wasm_bytes).map_err(|e| err_to_js(&e))?;
    let json = spec.to_json().map_err(|e| err_to_js(&e))?;
    serde_json::to_string(&json).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Classify a verified function name against the published risk rule table.
#[wasm_bindgen]
pub fn classify_risk(function_name: &str, verified: bool) -> Result<String, JsValue> {
    let c = if verified {
        soroban_governance_core::risk::classify_verified(function_name)
    } else {
        soroban_governance_core::risk::classify_unverified(function_name)
    };
    serde_json::to_string(&c).map_err(|e| JsValue::from_str(&e.to_string()))
}

// --- Script3 adapter surface (N3: adapter decode + risk + tally exported) ------

fn adapter_err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

/// Reconstruct Script3 proposal state from a captured `get_proposal` return
/// value (base64 XDR). Offline and pure; fails closed with a JS exception.
///
/// Returns the `Script3ProposalState` as JSON.
#[wasm_bindgen]
pub fn script3_state_from_chain(
    proposal_id: u32,
    get_proposal_xdr_base64: &str,
) -> Result<String, JsValue> {
    use stellar_xdr::ReadXdr;
    let scval = ScVal::from_xdr_base64(get_proposal_xdr_base64, Limits::none())
        .map_err(|e| JsValue::from_str(&format!("input is not valid XDR base64 ScVal: {e}")))?;
    let adapter = soroban_governance_core::adapters::script3::Script3Adapter::pinned();
    let state = adapter
        .state_from_chain(proposal_id, &scval)
        .map_err(adapter_err)?;
    serde_json::to_string(&state).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Reconstruct an OpenZeppelin proposal state from a captured `proposal_state`
/// return value (base64 XDR). Offline and pure; fails closed on an unknown
/// `ProposalState` discriminant. Returns `OzProposalState` as JSON.
#[wasm_bindgen]
pub fn oz_state_from_chain(
    proposal_id_hex: &str,
    proposal_state_xdr_base64: &str,
) -> Result<String, JsValue> {
    let scval = ScVal::from_xdr_base64(proposal_state_xdr_base64, Limits::none())
        .map_err(|e| JsValue::from_str(&format!("input is not valid XDR base64 ScVal: {e}")))?;
    let adapter = OpenZeppelinAdapter;
    let state = adapter
        .state_from_chain(proposal_id_hex, &scval)
        .map_err(adapter_err)?;
    serde_json::to_string(&state).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Project a normalized OpenZeppelin `proposal_created` payload into the
/// shared `DecodedProposal` shape (calls + published risk rules).
/// `risk_context_json` is a serialized `RiskContext`; pass `{}` for defaults.
#[wasm_bindgen]
pub fn oz_proposal_from_created(
    payload_json: &str,
    risk_context_json: &str,
) -> Result<String, JsValue> {
    let payload: serde_json::Value = serde_json::from_str(payload_json)
        .map_err(|e| JsValue::from_str(&format!("payload_json is not JSON: {e}")))?;
    let context: soroban_governance_core::risk::RiskContext =
        serde_json::from_str(risk_context_json).map_err(|e| {
            JsValue::from_str(&format!("risk_context_json is not a RiskContext: {e}"))
        })?;
    let proposal = OpenZeppelinAdapter
        .proposal_from_created(&payload, &context)
        .map_err(adapter_err)?;
    serde_json::to_string(&proposal).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Reconstruct a Script3 tally from a captured `get_proposal_votes` return
/// value (base64 XDR). Offline and pure.
#[wasm_bindgen]
pub fn script3_tally_from_chain(get_proposal_votes_xdr_base64: &str) -> Result<String, JsValue> {
    use stellar_xdr::ReadXdr;
    let scval = ScVal::from_xdr_base64(get_proposal_votes_xdr_base64, Limits::none())
        .map_err(|e| JsValue::from_str(&format!("input is not valid XDR base64 ScVal: {e}")))?;
    let adapter = soroban_governance_core::adapters::script3::Script3Adapter::pinned();
    let tally = adapter.tally_from_chain(&scval).map_err(adapter_err)?;
    serde_json::to_string(&tally).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Decode a Script3 proposal state into the shared `DecodedProposal` shape
/// (calls + published risk rules). `risk_context_json` is a serialized
/// `RiskContext` (`{governor, treasury_addresses, large_value_threshold}`);
/// pass `{}` for defaults (no contextual rules fire).
#[wasm_bindgen]
pub fn script3_decode_proposal(
    state_json: &str,
    risk_context_json: &str,
) -> Result<String, JsValue> {
    let state: soroban_governance_core::adapters::script3::Script3ProposalState =
        serde_json::from_str(state_json).map_err(|e| {
            JsValue::from_str(&format!("state_json is not a Script3ProposalState: {e}"))
        })?;
    let context: soroban_governance_core::risk::RiskContext =
        serde_json::from_str(risk_context_json).map_err(|e| {
            JsValue::from_str(&format!("risk_context_json is not a RiskContext: {e}"))
        })?;
    let adapter = soroban_governance_core::adapters::script3::Script3Adapter::pinned();
    let proposal = adapter
        .decode_proposal(&state, &context)
        .map_err(adapter_err)?;
    serde_json::to_string(&proposal).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Evaluate the published contextual risk rules against one call.
/// `call_json` is a serialized `CallUnderReview`.
#[wasm_bindgen]
pub fn evaluate_risk_context(call_json: &str, risk_context_json: &str) -> Result<String, JsValue> {
    use soroban_governance_core::risk::{CallUnderReview, RiskContext};
    let context: RiskContext = serde_json::from_str(risk_context_json)
        .map_err(|e| JsValue::from_str(&format!("risk_context_json is not a RiskContext: {e}")))?;
    let call: CallUnderReview = serde_json::from_str(call_json)
        .map_err(|e| JsValue::from_str(&format!("call_json is not a CallUnderReview: {e}")))?;
    serde_json::to_string(&context.evaluate(&call)).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Evaluate a tally against governor settings: `settings_json` is a
/// `GovernorSettings`, `tally_json` a `VoteCount`. Returns the
/// `VoteOutcome` as a snake_case string (`successful` / `no_quorum` /
/// `threshold_not_met`).
#[wasm_bindgen]
pub fn evaluate_tally(
    tally_json: &str,
    settings_json: &str,
    total_supply: i128,
) -> Result<String, JsValue> {
    use soroban_governance_core::tally::{evaluate, GovernorSettings, VoteCount};
    let tally: VoteCount = serde_json::from_str(tally_json)
        .map_err(|e| JsValue::from_str(&format!("tally_json is not a VoteCount: {e}")))?;
    let settings: GovernorSettings = serde_json::from_str(settings_json)
        .map_err(|e| JsValue::from_str(&format!("settings_json is not a GovernorSettings: {e}")))?;
    let outcome = evaluate(&tally, &settings, total_supply);
    serde_json::to_string(&outcome).map_err(|e| JsValue::from_str(&e.to_string()))
}

// The alpha.1 `governor_*` convenience family was removed in the alpha.3 line:
// it read only topic[0], ignored the topic count, dropped the contract id on
// call decode, and two of its members carried no #[wasm_bindgen] attribute at
// all. Exactly one `matches_event` contract remains (the full topic vector,
// exported below), and every documented export is reachable from JavaScript.

// Stable JSON-in/JSON-out adapter surface. These exports carry the complete
// topic vector and transaction hash required by the governance-v1
// NormalizedEvent shape, and are the only event-matching contract in the
// package (there is no topic[0]-only variant).

fn decode_scvals_json(json: &str, label: &str) -> Result<Vec<ScVal>, JsValue> {
    let values: Vec<String> = serde_json::from_str(json).map_err(|e| {
        JsValue::from_str(&format!(
            "{label} must be a JSON array of base64 XDR ScVals: {e}"
        ))
    })?;
    values
        .iter()
        .map(|value| {
            ScVal::from_xdr_base64(value, Limits::none())
                .map_err(|e| JsValue::from_str(&format!("{label} contains invalid ScVal XDR: {e}")))
        })
        .collect()
}

#[wasm_bindgen(js_name = identify_governor)]
pub fn identify_governor() -> String {
    // Backwards-compatible anchor id. Use `identify_adapters` for the full
    // registry; this remains the Script3 id because it was the first export.
    Script3Adapter::pinned().name().to_owned()
}

/// Every governor adapter compiled into this package, as a JSON array of ids.
#[wasm_bindgen(js_name = identify_adapters)]
pub fn identify_adapters() -> String {
    serde_json::to_string(
        &soroban_governance_core::adapters::registry()
            .iter()
            .map(|adapter| adapter.name())
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_owned())
}

#[wasm_bindgen(js_name = matches_event)]
pub fn matches_event(
    contract_id: &str,
    ledger: u32,
    tx_hash: &str,
    topics_json: &str,
    value_b64: &str,
) -> Result<bool, JsValue> {
    let topics = decode_scvals_json(topics_json, "topics")?;
    let value = ScVal::from_xdr_base64(value_b64, Limits::none())
        .map_err(|e| JsValue::from_str(&format!("value is not valid ScVal XDR: {e}")))?;
    let event = RawEvent {
        contract_id,
        ledger,
        tx_hash,
        topics: &topics,
        value: &value,
    };
    Ok(select_adapter(&soroban_governance_core::adapters::registry(), &event).is_some())
}

#[wasm_bindgen(js_name = normalize_event)]
pub fn normalize_event(
    contract_id: &str,
    ledger: u32,
    tx_hash: &str,
    topics_json: &str,
    value_b64: &str,
) -> Result<String, JsValue> {
    let topics = decode_scvals_json(topics_json, "topics")?;
    let value = ScVal::from_xdr_base64(value_b64, Limits::none())
        .map_err(|e| JsValue::from_str(&format!("value is not valid ScVal XDR: {e}")))?;
    let event = RawEvent {
        contract_id,
        ledger,
        tx_hash,
        topics: &topics,
        value: &value,
    };
    let registry = soroban_governance_core::adapters::registry();
    let adapter = select_adapter(&registry, &event).ok_or_else(|| {
        JsValue::from_str(
            "event normalization failed: no registered governor adapter matched this event",
        )
    })?;
    let normalized = adapter
        .normalize_event(&event)
        .map_err(|e| JsValue::from_str(&format!("event normalization failed: {e}")))?;
    serde_json::to_string(&normalized).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Normalize one event with the Script3 adapter bound to `governor_contract_id`.
///
/// Every deployment of the same governor source is a different governor, so the
/// contract id cannot be a build-time constant for consumers indexing a
/// deployment other than this build's default. Returns `null` when the event is
/// not a Script3 governor event for that contract, so a caller can keep the
/// event unverified instead of forcing a shape onto it. Throws only when the
/// input itself is malformed.
#[wasm_bindgen(js_name = normalize_event_for_contract)]
#[allow(clippy::needless_pass_by_value)]
pub fn normalize_event_for_contract(
    governor_contract_id: &str,
    contract_id: &str,
    ledger: u32,
    tx_hash: &str,
    topics_json: &str,
    value_b64: &str,
) -> Result<Option<String>, JsValue> {
    let topics = decode_scvals_json(topics_json, "topics")?;
    let value = ScVal::from_xdr_base64(value_b64, Limits::none())
        .map_err(|e| JsValue::from_str(&format!("value is not valid ScVal XDR: {e}")))?;
    let event = RawEvent {
        contract_id,
        ledger,
        tx_hash,
        topics: &topics,
        value: &value,
    };
    let adapter = Script3Adapter::for_contract(governor_contract_id.to_owned());
    if !adapter.matches_event(&event) {
        return Ok(None);
    }
    let normalized = adapter
        .normalize_event(&event)
        .map_err(|e| JsValue::from_str(&format!("event normalization failed: {e}")))?;
    serde_json::to_string(&normalized)
        .map(Some)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen(js_name = decode_call)]
#[allow(clippy::needless_pass_by_value)]
pub fn decode_call(
    contract_id: &str,
    function_name: &str,
    args_json: &str,
    spec_json: Option<String>,
) -> Result<String, JsValue> {
    let args = decode_scvals_json(args_json, "args")?;
    let spec = spec_json
        .as_deref()
        .map(serde_json::from_str::<soroban_governance_core::spec::ContractSpec>)
        .transpose()
        .map_err(|e| JsValue::from_str(&format!("spec is not valid ContractSpec JSON: {e}")))?;
    let call = RawCall {
        contract_id,
        function_name,
        args: &args,
    };
    let decoded = Script3Adapter::pinned()
        .decode_call(&call, spec.as_ref())
        .map_err(|e| JsValue::from_str(&format!("call decoding failed: {e}")))?;
    serde_json::to_string(&decoded).map_err(|e| JsValue::from_str(&e.to_string()))
}
