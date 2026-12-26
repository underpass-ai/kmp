//! What the plan keeps and what it yields first: cited proof over capped
//! selections, and the catalogue head before the rest of the catalogue.

use std::collections::BTreeSet;

use kmp_proto::v1beta1::MemoryLabel;
use serde_json::json;

use super::budget::ProjectionBudget;
use super::plan::ProjectionPlan;
use super::response_value::{ask_value, wake_value};
use super::test_support::{
    fixture, labels_fixture, projected, typed_ask_fixture, typed_wake_fixture,
    wake_request_with_bytes,
};
use super::typed_recall::project_wake_response;

#[test]
fn cited_evidence_survives_max_entries_even_when_it_is_not_first() {
    let mut packet = fixture();
    packet["proof"]["evidence"]
        .as_array_mut()
        .expect("evidence")
        .reverse();
    let output = projected(
        packet,
        json!({
            "about": "project:kmp",
            "question": "What is current?",
            "budget": {
                "tokens": 10_000,
                "max_bytes": 20_000,
                "detail": "full",
                "max_entries": 1
            }
        }),
    );

    let evidence = output["proof"]["evidence"].as_array().expect("evidence");
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0]["id"], "evidence:a");
    assert_eq!(output["projection"]["selection_omitted"], 1);
}

#[test]
fn under_a_tight_budget_the_labels_yield_before_the_cited_proof() {
    let mut response = typed_wake_fixture(4);
    response.labels = labels_fixture(60);
    let cited = response
        .wake
        .as_ref()
        .map(|wake| {
            wake.causal_spine
                .iter()
                .flat_map(|claim| claim.evidence_refs.clone())
                .collect::<BTreeSet<_>>()
        })
        .unwrap_or_default();

    let generous = project_wake_response(response.clone(), &wake_request_with_bytes(60_000))
        .expect("generous projection");
    assert_eq!(
        generous.labels.len(),
        60,
        "a generous budget keeps the whole catalogue"
    );

    let tight =
        project_wake_response(response, &wake_request_with_bytes(4_000)).expect("tight projection");
    assert!(
        !tight.labels.is_empty() && tight.labels.len() < 60,
        "a tight budget keeps the head of the catalogue and drops the tail, kept {}",
        tight.labels.len()
    );
    assert_eq!(
        tight.labels[0].value, "underpass-ai-kmp-000",
        "the catalogue keeps its own order under the budget"
    );
    let retained = tight
        .proof
        .as_ref()
        .map(|proof| {
            proof
                .evidence
                .iter()
                .map(|item| item.id.clone())
                .collect::<BTreeSet<_>>()
        })
        .unwrap_or_default();
    assert!(
        cited.is_subset(&retained),
        "the cited proof survives the budget the catalogue yielded to"
    );
    assert_eq!(
        tight
            .projection
            .as_ref()
            .map(|projection| projection.core_text_shortened),
        Some(false),
        "no word of the core is shortened to make room for a label"
    );
    assert_eq!(
        tight
            .projection
            .as_ref()
            .and_then(|projection| projection.page.as_ref())
            .map(|page| page.has_more),
        Some(true),
        "dropping labels is reported as pending expansion"
    );
}

#[test]
fn run_ids_page_after_the_memories_at_every_detail_and_none_is_excluded() {
    let mut response = typed_wake_fixture(24);
    response.labels = labels_fixture(12);
    response
        .labels
        .extend(labels_fixture(40).into_iter().map(|label| MemoryLabel {
            key: "execution".to_string(),
            entries: 1,
            ..label
        }));
    for detail in ["compact", "balanced", "full"] {
        let arguments = json!({"budget": {"max_bytes": 60_000, "detail": detail}});
        let budget = ProjectionBudget::from_arguments(&arguments, 2_400).expect("budget");
        let plan = ProjectionPlan::build(wake_value(&response), &budget);
        let served = plan
            .items
            .iter()
            .filter(|item| item.min_detail <= budget.detail)
            .collect::<Vec<_>>();
        let (memories, run_ids) = served.split_at(served.len() - 40);
        assert!(
            run_ids.iter().all(|item| item.value["key"] == "execution"),
            "{detail}: the run ids close the packet"
        );
        assert_eq!(
            memories
                .iter()
                .filter(|item| item.value["key"] == "task")
                .count(),
            12,
            "{detail}: a label to reuse keeps its place"
        );
    }
}

/// A store rich in links keeps room on the page for the memories ranked next:
/// ahead of them go only the hops that touch what the answer cites.
#[test]
fn an_ask_pages_the_links_of_what_it_cites_before_the_other_links() {
    let mut packet = fixture();
    packet["proof"]["path"] = json!([
        {"from": "claim:x", "to": "claim:y", "rel": "depends_on", "class": "causal", "why": "another matter"},
        {"from": "claim:a", "to": "claim:z", "rel": "triggers", "class": "causal", "why": "about the answer"}
    ]);
    let order = |value| {
        let budget = ProjectionBudget::from_arguments(&json!({}), 2_400).expect("budget");
        ProjectionPlan::build(value, &budget)
            .items
            .iter()
            .filter_map(|item| {
                item.value
                    .get("why")
                    .or_else(|| item.value.get("id"))
                    .and_then(serde_json::Value::as_str)
                    .map(ToString::to_string)
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(
        order(packet),
        ["about the answer", "evidence:b", "another matter"]
    );
}

#[test]
fn cached_item_lengths_match_exact_json_for_ranked_and_label_keys() {
    let arguments = json!({"budget": {"max_bytes": 60_000, "detail": "full"}});
    let budget = ProjectionBudget::from_arguments(&arguments, 2_400).expect("budget");
    let ask = ProjectionPlan::build(ask_value(&typed_ask_fixture(24)), &budget);
    let mut wake = typed_wake_fixture(24);
    wake.labels = labels_fixture(60);
    let wake = ProjectionPlan::build(wake_value(&wake), &budget);

    for item in ask.items.iter().chain(&wake.items) {
        assert_eq!(
            item.serialized_len(),
            serde_json::to_vec(&item.value)
                .expect("projection item JSON")
                .len()
        );
    }
}
