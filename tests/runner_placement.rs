//! Holds Ubicloud lanes to a stated ceiling.
//!
//! The judgement lives in [`placement`] and is driven against constructed
//! workflows in [`placement_cases`] before it is applied to the real files.
//!
//! The CV-005 `CodeScene` contract is not here: `make test-workflow-contracts`
//! runs it from the shared `cv005-contracts` library.

#[path = "runner_placement/placement.rs"]
mod placement;
#[path = "runner_placement/placement_cases.rs"]
mod placement_cases;
#[path = "runner_placement/reader.rs"]
mod reader;
