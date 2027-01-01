//! Which jobs can land on Ubicloud, and for how long.
//!
//! An Ubicloud runner is a self-hosted just-in-time runner that GitHub's
//! six-hour cap for hosted jobs does not bound, so a job that can land on one
//! states its own ceiling. Concordat's `ubicloud-runner-toggle` rule reads the
//! runner expressions themselves.

use serde_norway::{Mapping, Value};

use super::reader;

/// Returns a job's `runs-on` as text, whatever shape it is written in.
///
/// A string is itself. A sequence or a mapping (`[ubicloud-standard-2]`,
/// `{ group: ... }`) is rendered as YAML, so a label hidden in one still reads
/// as Ubicloud and needs a ceiling.
fn runs_on_text(job: &Mapping) -> Option<String> {
    match reader::get(job, "runs-on")? {
        Value::String(text) => Some(text.clone()),
        other => serde_norway::to_string(other).ok(),
    }
}

/// Returns whether a job's `runs-on`, in any shape, names an Ubicloud runner.
fn names_ubicloud(job: &Mapping) -> bool {
    runs_on_text(job).is_some_and(|text| text.contains("ubicloud"))
}

/// One lane whose runner can be an Ubicloud one.
#[derive(Debug, PartialEq, Eq)]
pub struct Placed {
    /// The workflow file name.
    pub workflow: String,
    /// The job id.
    pub job: String,
    /// The `timeout-minutes` the job states, or `None` when it states none
    /// or states something other than a whole number.
    pub ceiling: Option<u64>,
}

/// Returns every job whose `runs-on` names an Ubicloud runner, in file and
/// job order, with the ceiling it states.
pub fn placed_jobs(all: &reader::Workflows) -> Vec<Placed> {
    all.iter()
        .flat_map(|(workflow, document)| {
            reader::jobs(document)
                .into_iter()
                .filter(|(_, job)| names_ubicloud(job))
                .map(move |(job, mapping)| Placed {
                    workflow: workflow.clone(),
                    job: job.to_owned(),
                    ceiling: reader::get(mapping, "timeout-minutes").and_then(Value::as_u64),
                })
        })
        .collect()
}
