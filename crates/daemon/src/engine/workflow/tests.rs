use synevyr_protocol::methods::{Arrow, BoxWork, WorkflowBox, WorkflowSpec};
use synevyr_testkit::workflow_of as workflow;

use super::starts;

fn ids(boxes: &[&WorkflowBox]) -> Vec<u32> {
    boxes.iter().map(|at| at.id).collect()
}

/// `spec` with an arrow, with no rules, for each pair of box ids in `arrows`.
fn with_arrows(mut spec: WorkflowSpec, arrows: &[(u32, u32)]) -> WorkflowSpec {
    spec.arrows = arrows.iter().map(|&(from, to)| Arrow { from, to, rules: vec![] }).collect();
    spec
}

#[test]
fn starts_are_every_box_no_arrow_goes_to() {
    let mut spec = workflow("Scan", &["Writer", "Researcher", "Writer"]);
    spec.boxes.push(WorkflowBox { id: 9, work: BoxWork::Wait, x: 0, y: 0 });
    let spec = with_arrows(spec, &[(0, 1), (9, 2)]);
    assert_eq!(ids(&starts(&spec)), [0, 9]);
}

#[test]
fn starts_of_a_workflow_whose_every_box_has_an_arrow_in_are_its_lowest_id() {
    let mut spec = workflow("Loop", &["Writer", "Researcher"]);
    spec.boxes.reverse();
    let spec = with_arrows(spec, &[(0, 1), (1, 0)]);
    assert_eq!(ids(&starts(&spec)), [0]);
}

#[test]
fn starts_of_a_workflow_with_no_boxes_are_none() {
    assert_eq!(ids(&starts(&workflow("Empty", &[]))), Vec::<u32>::new());
}
