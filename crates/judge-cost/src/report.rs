//! Bounded inputs for declared costs and observed serial execution windows.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::{MAX_REPORT_BYTES, check_report_size};
#[cfg(not(verus_keep_ghost))]
use crate::verified_cost::{MAX_REPORT_BYTES, check_report_size};

use std::collections::{BTreeMap, BTreeSet};
#[cfg(verus_keep_ghost)]
use vstd::std_specs::{
    btree::{btree_map_inv, btree_set_inv},
    cmp::OrdSpec,
};

verus! {
/// Keep an unnegotiated stream on its original path. Only a validated offer
/// may select the file-aware adapter. Never repeat an operation after failure.
fn channel<C, I, T, A, B>(offer:Option<C>, input:I, plain:A, negotiated:B) -> (out:T)
    where A:FnOnce(I)->T, B:FnOnce(C,I)->T,
    requires match offer { None=>plain.requires((input,)), Some(c)=>negotiated.requires((c,input)) },
    ensures match offer { None=>plain.ensures((input,),out), Some(c)=>negotiated.ensures((c,input),out) },
{
    match offer { None=>plain(input), Some(c)=>negotiated(c,input) }
}

/// Account for escaped JSON bytes as the encoder produces them.
fn fits(used:usize, incoming:usize, limit:usize) -> (ok:bool)
    ensures ok == (used + incoming <= limit),
{
    used <= limit && incoming <= limit - used
}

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

fn window_duration(start: u64, end: u64, count: usize) -> (result: Result<u64, &'static str>)
    ensures
        match result {
            Ok(elapsed) => count > 0 && start + elapsed == end,
            Err(reason) => if end < start { reason@ == "window"@ }
                else { count == 0 && reason@ == "no samples"@ },
        },
{
    if end < start { Err("window") }
    else if count == 0 { Err("no samples") }
    else { Ok(end - start) }
}

// The wire format exposes the first rejection, even when several fields are invalid.
fn check_sample(
    workload: bool, source: bool, interval: bool, budget: bool, fact: bool, outcome: bool,
) -> (result: Result<(), &'static str>)
    ensures
        result.is_ok() == (workload && source && interval && budget && fact && outcome),
        result.is_err() ==> result.unwrap_err()@ == (
            if !workload { "workload"@ }
            else if !source { "source"@ }
            else if !interval { "interval"@ }
            else if !budget { "budget exhausted"@ }
            else if !fact { "fact"@ }
            else { "outcome"@ }
        ),
{
    if !workload { Err("workload") }
    else if !source { Err("source") }
    else if !interval { Err("interval") }
    else if !budget { Err("budget exhausted") }
    else if !fact { Err("fact") }
    else if !outcome { Err("outcome") }
    else { Ok(()) }
}

fn accumulate(total: Option<u64>, value: Option<u64>) -> (result: Result<Option<u64>, &'static str>)
    ensures
        match (total, value) {
            (Some(a), Some(b)) => match result {
                Ok(sum) => sum.is_some() && sum.unwrap() == a + b,
                Err(reason) => a + b > u64::MAX && reason@ == "overflow"@,
            },
            _ => result == Ok::<Option<u64>, &'static str>(None),
        },
{
    match (total, value) {
        (Some(a), Some(b)) => {
            if b > u64::MAX - a { Err("overflow") } else { Ok(Some(a + b)) }
        }
        _ => Ok(None),
    }
}

fn measured_peak(previous: Option<u64>, value: Option<u64>) -> (result: Option<u64>)
    ensures
        match (previous, value) {
            (Some(a), Some(b)) => result == Some(if a > b { a } else { b }),
            _ => result.is_none(),
        },
{
    match (previous, value) {
        (Some(a), Some(b)) => Some(if a > b { a } else { b }),
        _ => None,
    }
}

fn workload_matches(expected: &str, actual: &str, nonblank: bool) -> (valid: bool)
    ensures valid == (nonblank && expected@ == actual@),
{
    nonblank && expected == actual
}

fn sample_fact<'a>(workload: &'a str, supplied: Option<&'a str>) -> (fact: &'a str)
    ensures fact == match supplied { Some(s) => s, None => workload },
{
    match supplied { Some(s) => s, None => workload }
}

fn valid_outcome(success: bool, code: Option<&str>, nonblank: impl Fn(&str) -> bool) -> (ok: bool)
    requires forall|s: &str| nonblank.requires((s,)),
    ensures if success { ok }
        else { match code { Some(s) => nonblank.ensures((s,), ok), None => !ok } },
{
    if success { return true; }
    match code { Some(s) => nonblank(s), None => false }
}

struct Reading<'a> {
    source: &'a String,
    workload_ok: bool,
    source_ok: bool,
    fact_ok: bool,
    outcome_ok: bool,
    start: u64,
    end: u64,
    cpu: Option<u64>,
    io: Option<u64>,
    peak: Option<u64>,
}

#[derive(Clone, Copy)]
struct Limits {
    start: u64,
    end: u64,
    budget: Option<u64>,
}

#[derive(Clone, Copy)]
struct Totals {
    previous: u64,
    cpu: Option<u64>,
    io: Option<u64>,
    peak: Option<u64>,
}

spec fn overflows(a: Option<u64>, b: Option<u64>) -> bool {
    a.is_some() && b.is_some() && a.unwrap() + b.unwrap() > u64::MAX
}

spec fn sum(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    if a.is_some() && b.is_some() { Some((a.unwrap() + b.unwrap()) as u64) } else { None }
}

spec fn advance(limits: Limits, old: Totals, r: Reading, fresh: bool)
    -> Result<Totals, &'static str>
{
    if !r.workload_ok { Err("workload") }
    else if !(fresh && r.source_ok) { Err("source") }
    else if !(old.previous <= r.start <= r.end <= limits.end) { Err("interval") }
    else if limits.budget.is_some() &&
        (r.start < limits.start || r.start - limits.start >= limits.budget.unwrap()) {
        Err("budget exhausted")
    }
    else if !r.fact_ok { Err("fact") }
    else if !r.outcome_ok { Err("outcome") }
    else if overflows(old.cpu, r.cpu) || overflows(old.io, r.io) { Err("overflow") }
    else { Ok(Totals {
        previous: r.end,
        cpu: sum(old.cpu, r.cpu),
        io: sum(old.io, r.io),
        peak: match (old.peak, r.peak) {
            (Some(a), Some(b)) => Some(if a > b { a } else { b }),
            _ => None,
        },
    }) }
}

fn add_reading(limits: Limits, totals: Totals, r: Reading, fresh: bool)
    -> (out: Result<Totals, &'static str>)
    ensures match advance(limits, totals, r, fresh) {
        Ok(next) => out == Ok::<Totals, &'static str>(next),
        Err(reason) => out matches Err(e) && e@ == reason@,
    },
{
    let budget = match limits.budget {
        Some(ms) => attempt_permitted(limits.start, r.start, ms),
        None => true,
    };
    check_sample(r.workload_ok, fresh && r.source_ok,
        in_window(totals.previous, r.start, r.end, limits.end), budget, r.fact_ok, r.outcome_ok)?;
    Ok(Totals {
        previous: r.end,
        cpu: accumulate(totals.cpu, r.cpu)?,
        io: accumulate(totals.io, r.io)?,
        peak: measured_peak(totals.peak, r.peak),
    })
}

spec fn seen<'a>(rows: Seq<Reading<'a>>) -> Set<&'a String>
    decreases rows.len(),
{
    if rows.len() == 0 { Set::empty() }
    else { seen(rows.drop_last()).insert(rows.last().source) }
}

spec fn prefix(limits: Limits, rows: Seq<Reading>) -> Result<Totals, (int, Seq<char>)>
    decreases rows.len(),
{
    if rows.len() == 0 {
        Ok(Totals { previous: limits.start, cpu: Some(0), io: Some(0), peak: Some(0) })
    } else {
        let prior = rows.drop_last();
        let r = rows.last();
        let fresh = !(exists|s: &String| #[trigger] seen(prior).contains(s)
            && r.source.cmp_spec(&s) is Equal);
        match prefix(limits, prior) {
            Err(error) => Err(error),
            Ok(totals) => match advance(limits, totals, r, fresh) {
                Ok(next) => Ok(next),
                Err(reason) => Err((prior.len() as int, reason@)),
            },
        }
    }
}

#[verifier::prophetic]
spec fn observed<'a, F: Fn(usize) -> Reading<'a>>(read: F, rows: Seq<Reading<'a>>) -> bool {
    forall|i: int| 0 <= i < rows.len() ==> read.ensures((i as usize,), #[trigger] rows[i])
}

/// Fold in input order. No later reading can replace the first rejection.
fn measure<'a, F>(limits: Limits, count: usize, read: F)
    -> (out: Result<Totals, (usize, &'static str)>)
    where F: Fn(usize) -> Reading<'a>,
    requires
        vstd::laws_cmp::obeys_cmp::<&String>(),
        forall|i: usize| i < count ==> read.requires((i,)),
    ensures match out {
        Ok(totals) => exists|rows: Seq<Reading<'a>>| rows.len() == count &&
            #[trigger] observed(read, rows) && prefix(limits, rows) == Ok::<Totals, (int, Seq<char>)>(totals),
        Err((i, reason)) => i < count && exists|rows: Seq<Reading<'a>>| rows.len() == i + 1 &&
            #[trigger] observed(read, rows) && prefix(limits, rows) == Err::<Totals, (int, Seq<char>)>((i as int, reason@)),
    },
{
    let mut sources = BTreeSet::new();
    let mut totals = Totals { previous: limits.start, cpu: Some(0), io: Some(0), peak: Some(0) };
    let mut i = 0usize;
    let ghost mut rows: Seq<Reading<'a>> = Seq::empty();
    while i < count
        invariant
            i <= count, rows.len() == i, observed(read, rows),
            forall|j: usize| j < count ==> read.requires((j,)),
            vstd::laws_cmp::obeys_cmp::<&String>(), btree_set_inv(&sources),
            sources@ == seen(rows),
            prefix(limits, rows) == Ok::<Totals, (int, Seq<char>)>(totals),
        decreases count - i,
    {
        let r = read(i);
        let ghost prior = rows;
        let fresh = sources.insert(r.source);
        proof {
            rows = prior.push(r);
            assert(rows.drop_last() == prior);
            assert forall|j: int| 0 <= j < rows.len()
                implies read.ensures((j as usize,), #[trigger] rows[j]) by {
                if j < i { assert(rows[j] == prior[j]); }
            }
            assert(observed(read, rows));
        }
        match add_reading(limits, totals, r, fresh) {
            Ok(next) => totals = next,
            Err(reason) => {
                assert(prefix(limits, rows) == Err::<Totals, (int, Seq<char>)>((i as int, reason@)));
                return Err((i, reason));
            },
        }
        i += 1;
    }
    Ok(totals)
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
// verus-boundary b9c8314dcf8c7ab2e38ae80a3ed9231d10b7564690dda24642c0cb82d9bf72dd Clones the caller's OS descriptor and hands its buffered writer to the report encoder.
pub fn write_report_to_fd(input: impl Read, output: impl AsFd) -> Result<(), String> {
    let fd = output
        .as_fd()
        .try_clone_to_owned()
        .map_err(|error| error.to_string())?;
    write_report(input, BufWriter::new(File::from(fd)))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 00c0378d86d2cee9855af9a9240b34ffb703c04217690080bb83102f05ea6cf4 Supplies the platform Read implementation to the verified bounded reader.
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
struct Reply {
    bytes: Vec<u8>,
    limit: usize,
}

#[cfg(not(verus_keep_ghost))]
impl std::io::Write for Reply {
    // verus-boundary 911d68db39551f20de7518a17a276958c6844d3a8d38786566c4f4da838564a1 Pass the encoder's exact fragment to fits before extending the reply buffer.
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if !fits(self.bytes.len(), data.len(), self.limit) {
            return Err(std::io::Error::other(
                "bulk payload exceeds negotiated limit",
            ));
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }

    // verus-boundary 1bb53213bebf1baf2c68405fff67ebd0d399441f626007a01738335890d66458 Forward the buffer flush to the standard library vector writer.
    fn flush(&mut self) -> std::io::Result<()> {
        self.bytes.flush()
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 4586ab8fa6a53411412eda849535ea151642732c410bd000d25480842437ae4d Bind the operation's optional chrono-bulk receiver to the original bounded reader and JSON output stream.
fn write_query(
    operation: &str,
    input: impl Read,
    output: impl Write,
    evaluate: impl FnOnce(Vec<u8>) -> Result<serde_json::Value, String>,
) -> Result<(), String> {
    use chrono_bulk::{MAX_BYTES, Receiver};
    let offer = Receiver::from_env(operation, MAX_BYTES, MAX_BYTES)?;
    let bytes = channel(offer.as_ref(), input, read_bytes, |rx, input| {
        rx.read(input)
    })?;
    let value = evaluate(bytes)?;
    channel(
        offer,
        (output, value),
        |(mut output, value)| {
            serde_json::to_writer(&mut output, &value).map_err(|e| e.to_string())?;
            output.flush().map_err(|e| e.to_string())
        },
        |rx, (output, value)| {
            let mut reply = Reply {
                bytes: Vec::new(),
                limit: rx.response_limit() as usize,
            };
            serde_json::to_writer(&mut reply, &value).map_err(|e| e.to_string())?;
            rx.write(output, &reply.bytes)
        },
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary b4471932c81dc372f3e0f5eaf2d72d47af012fe06e5662a3489fb5f5fdd072c7 Deserialize the admitted report and encode the original canonical serde_json value.
pub fn write_report(input: impl Read, output: impl Write) -> Result<(), String> {
    write_query("report-v1", input, output, |bytes| {
        let query: Input = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let entries = collect_costs(&query.base, &query.candidate, &query.impact)?;
        let report =
            crate::verified_cost::report(crate::document(&entries, &query.impact), query.binding);
        // Value preserves the published JSON object's canonical key order.
        serde_json::to_value(report).map_err(|e| e.to_string())
    })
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

verus! {

#[cfg_attr(not(verus_keep_ghost), derive(Serialize))]
struct Evidence<'a> {
    #[cfg_attr(not(verus_keep_ghost), serde(skip))]
    first_ms: u64,
    cost_ms: Option<u64>,
    sources: Vec<&'a str>,
}

struct Attempt<'a> {
    fact: &'a str,
    source: &'a str,
    error: Option<&'a str>,
    start: u64,
    end: u64,
}

spec fn absent<V>(m: Map<&str, V>, label: &str) -> bool {
    !(exists|k: &str| #[trigger] m.contains_key(k) && label.cmp_spec(&k) is Equal)
}

spec fn bounded(m: Map<&str, usize>, n: int) -> bool {
    forall|k: &str| #[trigger] m.contains_key(k) ==> 0 < m[k] <= n
}

spec fn counted(m: Map<&str, usize>, label: &str, next: Map<&str, usize>) -> bool {
    if absent(m, label) { next == m.insert(label, 1) }
    else { exists|k: &str| #[trigger] m.contains_key(k) && label.cmp_spec(&k) is Equal
        && next == m.insert(k, (m[k] + 1) as usize) }
}

fn count_error<'a>(m: &mut BTreeMap<&'a str, usize>, label: &'a str, _prior: usize)
    requires btree_map_inv(old(m)), vstd::laws_cmp::obeys_cmp::<&str>(),
        _prior < usize::MAX, bounded(old(m)@, _prior as int),
    ensures btree_map_inv(final(m)), bounded(final(m)@, _prior + 1),
        counted(old(m)@, label, final(m)@),
{
    if let Some(count) = m.get_mut(&label) {
        *count += 1;
    } else {
        m.insert(label, 1);
    }
}

spec fn appended<'a>(prev: Option<Evidence<'a>>, row: Attempt<'a>, value: Evidence<'a>) -> bool {
    &&& value.first_ms == match prev { Some(e) => e.first_ms, None => row.start }
    &&& value.sources@ == match prev {
        Some(e) => e.sources@.push(row.source),
        None => seq![row.source],
    }
    &&& value.cost_ms == if row.error.is_none() && value.first_ms < row.end {
        Some((row.end - value.first_ms) as u64)
    } else { None }
}

spec fn recorded<'a>(m: Map<&'a str, Evidence<'a>>, row: Attempt<'a>,
    next: Map<&'a str, Evidence<'a>>) -> bool {
    if absent(m, row.fact) {
        next.contains_key(row.fact) && next == m.insert(row.fact, next[row.fact])
            && appended(None, row, next[row.fact])
    } else {
        exists|k: &str| #[trigger] m.contains_key(k) && row.fact.cmp_spec(&k) is Equal
            && next.contains_key(k) && next == m.insert(k, next[k])
            && appended(Some(m[k]), row, next[k])
    }
}

fn record<'a>(m: &mut BTreeMap<&'a str, Evidence<'a>>, row: Attempt<'a>)
    requires btree_map_inv(old(m)), vstd::laws_cmp::obeys_cmp::<&str>(),
    ensures btree_map_inv(final(m)), recorded(old(m)@, row, final(m)@),
{
    let ghost before = m@;
    if let Some(item) = m.get_mut(&row.fact) {
        let ghost previous = *item;
        item.sources.push(row.source);
        item.cost_ms = measured_cost(item.first_ms, row.end, row.error.is_none());
        assert(appended(Some(previous), row, *item));
        assert(recorded(before, row, m@));
    } else {
        m.insert(row.fact, Evidence {
            first_ms: row.start,
            cost_ms: measured_cost(row.start, row.end, row.error.is_none()),
            sources: vec![row.source],
        });
        assert(m@[row.fact].sources@ =~= seq![row.source]);
        assert(appended(None, row, m@[row.fact]));
        assert(recorded(before, row, m@));
    }
}

struct Groups<'a> {
    errors: BTreeMap<&'a str, usize>,
    facts: BTreeMap<&'a str, Evidence<'a>>,
}

spec fn group_step<'a>(
    prev: Map<&'a str, usize>, prior: Map<&'a str, Evidence<'a>>, row: Attempt<'a>,
    errors: Map<&'a str, usize>, facts: Map<&'a str, Evidence<'a>>,
) -> bool {
    recorded(prior, row, facts) && match row.error {
        Some(code) => counted(prev, code, errors),
        None => errors == prev,
    }
}

#[verifier::prophetic]
spec fn grouped<'a, F: Fn(usize) -> Attempt<'a>>(
    read: F, n: int, errors: Map<&'a str, usize>, facts: Map<&'a str, Evidence<'a>>,
) -> bool
    decreases n,
{
    if n <= 0 { n == 0 && errors == Map::empty() && facts == Map::empty() }
    else {
        exists|prev: Map<&'a str, usize>, prior: Map<&'a str, Evidence<'a>>, row: Attempt<'a>|
            #[trigger] group_step(prev, prior, row, errors, facts)
            && grouped(read, n-1, prev, prior)
            && read.ensures(((n-1) as usize,), row)
    }
}

fn group_attempts<'a, F>(count: usize, read: F) -> (groups: Groups<'a>)
    where F: Fn(usize) -> Attempt<'a>,
    requires vstd::laws_cmp::obeys_cmp::<&str>(),
        forall|i: usize| i < count ==> read.requires((i,)),
    ensures grouped(read, count as int, groups.errors@, groups.facts@),
{
    let mut errors = BTreeMap::new();
    let mut facts = BTreeMap::new();
    let mut i = 0usize;
    while i < count
        invariant i <= count, bounded(errors@, i as int),
            btree_map_inv(&errors), btree_map_inv(&facts), vstd::laws_cmp::obeys_cmp::<&str>(),
            forall|j: usize| j < count ==> read.requires((j,)),
            grouped(read, i as int, errors@, facts@),
        decreases count - i,
    {
        let ghost prior = facts@;
        let ghost prev = errors@;
        let row = read(i);
        if let Some(code) = row.error {
            count_error(&mut errors, code, i);
        }
        record(&mut facts, row);
        proof {
            assert(group_step(prev, prior, row, errors@, facts@));
            assert(grouped(read, i as int + 1, errors@, facts@));
        }
        i += 1;
    }
    Groups { errors, facts }
}

enum Outcome<'a> {
    Invalid(&'static str),
    Rejected(usize, &'static str),
    Comparable {
        elapsed: u64,
        left: Option<u64>,
        overrun: Option<u64>,
        totals: Totals,
        groups: Groups<'a>,
    },
}

fn balances(budget: Option<u64>, elapsed: u64) -> (out: (Option<u64>, Option<u64>))
    ensures match budget {
        None => out == (None::<u64>, None::<u64>),
        Some(b) => out.0 == Some(if b > elapsed { (b - elapsed) as u64 } else { 0 })
            && out.1 == Some(if b < elapsed { (elapsed - b) as u64 } else { 0 }),
    },
{
    match budget {
        Some(b) => (Some(remaining(b, elapsed)), Some(remaining(elapsed, b))),
        None => (None, None),
    }
}

fn summarize_readings<'a, F, G>(limits: Limits, count: usize, read: F, attempt: G)
    -> (out: Outcome<'a>)
    where F: Fn(usize) -> Reading<'a>, G: Fn(usize) -> Attempt<'a>,
    requires
        vstd::laws_cmp::obeys_cmp::<&String>(), vstd::laws_cmp::obeys_cmp::<&str>(),
        forall|i: usize| i < count ==> read.requires((i,)),
        forall|i: usize| i < count ==> attempt.requires((i,)),
    ensures match out {
        Outcome::Invalid(reason) => if limits.end < limits.start { reason@ == "window"@ }
            else { count == 0 && reason@ == "no samples"@ },
        Outcome::Rejected(i, reason) => limits.end >= limits.start && i < count
            && exists|rows: Seq<Reading<'a>>| rows.len() == i + 1 &&
                #[trigger] observed(read, rows)
                && prefix(limits, rows) == Err::<Totals, (int, Seq<char>)>((i as int, reason@)),
        Outcome::Comparable { elapsed, left, overrun, totals, groups } => {
            &&& count > 0 && elapsed + limits.start == limits.end
            &&& match limits.budget {
                None => left.is_none() && overrun.is_none(),
                Some(b) => left == Some(if b > elapsed { (b - elapsed) as u64 } else { 0 })
                    && overrun == Some(if b < elapsed { (elapsed - b) as u64 } else { 0 }),
            }
            &&& exists|rows: Seq<Reading<'a>>| rows.len() == count && #[trigger] observed(read, rows)
                && prefix(limits, rows) == Ok::<Totals, (int, Seq<char>)>(totals)
            &&& grouped(attempt, count as int, groups.errors@, groups.facts@)
        },
    },
{
    let elapsed = match window_duration(limits.start, limits.end, count) {
        Ok(ms) => ms,
        Err(reason) => return Outcome::Invalid(reason),
    };
    let totals = match measure(limits, count, read) {
        Ok(totals) => totals,
        Err((i, reason)) => return Outcome::Rejected(i, reason),
    };
    let groups = group_attempts(count, attempt);
    let (left, overrun) = balances(limits.budget, elapsed);
    Outcome::Comparable { elapsed, left, overrun, totals, groups }
}
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary d4e9d34f3bacd1159bf95e8bafa1ea20a3d71bef8916d804f639c87679d7de25 Supplies serde fields and Unicode trim observations to summarize_readings and encodes the returned variant as JSON.
fn summarize(window: Window) -> serde_json::Value {
    use serde_json::json;
    let limits = Limits {
        start: window.start_ms,
        end: window.end_ms,
        budget: window.budget_ms,
    };
    match summarize_readings(
        limits,
        window.samples.len(),
        |i| {
            let sample = &window.samples[i];
            Reading {
                source: &sample.source,
                source_ok: !sample.source.trim().is_empty(),
                workload_ok: workload_matches(
                    &window.workload,
                    &sample.workload,
                    !window.workload.trim().is_empty(),
                ),
                fact_ok: !sample_fact(&window.workload, sample.fact.as_deref())
                    .trim()
                    .is_empty(),
                outcome_ok: valid_outcome(sample.error.is_null(), sample.error.as_str(), |code| {
                    !code.trim().is_empty()
                }),
                start: sample.start_ms,
                end: sample.end_ms,
                cpu: sample.cpu_ms,
                io: sample.io_bytes,
                peak: sample.peak_rss_bytes,
            }
        },
        |i| {
            let sample = &window.samples[i];
            Attempt {
                fact: sample_fact(&window.workload, sample.fact.as_deref()),
                source: &sample.source,
                error: sample.error.as_str(),
                start: sample.start_ms,
                end: sample.end_ms,
            }
        },
    ) {
        Outcome::Invalid(reason) => json!({"status":"unknown", "reason":reason}),
        Outcome::Rejected(index, reason) => json!({
            "status":"unknown", "reason":reason, "sample_index":index,
            "source":window.samples[index].source
        }),
        Outcome::Comparable {
            elapsed,
            left,
            overrun,
            totals,
            groups,
        } => json!({
            "status":"comparable", "workload":window.workload, "samples":window.samples,
            "start_ms":window.start_ms, "end_ms":window.end_ms, "elapsed_ms":elapsed,
            "budget_ms":window.budget_ms, "remaining_ms":left, "overrun_ms":overrun,
            "evidence":groups.facts,
            "attempts":window.samples.len(), "errors":groups.errors,
            "cpu_ms":totals.cpu, "peak_rss_bytes":totals.peak, "io_bytes":totals.io
        }),
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 76229caa70dd3e2bff7ca14496191f7a555c378e6af28f003ddc352cff632c22 Deserialize the admitted window using serde_json and return the original summary.
pub fn write_window(input: impl Read, output: impl Write) -> Result<(), String> {
    write_query("window-v1", input, output, |bytes| {
        let window = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        Ok(summarize(window))
    })
}
