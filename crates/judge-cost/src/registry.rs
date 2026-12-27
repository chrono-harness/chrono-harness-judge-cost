#[cfg(verus_keep_ghost)]
use super::{CostFile, TestCost};
#[cfg(not(verus_keep_ghost))]
use crate::verified_cost::{CostFile, TestCost};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(not(verus_keep_ghost))]
pub type CostRegistry = Registry<serde_json::Value>;

verus! {
#[cfg_attr(not(verus_keep_ghost), derive(Debug, serde::Deserialize))]
pub struct Registry<V> {
    pub(crate) path: String,
    pub(crate) filemap: CostFilemap<V>,
    pub(crate) nodes: BTreeSet<String>,
}

#[cfg_attr(not(verus_keep_ghost), derive(Debug, serde::Deserialize))]
pub(crate) struct CostFilemap<V> {
    pub files: Vec<CostFile>,
    pub cost_models: BTreeMap<String, V>,
    pub test_costs: Vec<TestCost>,
}
}
