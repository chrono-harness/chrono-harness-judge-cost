# chrono-harness-judge-cost

[简体中文](README.zh-CN.md) · [Setup and checks](.chrono-harness/USAGE.md) · [Specification](spec/catalog.json)

Cost compares declared costs at the base and candidate revisions and measures serial attempts.

## Start with a measurement

After [setup](.chrono-harness/USAGE.md), give `chrono-judge-cost window-v1` one JSON object on stdin (up to 64 MiB). For one operation, supply one original budget and a single window spanning all attempts.

<a id="查询一次操作的实测窗口"></a>
### Check a serial window

```json
{
  "workload": "read@revision-1",
  "start_ms": 100,
  "end_ms": 180,
  "budget_ms": 100,
  "samples": [
    {"workload":"read@revision-1","source":"receipt/1","start_ms":110,"end_ms":130,"error":"timeout","cpu_ms":5},
    {"workload":"read@revision-1","source":"receipt/2","start_ms":150,"end_ms":170,"error":null,"cpu_ms":2}
  ]
}
```

The result has `status=comparable`, `attempts=2`, `errors={"timeout":1}`, `elapsed_ms=80`, `remaining_ms=20` and `cpu_ms=7`. The wall time includes waits. Retries share the original budget. Remaining time bottoms out at zero. CPU milliseconds and I/O bytes sum separately. Peak resident bytes take the maximum. A coordinate missing in any attempt returns null. An unknown budget gives null remaining time. Error counts describe this window only. Consumers decide whether the issue persists and whether to continue.

Identify a workload by fixed inputs, tool, platform and operation. List every actual attempt in chronological milliseconds on one clock with a unique original source locator. Exclude reused jobs without a new attempt. Set `error` to null for success or a stable error category for failure. The caller authenticates originals and establishes scope and clock precision. The command compares supplied observations.

### Decide whether another attempt fits

Each attempt can carry a nonempty `fact`. Its default is `workload`. For each key, `evidence[key].sources` lists all originals in order. `cost_ms` spans the first start through the last end. A failed final attempt or a zero span gives unknown cost. In the example, collecting evidence for `read@revision-1` took 60 ms. The remaining 20 ms cannot cover another equivalent attempt. Spans for different facts can include each other's waits. Charge the whole window only once.

The deadline follows from `start_ms` and the original budget. Keep attempts begun before expiry even if they overrun. `overrun_ms` measures excess window time or is null for an unknown budget. An attempt starting at or after expiry returns `unknown` with its source. Only consider collecting more evidence for the same comparable workload with a positive balance covering its measured cost. The caller manages the clock, source identity and refusal to dispatch after the investigation ends.

### Diagnose an unknown result

No samples, duplicate sources, different workloads, reversed or out-of-range times, overlapping attempts or arithmetic overflow produce `status=unknown`, a reason and available sample locations. No partial totals are published. Correct those observations at their source. Both comparable and unknown reports go to stdout with exit 0. Exit 2 sends a format or I/O diagnostic to stderr. Check the JSON, input limit and output destination. Verus covers entry selection, interval relationships and remaining budget. Native tests cover decoding and aggregation.

<a id="声明成本"></a>
## Trace declared costs

`chrono-judge-cost --protocol chrono-judge/v1` calls the installed `chrono-harness judge-pipeline`. The runner validates the sealed request, reads host limits, logs execution and calls `chrono-judge-filemap cost-inputs-v1` for both interpreted registries, full change scope and Git observations. FILEMAP uses the installed registration command. The runner then calls the same cost program's `report-v1`.

`report-v1` reads producer-prepared JSON containing `base`, `candidate`, `impact` and `binding` from stdin. It writes status, findings and `outputs.costs` to stdout.

A caller can use the pinned [chrono-bulk library](https://github.com/chrono-harness/chrono-harness-runner/tree/6987f8bd72036b7e46fa0acec9380b03c667067d/crates/bulk) with `report-v1` and `window-v1`. Create one `Exchange` for the operation and exact input bytes, set `CHRONO_BULK_V1` with `configure` for that child alone and send `input` to stdin. After success, verify stdout with `finish`. On failure keep the original error and drop the exchange. Never replay a failed transfer.

Requests and responses choose independently. Below 64 MiB and within the pipe budget the original bytes stay inline. Otherwise the sender writes a private file and sends an 80-byte receipt. Both sides enforce the negotiated limit of at most 256 MiB and check the file identity, length and digest. An invalid transfer exits 2. Without an offer, stdin retains its 64 MiB inclusive limit.

Look up files and tests by first declaration of the name at each endpoint. For projects and scripts, include all files of the owner. Sort by actual UTF-8 path and then original row index. Read models in that order using the original indices and preserve the first failure. For `E_COST_REFERENCE`, check the named member and model in the original registration at each revision. Resolve missing declarations before regenerating the report.

Missing and explicitly null fields both create missing coordinates. Preserve the model's `basis` as the unknown reason. An empty unknown list returns `pass` and no findings. One or more entries return `warn` and a single `W_COST_UNKNOWN`. The runner consumes this decision. Mixed reads both declarations and the binding from the prerequisite's `outputs.costs`.

## Verify the report

Run `mise exec -- ./check.sh` in an integration worktree. Git changes and FILEMAP select checks. Changes to reports, tests, tool manifests and check registrations select production report cases and both Verus roots for product and independent expectations. CI collects the original unit report retained that day. Coverage remains unknown for program files without proof roots.

Verus checks the member's path and index as sorting keys, original model lookup, four coordinate keys and order, member identity, provenance, both pointers and rejection identity and reason. Model names use RFC 6901 character escaping. Verus checks arbitrary Unicode output and independent decoding. Native tests check actual ordering, first error and JSON Pointers for rows and models at each endpoint.

The report root covers the read budget, decision and exit. The regular entry root covers dispatch, arguments and delegation failure status. Rust's standard library provides tuple sorting, ordered iteration, keyed lookups, decimal unsigned indices, character iteration and string concatenation. serde_json observes fields, resolves pointers and handles encoding and decoding. File descriptors, I/O, diagnostics and process replacement rely on standard library and OS interfaces verified at native and downstream boundaries. FILEMAP owns registration and impact interpretation. The runner owns protocol handling.

## Keep evidence before cleanup

Use a task worktree for checks and move long-lived evidence out within 24 hours. From the primary checkout run `mise exec -- chrono-worktree maintain --host-root . --config .chrono-harness/worktree.json` for one maintenance cycle. The exclusive worker checks identity, leases and source preservation before reclaiming eligible artifacts.

In long-lived checkouts a worktree lease covers the standard check. Native builds use `.chrono-harness/native-check/`. Maintenance acquires an exclusive lease to reclaim registered temporary directories in batches, including interrupted Cargo output. Callers maintain external `CARGO_TARGET_DIR` locations. Identify owners and active uses of older `target/check.*` directories before archiving or removing them.

Full checks in the primary checkout write reports under `.chrono-harness/state/` in `preparation/` and `collection/`. Standalone unit reports go in `cost/` under the same root. Transfer needed originals before the next cleanup batch. Registered reader leases protect active reports. Owners must check, archive and explicitly adopt reports that predate activation.

## Maintain the specification

Update behavior, acceptance criteria and dependencies in the implementation PR. Keep the [English catalog](spec/catalog.json) and [Chinese translation](spec/catalog.zh-CN.json) aligned by requirement ID. From the organization entry repository run `mise exec -- chrono-spec list judge-cost` to browse the registered requirements. See the [SPEC protocol](https://github.com/chrono-harness/chrono-harness-main/blob/dev/spec/graph.md).
