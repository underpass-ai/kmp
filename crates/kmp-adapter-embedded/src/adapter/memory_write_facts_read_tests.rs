//! What a write costs per label its about holds: a canonical label answers
//! from its ref, and only a target that is not one has its node read.

use std::collections::BTreeMap;

use kmp_domain::{
    MemoryDimensionIdentity, NodeProjection, NodeRelationProjection, ProjectionMutation,
    RelationExplanation, RelationSemanticClass,
};

use super::*;
use crate::adapter::engine::Engine;
use crate::adapter::engine::sqlite::SqliteEngine;
use crate::adapter::projection_write::apply_mutations_in_transaction;

const ABOUT: &str = "project:labels";

fn node(id: &str, kind: &str, properties: BTreeMap<String, String>) -> ProjectionMutation {
    ProjectionMutation::UpsertNode(NodeProjection {
        node_id: id.into(),
        node_kind: kind.into(),
        title: id.into(),
        summary: String::new(),
        status: "ACTIVE".into(),
        labels: Vec::new(),
        properties,
        provenance: None,
    })
}

fn dimension(id: &str, kind: &str) -> [ProjectionMutation; 2] {
    [
        node(
            id,
            MEMORY_DIMENSION_KIND,
            BTreeMap::from([("dimension_kind".to_string(), kind.to_string())]),
        ),
        held(id),
    ]
}

fn held(id: &str) -> ProjectionMutation {
    ProjectionMutation::UpsertNodeRelation(Box::new(NodeRelationProjection {
        source_node_id: ABOUT.into(),
        target_node_id: id.into(),
        relation_type: HAS_DIMENSION.into(),
        explanation: RelationExplanation::new(RelationSemanticClass::Structural),
    }))
}

fn label(about: &str, key: &str, value: &str) -> String {
    MemoryDimensionIdentity::new(about, key, value)
        .expect("identity")
        .node_id()
}

fn store(mutations: Vec<ProjectionMutation>) -> (tempfile::TempDir, SqliteEngine) {
    let dir = tempfile::tempdir().expect("temp dir");
    let engine = SqliteEngine::open_file(&dir.path().join("kernel.sqlite3")).expect("engine opens");
    let mut tx = engine.begin_write().expect("write transaction");
    let anchored = std::iter::once(node(ABOUT, "memory_anchor", BTreeMap::new()))
        .chain(mutations)
        .collect();
    apply_mutations_in_transaction(tx.as_mut(), anchored).expect("mutations apply");
    tx.commit().expect("commit");
    (dir, engine)
}

fn facts(engine: &SqliteEngine) -> Result<MemoryWriteFacts, PortError> {
    let tx = engine.begin_read().expect("read transaction");
    read(tx.as_ref(), &MemoryWriteFactsRequest::new(ABOUT))
}

fn spoil(engine: &SqliteEngine, id: &str) {
    let mut tx = engine.begin_write().expect("write transaction");
    tx.insert(Table::Nodes, Key::Str(id), b"not a node record")
        .expect("overwrite");
    tx.commit().expect("commit");
}

#[test]
fn a_canonical_label_is_answered_without_reading_its_node() {
    let labels = [
        ("execution_id", "exec-1"),
        ("alias", "Nébula Cache / west"),
        ("team", "storage"),
    ]
    .map(|(key, value)| (label(ABOUT, key, value), key));
    let (_dir, engine) = store(
        labels
            .iter()
            .flat_map(|(id, key)| dimension(id, key))
            .collect(),
    );
    let read_from_nodes = labels
        .iter()
        .map(|(id, key)| (id.clone(), Some(key.to_string())))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(facts(&engine).expect("facts").dimensions, read_from_nodes);

    // Unreadable nodes change nothing: none of them is opened.
    for (id, _) in &labels {
        spoil(&engine, id);
    }
    assert_eq!(facts(&engine).expect("facts").dimensions, read_from_nodes);
}

#[test]
fn a_target_that_is_not_a_label_of_this_about_is_still_read() {
    let foreign = label("project:other", "team", "storage");
    let legacy = "about:project:labels:dimension:neb";
    let entry = "project:labels:entry";
    let mut mutations = Vec::new();
    mutations.extend(dimension(&foreign, "team"));
    mutations.extend(dimension(legacy, "alias"));
    mutations.extend([node(entry, "observation", BTreeMap::new()), held(entry)]);
    let (_dir, engine) = store(mutations);

    assert_eq!(
        facts(&engine).expect("facts").dimensions,
        BTreeMap::from([
            (foreign, Some("team".to_string())),
            (legacy.to_string(), Some("alias".to_string())),
        ]),
        "an entry held by `has_dimension` is not a dimension"
    );

    spoil(&engine, legacy);
    assert!(
        facts(&engine).is_err(),
        "a legacy ref is judged by its node"
    );
}

#[test]
fn every_page_of_labels_is_answered() {
    let count = PAGE as usize * 2 + 3;
    let (_dir, engine) = store(
        (0..count)
            .flat_map(|n| {
                dimension(
                    &label(ABOUT, "execution_id", &format!("exec-{n}")),
                    "execution_id",
                )
            })
            .collect(),
    );
    assert_eq!(facts(&engine).expect("facts").dimensions.len(), count);
}
