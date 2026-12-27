//! Import fail-fast paths: every malformed bundle is rejected explicitly.

use kmp_adapter_embedded::EmbeddedKernelStore;
use kmp_application::projection_mutations_for_context_event;
use kmp_domain::{ContextEventStore, ContextUpdatedEvent, PortError};

async fn expect_import_error(bundle: &str, needle: &str) {
    let dir = tempfile::tempdir().expect("dir");
    let store = EmbeddedKernelStore::open(dir.path()).expect("opens");
    let error = store
        .import_bundle(bundle, projection_mutations_for_context_event)
        .await
        .expect_err("malformed bundle must be rejected");
    assert!(
        error.to_string().contains(needle),
        "expected `{needle}` in `{error}`"
    );
}

#[tokio::test]
async fn empty_bundle_is_rejected() {
    expect_import_error("", "missing header").await;
}

#[tokio::test]
async fn unknown_bundle_format_is_rejected() {
    expect_import_error(
        r#"{"bundle_format":99,"event_format":2,"event_count":0,"kernel_version":"x"}"#,
        "bundle format 99",
    )
    .await;
}

#[tokio::test]
async fn mismatched_event_format_is_rejected() {
    expect_import_error(
        r#"{"bundle_format":3,"event_format":99,"event_count":0,"kernel_version":"x"}"#,
        "event format 99",
    )
    .await;
}

#[tokio::test]
async fn wrong_event_count_is_rejected() {
    expect_import_error(
        r#"{"bundle_format":3,"event_format":2,"event_count":3,"kernel_version":"x"}"#,
        "declares 3 events but 0",
    )
    .await;
}

#[tokio::test]
async fn corrupt_event_line_is_rejected() {
    let bundle = concat!(
        r#"{"bundle_format":3,"event_format":2,"event_count":1,"kernel_version":"x"}"#,
        "\n",
        "not-json"
    );
    expect_import_error(bundle, "could not decode bundle event").await;
}

/// An import that stops half way leaves the store as it found it, so the same
/// bundle can be brought in again. It used to keep the events without their
/// projections: every read said nothing had been written, and no import could
/// repair it.
#[tokio::test]
async fn an_import_cut_short_leaves_nothing_behind() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let source_dir = tempfile::tempdir().expect("dir");
    let source = EmbeddedKernelStore::open(source_dir.path()).expect("opens");
    for revision in 0..5 {
        source
            .append(event(revision), revision)
            .await
            .expect("append");
    }
    let bundle = source.export_bundle().await.expect("bundle");

    let dir = tempfile::tempdir().expect("dir");
    let store = EmbeddedKernelStore::open(dir.path()).expect("opens");
    let seen = AtomicUsize::new(0);
    let stopped = store
        .import_bundle(&bundle, move |event| {
            if seen.fetch_add(1, Ordering::SeqCst) == 3 {
                return Err(PortError::Unavailable("cut short".to_string()));
            }
            projection_mutations_for_context_event(event)
        })
        .await
        .expect_err("the import stops");
    assert!(stopped.to_string().contains("cut short"), "{stopped}");
    assert_eq!(store.event_log_stats().await.expect("stats").0, 0);

    let report = store
        .import_bundle(&bundle, projection_mutations_for_context_event)
        .await
        .expect("the same bundle comes in whole");
    assert_eq!(report.events_imported, 5);
    assert_eq!(report.rebuild.events_replayed, 5);
}

fn event(revision: u64) -> ContextUpdatedEvent {
    ContextUpdatedEvent {
        root_node_id: "project:cut".to_string(),
        role: "memory".to_string(),
        revision: revision + 1,
        content_hash: format!("hash-{revision}"),
        changes: Vec::new(),
        idempotency_key: Some(format!("cut:{revision}")),
        logical_digest: None,
        requested_by: None,
        occurred_at: std::time::UNIX_EPOCH + std::time::Duration::from_secs(revision + 1),
    }
}
