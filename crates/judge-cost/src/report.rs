//! Bounded inputs for declared costs and observed serial execution windows.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::{MAX_REPORT_BYTES, check_report_size};
#[cfg(not(verus_keep_ghost))]
use crate::verified_cost::{MAX_REPORT_BYTES, check_report_size};

verus! {
pub fn direct_window(name: Option<&str>, count: usize) -> (chosen: bool)
    ensures chosen == (count == 1 && (name matches Some(s) && s@ == "window-v1"@)),
{
    count == 1 && match name { Some(s) => s == "window-v1", None => false }
}

pub fn remaining(budget: u64, elapsed: u64) -> (left: u64)
    ensures left <= budget,
        elapsed >= budget ==> left == 0,
        elapsed < budget ==> left + elapsed == budget,
{
    if elapsed >= budget { 0 } else { budget - elapsed }
}

pub fn in_window(previous_end: u64, start: u64, end: u64, limit: u64) -> (fits: bool)
    ensures fits == (previous_end <= start && start <= end && end <= limit),
{
    previous_end <= start && start <= end && end <= limit
}

pub fn attempt_permitted(start: u64, at: u64, budget: u64) -> (ok: bool)
    ensures ok == (start <= at && at - start < budget),
{
    start <= at && at - start < budget
}

pub fn measured_cost(start: u64, end: u64, succeeded: bool) -> (cost: Option<u64>)
    ensures
        cost.is_some() == (succeeded && start < end),
        cost.is_some() ==> cost.unwrap() + start == end,
{
    if succeeded && start < end { Some(end - start) } else { None }
}

/// Read one extra byte so exactly 64 MiB is distinguishable from truncated input.
pub fn read_report_bytes<R>(read: R) -> (out: Result<Vec<u8>, String>)
    where R: FnOnce(u64) -> Result<Vec<u8>, String>,
    requires read.requires((67108865u64,)),
    ensures
        match out {
            Ok(bytes) => bytes.len() <= 67108864 && read.ensures((67108865u64,), Ok(bytes)),
            Err(error) => read.ensures((67108865u64,), Err(error))
                || (error@ == "E_INPUT: report input exceeds 64 MiB"@ &&
                    exists|bytes: Vec<u8>| #[trigger] read.ensures((67108865u64,), Ok(bytes))
                        && bytes.len() > 67108864),
        },
{
    let bytes = match read(MAX_REPORT_BYTES as u64 + 1) {
        Ok(bytes) => bytes,
        Err(error) => return Err(error),
    };
    match check_report_size(bytes.len()) {
        Ok(()) => Ok(bytes),
        Err(message) => Err(message.to_string()),
    }
}
}

#[cfg(not(verus_keep_ghost))]
use crate::verified_cost::Changed;
#[cfg(not(verus_keep_ghost))]
use crate::{CostRegistry, FilemapImpact, collect_costs};
#[cfg(not(verus_keep_ghost))]
use serde::{Deserialize, Serialize};

#[cfg(not(verus_keep_ghost))]
use std::fs::File;
#[cfg(not(verus_keep_ghost))]
use std::io::{BufWriter, Read, Write};
#[cfg(not(verus_keep_ghost))]
use std::os::fd::AsFd;

#[cfg(not(verus_keep_ghost))]
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    base: String,
    candidate: String,
    candidate_tree: String,
    registry_digest: String,
    context_digest: String,
}

#[cfg(not(verus_keep_ghost))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    base: CostRegistry,
    candidate: CostRegistry,
    impact: FilemapImpact<Changed>,
    binding: Binding,
}

/// Use a native file writer so a read-only destination reports its OS write error.
#[cfg(not(verus_keep_ghost))]
pub fn write_report_to_fd(input: impl Read, output: impl AsFd) -> Result<(), String> {
    let fd = output
        .as_fd()
        .try_clone_to_owned()
        .map_err(|error| error.to_string())?;
    write_report(input, BufWriter::new(File::from(fd)))
}

#[cfg(not(verus_keep_ghost))]
fn read_bytes(input: impl Read) -> Result<Vec<u8>, String> {
    read_report_bytes(|limit| {
        let mut bytes = Vec::new();
        input
            .take(limit)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Ok(bytes)
    })
}

#[cfg(not(verus_keep_ghost))]
pub fn write_report(input: impl Read, mut output: impl Write) -> Result<(), String> {
    let bytes = read_bytes(input)?;
    let query: Input = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let entries = collect_costs(&query.base, &query.candidate, &query.impact)?;
    let report =
        crate::verified_cost::report(crate::document(&entries, &query.impact), query.binding);
    // Value preserves the published JSON object's canonical key order.
    let value = serde_json::to_value(report).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut output, &value).map_err(|e| e.to_string())?;
    output.flush().map_err(|e| e.to_string())
}

