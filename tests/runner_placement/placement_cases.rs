//! Drives the Ubicloud inventory over constructed workflows, then applies it
//! to the real files.

use anyhow::{Result, ensure};
use rstest::rstest;
use serde_norway::Value;

use super::{
    placement::{self, Placed},
    reader,
};

/// Parses a fixture through the same reader the real workflows use.
fn parse(source: &str) -> Result<Value> { reader::parse("fixture", source) }

/// Every job that can land on Ubicloud, with the ceiling it states in minutes.
///
/// The inventory is exact, so a new Ubicloud lane without a ceiling, or a
/// ceiling removed or changed, fails here until the change is reviewed.
const CEILINGS: [(&str, &str, u64); 2] = [
    ("ci.yml", "build-test", 30),
    ("coverage-main.yml", "coverage-baseline", 15),
];

/// Scenario: constructed workflows state their ceiling in each way.
///
/// Invariant: only a whole number of minutes is read as a ceiling, so a
/// missing key and a string both read as none and the inventory then fails.
#[rstest]
#[case::stated("    timeout-minutes: 30\n", Some(30))]
#[case::missing("", None)]
#[case::a_string("    timeout-minutes: thirty\n", None)]
#[case::an_expression("    timeout-minutes: ${{ inputs.ceiling }}\n", None)]
fn a_ceiling_is_read_only_when_it_is_a_number(
    #[case] key: &str,
    #[case] expected: Option<u64>,
) -> Result<()> {
    let source = format!("on: push\njobs:\n  lane:\n    runs-on: ubicloud-standard-2\n{key}");
    let all: reader::Workflows = [("x.yml".to_owned(), parse(&source)?)].into();
    let placed = placement::placed_jobs(&all);
    ensure!(
        placed
            == [Placed {
                workflow: "x.yml".to_owned(),
                job: "lane".to_owned(),
                ceiling: expected
            }],
        "read {placed:?}"
    );
    Ok(())
}

/// Scenario: the repository's own workflows are read.
///
/// Invariant: exactly the inventoried jobs can land on Ubicloud, and each
/// states its ceiling.
#[test]
fn every_ubicloud_lane_states_a_ceiling() -> Result<()> {
    let all = reader::workflows()?;
    let found: Vec<(String, String, Option<u64>)> = placement::placed_jobs(&all)
        .into_iter()
        .map(|placed| (placed.workflow, placed.job, placed.ceiling))
        .collect();
    let expected: Vec<(String, String, Option<u64>)> = CEILINGS
        .iter()
        .map(|(workflow, job, ceiling)| ((*workflow).to_owned(), (*job).to_owned(), Some(*ceiling)))
        .collect();
    ensure!(found == expected, "found {found:?}, expected {expected:?}");
    Ok(())
}

/// Scenario: a job names an Ubicloud runner in a sequence or a mapping rather
/// than as a string.
///
/// Invariant: it is inventoried, so no shape of `runs-on` escapes the ceiling.
#[rstest]
#[case::sequence("[ubicloud-standard-2]")]
#[case::mapping("{ group: ubicloud-standard-2 }")]
fn a_non_scalar_ubicloud_runner_is_inventoried(#[case] runs_on: &str) -> Result<()> {
    let source = format!("on: push\njobs:\n  lane:\n    runs-on: {runs_on}\n");
    let all: reader::Workflows = [("x.yml".to_owned(), parse(&source)?)].into();
    ensure!(placement::placed_jobs(&all).len() == 1, "not inventoried");
    Ok(())
}
