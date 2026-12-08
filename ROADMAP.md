# Roadmap

Every item below is an open issue in this repository, linked by number. Nothing
here is committed to a date, and nothing is listed that does not have a scoped
issue with acceptance criteria.

## Next

- **#50** Byte-level differential between captured `getEvents` and transaction
  meta — proves the two evidence sources agree on the events themselves.
- **#51** Generate the evidence page from the corpus provenance manifest so the
  docs cannot drift from the capture.
- **#52** `sgp events --file` — decode a saved `getEvents` page through the
  adapter path, offline.

## Then

- **#45** OpenZeppelin event capture and proposal-id recomputation against the
  fresh corpus.
- **#22** Export the simulation surface for estimate panels (alpha.3).
- **#24** CLI output modes (`json`, `table`) with a pinned schema.

## Later

- **#21** Token-approval risk rule (SEP-41 `approve`), with `unverified` on an
  unreadable spender or allowance.
- **#20** Adapter conformance harness so a third governor adapter has a shared
  bar to clear.

## Not planned

- Mainnet DAO operation, rent estimation, and proposal-action transaction
  assembly. They are out of scope for the parser and would need a separate
  design and review.