#[cfg(not(verus_keep_ghost))]
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    source: String,
    workload: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    fact: Option<String>,
    start_ms: u64,
    end_ms: u64,
    // A missing outcome must not silently become a success.
    error: serde_json::Value,
    cpu_ms: Option<u64>,
    peak_rss_bytes: Option<u64>,
    io_bytes: Option<u64>,
}

#[cfg(not(verus_keep_ghost))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    workload: String,
    start_ms: u64,
    end_ms: u64,
    budget_ms: Option<u64>,
    samples: Vec<Sample>,
}

#[cfg(not(verus_keep_ghost))]
#[derive(Serialize)]
struct Evidence<'a> {
    #[serde(skip)]
    first_ms: u64,
    cost_ms: Option<u64>,
    sources: Vec<&'a str>,
}

#[cfg(not(verus_keep_ghost))]
fn summarize(window: Window) -> serde_json::Value {
    use serde_json::json;
    use std::collections::{BTreeMap, BTreeSet};

    let Some(elapsed) = window.end_ms.checked_sub(window.start_ms) else {
        return json!({"status":"unknown", "reason":"window"});
    };
    if window.samples.is_empty() {
        return json!({"status":"unknown", "reason":"no samples"});
    }
    let mut previous = window.start_ms;
    let mut sources = BTreeSet::new();
    let mut errors = BTreeMap::new();
    let mut evidence = BTreeMap::new();
    let (mut cpu, mut io, mut peak) = (Some(0u64), Some(0u64), Some(0u64));
    for (index, sample) in window.samples.iter().enumerate() {
        let unknown = |reason: &str| {
            json!({
                "status":"unknown", "reason":reason, "sample_index":index, "source":sample.source
            })
        };
        if window.workload.trim().is_empty() || sample.workload != window.workload {
            return unknown("workload");
        }
        if sample.source.trim().is_empty() || !sources.insert(&sample.source) {
            return unknown("source");
        }
        if !in_window(previous, sample.start_ms, sample.end_ms, window.end_ms) {
            return unknown("interval");
        }
        if window
            .budget_ms
            .is_some_and(|limit| !attempt_permitted(window.start_ms, sample.start_ms, limit))
        {
            return unknown("budget exhausted");
        }
        let fact = sample.fact.as_deref().unwrap_or(&window.workload);
        if fact.trim().is_empty() {
            return unknown("fact");
        }
        previous = sample.end_ms;
        match &sample.error {
            serde_json::Value::Null => (),
            serde_json::Value::String(code) if !code.trim().is_empty() => {
                *errors.entry(code).or_insert(0usize) += 1;
            }
            _ => return unknown("outcome"),
        }
        let item = evidence.entry(fact).or_insert_with(|| Evidence {
            first_ms: sample.start_ms,
            cost_ms: None,
            sources: Vec::new(),
        });
        item.sources.push(&sample.source);
        item.cost_ms = measured_cost(item.first_ms, sample.end_ms, sample.error.is_null());
        for (total, value) in [(&mut cpu, sample.cpu_ms), (&mut io, sample.io_bytes)] {
            *total = match total.zip(value) {
                Some((sum, n)) => match sum.checked_add(n) {
                    Some(v) => Some(v),
                    None => return unknown("overflow"),
                },
                None => None,
            };
        }
        peak = peak.zip(sample.peak_rss_bytes).map(|(a, b)| a.max(b));
    }
    json!({
        "status":"comparable", "workload":window.workload, "samples":window.samples,
        "start_ms":window.start_ms, "end_ms":window.end_ms, "elapsed_ms":elapsed,
        "budget_ms":window.budget_ms, "remaining_ms":window.budget_ms.map(|b| remaining(b, elapsed)),
        "overrun_ms":window.budget_ms.map(|b| remaining(elapsed, b)),
        "evidence":evidence,
        "attempts":window.samples.len(), "errors":errors,
        "cpu_ms":cpu, "peak_rss_bytes":peak, "io_bytes":io
    })
}

#[cfg(not(verus_keep_ghost))]
pub fn write_window(input: impl Read, mut output: impl Write) -> Result<(), String> {
    let bytes = read_bytes(input)?;
    let window = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut output, &summarize(window)).map_err(|e| e.to_string())?;
    output.flush().map_err(|e| e.to_string())
}
