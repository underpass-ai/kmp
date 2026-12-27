use std::collections::{BTreeMap, BTreeSet};

use kmp_domain::{
    BundleRelationship, DECLARED_FROM_RELATE_METHOD, DimensionSelection, KmpBundle,
    MemoryRelationType, RelationSemanticClass, TemporalAxis, TemporalCoordinate, TemporalCursor,
    TemporalDirection, TemporalInterval, TemporalWindow,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::ApplicationError;

use super::{TemporalIncludeOptions, TemporalMemoryQuery, TemporalMemoryResult, VisualLabel};

pub const MAX_VISUAL_SOURCE_ENTRIES: usize = 65_536;
pub const MAX_VISUAL_PAGE_ENTRIES: usize = 2_048;
pub const MAX_VISUAL_BINS: usize = 512;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualLevelOfDetail {
    #[default]
    Atlas,
    Episode,
    Moment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualProjectionQuery {
    pub about: String,
    pub from: String,
    pub to: String,
    pub axis: TemporalAxis,
    pub dimensions: DimensionSelection,
    pub level_of_detail: VisualLevelOfDetail,
    pub bin_count: usize,
    pub page_entries: usize,
    pub cursor: Option<String>,
    pub depth: u32,
}

impl VisualProjectionQuery {
    /// The kernel read behind the projection. An instant on a recorded clock
    /// is in the range or it is not, so a read as of the range's end holds
    /// every candidate. Validity is an interval: as of the range's end, what
    /// held during the range and has since ended is gone, so that clock is
    /// read over the range itself and holds whatever overlaps it, as
    /// `kmp_time` does over the same period.
    pub fn temporal_query(&self) -> Result<TemporalMemoryQuery, ApplicationError> {
        let (direction, cursor, interval) = if self.axis == TemporalAxis::Validity {
            let range = TemporalInterval::new(Some(self.from.clone()), Some(self.to.clone()))
                .map_err(|error| ApplicationError::Validation(error.to_string()))?;
            (TemporalDirection::Rewind, None, Some(range))
        } else {
            let end = TemporalCursor::time(self.to.clone())?;
            (TemporalDirection::Goto, Some(end), None)
        };
        Ok(TemporalMemoryQuery {
            entry_selection: None,
            about: self.about.clone(),
            direction,
            axis: self.axis,
            cursor,
            interval,
            dimensions: self.dimensions.clone(),
            window: TemporalWindow::new(0, 0),
            limit_entries: Some(MAX_VISUAL_SOURCE_ENTRIES),
            include: TemporalIncludeOptions {
                dependencies: false,
                evidence: false,
                relations: true,
                raw_refs: false,
            },
            token_budget: 262_144,
            depth: self.depth.max(1),
            max_tier: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VisualRange {
    pub from: String,
    pub to: String,
}

/// One bin of one label: the lane is the key, the row inside it the value,
/// and a bin counts the entries standing in that pair whose position falls
/// in its span. A renderer that folds a lane sums its rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VisualBin {
    pub dimension: String,
    pub scope_id: String,
    pub from: String,
    pub to: String,
    pub total: usize,
    pub by_kind: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VisualCluster {
    pub dimension: String,
    pub scope_id: String,
    pub from: String,
    pub to: String,
    pub total: usize,
    pub refs: Vec<String>,
    pub by_kind: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VisualEntry {
    pub ref_id: String,
    pub kind: String,
    pub text: String,
    pub coordinates: Vec<TemporalCoordinateView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemporalCoordinateView {
    pub dimension: String,
    pub scope_id: String,
    pub occurred_at: Option<String>,
    pub observed_at: Option<String>,
    pub ingested_at: Option<String>,
    pub valid_from: Option<String>,
    pub valid_until: Option<String>,
    pub sequence: Option<u32>,
    pub rank: Option<u32>,
    /// How the label came to stand on the entry, when it was not the write:
    /// the method (`kmp_relabel`), the why, and who did it when.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivation: Option<String>,
}

impl From<&TemporalCoordinate> for TemporalCoordinateView {
    fn from(value: &TemporalCoordinate) -> Self {
        Self {
            dimension: value.dimension().to_string(),
            scope_id: value.scope_id().to_string(),
            occurred_at: value.occurred_at().map(ToString::to_string),
            observed_at: value.observed_at().map(ToString::to_string),
            ingested_at: value.ingested_at().map(ToString::to_string),
            valid_from: value.valid_from().map(ToString::to_string),
            valid_until: value.valid_until().map(ToString::to_string),
            sequence: value.sequence(),
            rank: value.rank(),
            method: value.origin().method().map(ToString::to_string),
            why: value.origin().rationale().map(ToString::to_string),
            motivation: value.origin().motivation().map(ToString::to_string),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VisualRelation {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clocks: Option<super::MemoryRelationClocks>,
    pub from: String,
    pub to: String,
    pub rel: String,
    pub class: String,
    pub why: Option<String>,
    pub evidence: Option<String>,
    pub confidence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VisualMetric {
    pub name: String,
    pub value: f64,
    pub unit: String,
    pub scope: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VisualProjectionPage {
    pub returned: usize,
    pub total: usize,
    pub has_more: bool,
    pub next_cursor: Option<String>,
}

/// What the projection read from, independent of the range it shows. A
/// projection reads at most [`MAX_VISUAL_SOURCE_ENTRIES`] entries, the newest
/// up to the range's end; these say how many there were and where the oldest
/// stands, so a renderer can offer the whole extent and say what it left out.
/// On the validity clock both count what overlaps the range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VisualSource {
    /// Entries on this clock, up to the range's end, that the selection
    /// matches.
    pub total: usize,
    /// How many of them, newest first, the projection read.
    pub read: usize,
    /// The earliest position on this clock among all `total` entries, also
    /// when the read left that entry out.
    pub earliest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VisualProjectionResult {
    pub contract: String,
    pub about: String,
    pub axis: TemporalAxisView,
    pub level_of_detail: VisualLevelOfDetail,
    pub range: VisualRange,
    pub bins: Vec<VisualBin>,
    pub clusters: Vec<VisualCluster>,
    pub entries: Vec<VisualEntry>,
    /// Distinct entries by kind across the selected range. Unlike bin and
    /// cluster aggregates, these totals never count one entry once per lane.
    pub by_kind: BTreeMap<String, usize>,
    pub relations: Vec<VisualRelation>,
    pub metrics: Vec<VisualMetric>,
    /// Every label the about holds, most used first, each with how many
    /// entries stand in it across all time and inside this range. Read
    /// before the read's own filter narrowed the bundle, so an empty label
    /// is listed as empty rather than left out.
    pub labels: Vec<VisualLabel>,
    pub included_dimensions: Vec<String>,
    pub missing_dimensions: Vec<String>,
    pub revision: u64,
    pub content_hash: String,
    pub page: VisualProjectionPage,
    pub source: VisualSource,
    pub truncated: bool,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TemporalAxisView {
    Default,
    Occurred,
    Observed,
    Ingested,
    Validity,
}

impl From<TemporalAxis> for TemporalAxisView {
    fn from(value: TemporalAxis) -> Self {
        match value {
            TemporalAxis::Default => Self::Default,
            TemporalAxis::Occurred => Self::Occurred,
            TemporalAxis::Observed => Self::Observed,
            TemporalAxis::Ingested => Self::Ingested,
            TemporalAxis::Validity => Self::Validity,
        }
    }
}

#[derive(Debug, Clone)]
struct PositionedEntry {
    entry: VisualEntry,
    position: i128,
    position_text: String,
    /// The labels the entry stands in, as (key, namespaced value) pairs.
    labels: BTreeSet<(String, String)>,
}

/// Bins, clusters and entries of one range, on one clock, one row per
/// label. `catalogue` is the about's labels as read before the dimension
/// filter, so the result lists a label that is empty here as empty.
pub fn build_visual_projection(
    query: &VisualProjectionQuery,
    temporal: TemporalMemoryResult,
    catalogue: Vec<VisualLabel>,
) -> Result<VisualProjectionResult, ApplicationError> {
    let from = timestamp_nanos(&query.from).ok_or_else(|| {
        ApplicationError::Validation("visual projection `from` is not a timestamp".to_string())
    })?;
    let to = timestamp_nanos(&query.to).ok_or_else(|| {
        ApplicationError::Validation("visual projection `to` is not a timestamp".to_string())
    })?;
    if to <= from {
        return Err(ApplicationError::Validation(
            "visual projection range requires `to` after `from`".to_string(),
        ));
    }
    let bin_count = query.bin_count.clamp(1, MAX_VISUAL_BINS);
    let page_entries = query.page_entries.clamp(1, MAX_VISUAL_PAGE_ENTRIES);
    let revision = temporal.source_bundle.metadata().revision;
    let content_hash = temporal.source_bundle.metadata().content_hash.clone();
    let selection_hash = selection_hash(query, revision, &content_hash);
    let offset = cursor_offset(query.cursor.as_deref(), &selection_hash)?;

    let missing_axis_entries = missing_axis_entries(&temporal, query);
    let mut positioned = temporal
        .traversal
        .entries()
        .iter()
        .filter_map(|entry| {
            let (position, position_text) = entry
                .coordinates()
                .iter()
                .filter_map(|coordinate| {
                    let value = axis_time(coordinate, query.axis)?;
                    let position = timestamp_nanos(value)?;
                    // The validity read returns intervals that overlap the
                    // range. One that began earlier, or whose beginning is
                    // not known, stands where the range starts: it held then.
                    if query.axis == TemporalAxis::Validity && !(from..to).contains(&position) {
                        return Some((from, query.from.clone()));
                    }
                    Some((position, value.to_string()))
                })
                .min_by_key(|(position, _)| *position)?;
            if position < from || position >= to {
                return None;
            }
            let labels = entry
                .coordinates()
                .iter()
                .map(|coordinate| {
                    (
                        coordinate.dimension().to_string(),
                        coordinate.scope_id().to_string(),
                    )
                })
                .collect();
            Some(PositionedEntry {
                entry: VisualEntry {
                    ref_id: entry.ref_id().to_string(),
                    kind: entry.kind().to_string(),
                    text: entry.text().to_string(),
                    coordinates: entry
                        .coordinates()
                        .iter()
                        .map(TemporalCoordinateView::from)
                        .collect(),
                },
                position,
                position_text,
                labels,
            })
        })
        .collect::<Vec<_>>();
    positioned.sort_by(|left, right| {
        left.position
            .cmp(&right.position)
            .then_with(|| left.entry.ref_id.cmp(&right.entry.ref_id))
    });

    let by_kind = positioned
        .iter()
        .fold(BTreeMap::new(), |mut counts, entry| {
            *counts.entry(entry.entry.kind.clone()).or_default() += 1;
            counts
        });
    let bins = visual_bins(&positioned, from, to, bin_count);
    let clusters = if query.level_of_detail == VisualLevelOfDetail::Episode {
        visual_clusters(&positioned, from, to, bin_count)
    } else {
        Vec::new()
    };
    let total = positioned.len();
    let end = offset.saturating_add(page_entries).min(total);
    let entries = if query.level_of_detail == VisualLevelOfDetail::Moment {
        positioned[offset.min(total)..end]
            .iter()
            .map(|entry| entry.entry.clone())
            .collect()
    } else {
        Vec::new()
    };
    let page_returned = if query.level_of_detail == VisualLevelOfDetail::Moment {
        entries.len()
    } else {
        total
    };
    let has_more = query.level_of_detail == VisualLevelOfDetail::Moment && end < total;
    let next_cursor = has_more.then(|| format!("kmp-visual-v1:{selection_hash}:{end}"));
    let page_refs = entries
        .iter()
        .map(|entry| entry.ref_id.clone())
        .collect::<BTreeSet<_>>();
    let relations = if query.level_of_detail == VisualLevelOfDetail::Moment {
        visual_relations(&temporal, &page_refs)
    } else {
        Vec::new()
    };
    let included_dimensions = positioned
        .iter()
        .flat_map(|entry| entry.labels.iter().map(|(dimension, _)| dimension.clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let labels = VisualLabel::counted(
        catalogue,
        positioned.iter().flat_map(|entry| entry.labels.iter()),
    );
    let causal = causal_relation_count(&relations);
    let relation_count = relations.len();
    let source_truncated = temporal.traversal.page().has_more();
    let missing = visual_missing(source_truncated, missing_axis_entries);
    // Without a cut, the read holds every entry up to the range's end, so
    // its earliest is the earliest; with one, the caller finds it apart.
    let source = VisualSource {
        total: temporal.traversal.page().total(),
        read: temporal.traversal.page().returned(),
        earliest: earliest_entry_position(&temporal.traversal, query.axis),
    };

    Ok(VisualProjectionResult {
        contract: "kmp.visual.projection.v1".to_string(),
        about: query.about.clone(),
        axis: query.axis.into(),
        level_of_detail: query.level_of_detail,
        range: VisualRange {
            from: query.from.clone(),
            to: query.to.clone(),
        },
        bins,
        clusters,
        entries,
        by_kind,
        relations,
        labels,
        metrics: vec![
            VisualMetric {
                name: "entry_count".to_string(),
                value: total as f64,
                unit: "entries".to_string(),
                scope: "selected_range".to_string(),
            },
            VisualMetric {
                name: "missing_axis_entries".to_string(),
                value: missing_axis_entries as f64,
                unit: "entries".to_string(),
                scope: "selected_source".to_string(),
            },
            VisualMetric {
                name: "relation_count".to_string(),
                value: relation_count as f64,
                unit: "relations".to_string(),
                scope: "selected_subgraph".to_string(),
            },
            VisualMetric {
                name: "causal_density".to_string(),
                value: ratio(causal, relation_count),
                unit: "ratio".to_string(),
                scope: "selected_subgraph".to_string(),
            },
        ],
        included_dimensions,
        missing_dimensions: temporal.traversal.missing_dimensions().to_vec(),
        revision,
        content_hash,
        page: VisualProjectionPage {
            returned: page_returned,
            total,
            has_more,
            next_cursor,
        },
        source,
        truncated: source_truncated || has_more,
        missing,
    })
}

fn missing_axis_entry(coordinates: &[TemporalCoordinate], axis: TemporalAxis) -> bool {
    !coordinates
        .iter()
        .any(|coordinate| axis_time(coordinate, axis).is_some())
}

fn missing_axis_entries(temporal: &TemporalMemoryResult, query: &VisualProjectionQuery) -> usize {
    let mut candidates = BTreeSet::new();
    let mut coordinates = BTreeMap::<String, Vec<TemporalCoordinate>>::new();
    for relationship in temporal.source_bundle.relationships() {
        if relationship.relationship_type() != "contains_entry" {
            continue;
        }
        let explanation = relationship.explanation();
        if !query.dimensions.includes_coordinate(
            explanation.dimension().unwrap_or_default(),
            explanation.scope_id().unwrap_or_default(),
        ) {
            continue;
        }
        candidates.insert(relationship.target_node_id().to_string());
        if let Ok(Some(coordinate)) = TemporalCoordinate::from_relation_explanation(explanation) {
            coordinates
                .entry(relationship.target_node_id().to_string())
                .or_default()
                .push(coordinate);
        }
    }
    candidates
        .into_iter()
        .filter(|ref_id| {
            missing_axis_entry(
                coordinates.get(ref_id).map_or(&[], Vec::as_slice),
                query.axis,
            )
        })
        .count()
}

fn visual_missing(source_truncated: bool, missing_axis_entries: usize) -> Vec<String> {
    let mut missing = Vec::new();
    if source_truncated {
        missing.push("visual_source_entries".to_string());
    }
    if missing_axis_entries > 0 {
        missing.push("temporal_positions".to_string());
    }
    missing
}

fn visual_bins(entries: &[PositionedEntry], from: i128, to: i128, count: usize) -> Vec<VisualBin> {
    let span = (to - from).max(1);
    let mut bins = BTreeMap::<(String, String, usize), (usize, BTreeMap<String, usize>)>::new();
    for entry in entries {
        let index = (((entry.position - from) * count as i128) / span)
            .clamp(0, count.saturating_sub(1) as i128) as usize;
        for (dimension, scope_id) in &entry.labels {
            let (total, by_kind) = bins
                .entry((dimension.clone(), scope_id.clone(), index))
                .or_default();
            *total += 1;
            *by_kind.entry(entry.entry.kind.clone()).or_default() += 1;
        }
    }
    bins.into_iter()
        .map(
            |((dimension, scope_id, index), (total, by_kind))| VisualBin {
                dimension,
                scope_id,
                from: nanos_timestamp(from + span * index as i128 / count as i128),
                to: nanos_timestamp(from + span * (index + 1) as i128 / count as i128),
                total,
                by_kind,
            },
        )
        .collect()
}

fn visual_clusters(
    entries: &[PositionedEntry],
    from: i128,
    to: i128,
    count: usize,
) -> Vec<VisualCluster> {
    let span = (to - from).max(1);
    let mut clusters = BTreeMap::<(String, String, usize), Vec<&PositionedEntry>>::new();
    for entry in entries {
        let index = (((entry.position - from) * count as i128) / span)
            .clamp(0, count.saturating_sub(1) as i128) as usize;
        for (dimension, scope_id) in &entry.labels {
            clusters
                .entry((dimension.clone(), scope_id.clone(), index))
                .or_default()
                .push(entry);
        }
    }
    clusters
        .into_iter()
        .map(|((dimension, scope_id, _), entries)| {
            let mut by_kind = BTreeMap::new();
            let mut refs = Vec::new();
            for entry in &entries {
                *by_kind.entry(entry.entry.kind.clone()).or_default() += 1;
                refs.push(entry.entry.ref_id.clone());
            }
            VisualCluster {
                dimension,
                scope_id,
                from: entries
                    .first()
                    .map(|entry| entry.position_text.clone())
                    .unwrap_or_default(),
                to: entries
                    .last()
                    .map(|entry| entry.position_text.clone())
                    .unwrap_or_default(),
                total: entries.len(),
                refs,
                by_kind,
            }
        })
        .collect()
}

fn visual_relations(
    temporal: &TemporalMemoryResult,
    refs: &BTreeSet<String>,
) -> Vec<VisualRelation> {
    temporal
        .source_bundle
        .relationships()
        .iter()
        .filter(|relation| {
            relation.explanation().semantic_class()
                != &kmp_domain::RelationSemanticClass::Structural
                && ((refs.contains(relation.source_node_id())
                    && refs.contains(relation.target_node_id()))
                    || (relation.relationship_type() == "supports"
                        && refs.contains(relation.target_node_id())))
        })
        .map(visual_relation)
        .collect()
}

fn visual_relation(relation: &BundleRelationship) -> VisualRelation {
    let explanation = relation.explanation();
    let clocks = super::MemoryRelationClocks {
        occurred_at: explanation.occurred_at().map(ToString::to_string),
        observed_at: explanation.observed_at().map(ToString::to_string),
        ingested_at: explanation.ingested_at().map(ToString::to_string),
        valid_from: explanation.valid_from().map(ToString::to_string),
        valid_until: explanation.valid_until().map(ToString::to_string),
    };
    VisualRelation {
        clocks: (clocks != Default::default()).then_some(clocks),
        from: relation.source_node_id().to_string(),
        to: relation.target_node_id().to_string(),
        rel: relation.relationship_type().to_string(),
        class: relation.explanation().semantic_class().as_str().to_string(),
        why: relation.explanation().rationale().map(ToString::to_string),
        evidence: relation.explanation().evidence().map(ToString::to_string),
        confidence: relation.explanation().confidence().map(ToString::to_string),
        method: relation.explanation().method().map(ToString::to_string),
    }
}

/// Keep the writer's stored declaration before dimension filtering drops
/// its foreign endpoint. This does not fetch or admit that endpoint.
pub(super) fn declared_equivalences(bundle: &KmpBundle) -> Vec<VisualRelation> {
    bundle
        .relationships()
        .iter()
        .filter(|relation| {
            let proof = relation.explanation();
            MemoryRelationType::new(relation.relationship_type())
                .is_ok_and(|kind| kind.may_cross_abouts())
                && proof.semantic_class() == &RelationSemanticClass::Evidential
                && proof
                    .method()
                    .is_some_and(|method| method.starts_with(DECLARED_FROM_RELATE_METHOD))
                && proof.rationale().is_some_and(|why| !why.trim().is_empty())
                && proof
                    .evidence()
                    .is_some_and(|evidence| !evidence.trim().is_empty())
        })
        .map(visual_relation)
        .collect()
}

pub(super) fn include_owned_declarations(
    projection: &mut VisualProjectionResult,
    declarations: Vec<VisualRelation>,
) {
    let refs: BTreeSet<_> = projection
        .entries
        .iter()
        .map(|entry| entry.ref_id.as_str())
        .collect();
    let mut keys: BTreeSet<_> = projection
        .relations
        .iter()
        .map(|edge| (edge.from.clone(), edge.rel.clone(), edge.to.clone()))
        .collect();
    for relation in declarations {
        if refs.contains(relation.from.as_str())
            && keys.insert((
                relation.from.clone(),
                relation.rel.clone(),
                relation.to.clone(),
            ))
        {
            projection.relations.push(relation);
        }
    }
    for metric in &mut projection.metrics {
        match metric.name.as_str() {
            "relation_count" => metric.value = projection.relations.len() as f64,
            "causal_density" => {
                metric.value = ratio(
                    causal_relation_count(&projection.relations),
                    projection.relations.len(),
                )
            }
            _ => {}
        }
    }
}

/// The earliest position on `axis` among a traversal's entries, as stored.
pub(super) fn earliest_entry_position(
    traversal: &kmp_domain::TemporalTraversalResult,
    axis: TemporalAxis,
) -> Option<String> {
    traversal
        .entries()
        .iter()
        .flat_map(|entry| entry.coordinates())
        .filter_map(|coordinate| {
            let value = axis_time(coordinate, axis)?;
            Some((timestamp_nanos(value)?, value))
        })
        .min_by_key(|(position, _)| *position)
        .map(|(_, value)| value.to_string())
}

fn axis_time(coordinate: &TemporalCoordinate, axis: TemporalAxis) -> Option<&str> {
    match axis {
        TemporalAxis::Default => coordinate
            .occurred_at()
            .or(coordinate.valid_from())
            .or(coordinate.observed_at())
            .or(coordinate.ingested_at()),
        TemporalAxis::Occurred => coordinate.occurred_at(),
        TemporalAxis::Observed => coordinate.observed_at(),
        TemporalAxis::Ingested => coordinate.ingested_at(),
        TemporalAxis::Validity => coordinate.valid_from().or(coordinate.valid_until()),
    }
}

fn selection_hash(query: &VisualProjectionQuery, revision: u64, content_hash: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(query.about.as_bytes());
    hasher.update(query.from.as_bytes());
    hasher.update(query.to.as_bytes());
    hasher.update(format!("{:?}", query.axis).as_bytes());
    hasher.update(format!("{:?}", query.dimensions).as_bytes());
    hasher.update(format!("{:?}", query.level_of_detail).as_bytes());
    hasher.update(query.bin_count.to_le_bytes());
    hasher.update(revision.to_le_bytes());
    hasher.update(content_hash.as_bytes());
    format!("{:x}", hasher.finalize())[..24].to_string()
}

fn cursor_offset(cursor: Option<&str>, selection_hash: &str) -> Result<usize, ApplicationError> {
    let Some(cursor) = cursor else {
        return Ok(0);
    };
    let mut parts = cursor.split(':');
    let valid = parts.next() == Some("kmp-visual-v1")
        && parts.next() == Some(selection_hash)
        && parts.clone().count() == 1;
    let offset = parts.next().and_then(|value| value.parse::<usize>().ok());
    if !valid || offset.is_none() {
        return Err(ApplicationError::Validation(
            "visual projection cursor is malformed or belongs to another selection".to_string(),
        ));
    }
    Ok(offset.unwrap_or_default())
}

fn ratio(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

fn causal_relation_count(relations: &[VisualRelation]) -> usize {
    relations
        .iter()
        .filter(|relation| relation.class == "causal")
        .count()
}

fn timestamp_nanos(value: &str) -> Option<i128> {
    if let Some(value) = value.strip_prefix("unix:") {
        let (seconds, nanos) = value.split_once(':')?;
        let seconds = seconds.parse::<i128>().ok()? - 100_000_000_000i128;
        let nanos = nanos.parse::<i128>().ok()?;
        return Some(seconds * 1_000_000_000 + nanos);
    }
    basic_rfc3339_nanos(value)
}

fn nanos_timestamp(value: i128) -> String {
    let seconds = value.div_euclid(1_000_000_000);
    let nanos = value.rem_euclid(1_000_000_000);
    format!("unix:{:012}:{:09}", seconds + 100_000_000_000i128, nanos)
}

fn basic_rfc3339_nanos(value: &str) -> Option<i128> {
    let value = value.trim();
    if value.len() < 20 {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<i64> { value.get(from..to)?.parse().ok() };
    let year = number(0, 4)?;
    let month = number(5, 7)?;
    let day = number(8, 10)?;
    let hour = number(11, 13)?;
    let minute = number(14, 16)?;
    let second = number(17, 19)?;
    if value.get(4..5)? != "-"
        || value.get(7..8)? != "-"
        || value.get(10..11)? != "T"
        || value.get(13..14)? != ":"
        || value.get(16..17)? != ":"
    {
        return None;
    }
    // A field out of its range is not a date the calendar can place:
    // `0000-00-00` used to read as a day in the year -1.
    if !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
        || [year, month, day, hour, minute, second]
            .iter()
            .any(|field| *field < 0)
    {
        return None;
    }
    let tail = value.get(19..)?;
    let timezone_start = tail
        .char_indices()
        .find_map(|(index, character)| matches!(character, 'Z' | '+' | '-').then_some(index))?;
    let fraction = tail.get(..timezone_start)?;
    let timezone = tail.get(timezone_start..)?;
    let nanos = match fraction.strip_prefix('.') {
        Some(digits) if !digits.is_empty() && digits.len() <= 9 => {
            let padded = format!("{digits:0<9}");
            padded.parse::<i128>().ok()?
        }
        None if fraction.is_empty() => 0,
        _ => return None,
    };
    let offset_seconds = match timezone {
        "Z" => 0,
        offset if offset.len() == 6 && offset.get(3..4) == Some(":") => {
            let sign = match offset.get(..1)? {
                "+" => 1,
                "-" => -1,
                _ => return None,
            };
            let hours = offset.get(1..3)?.parse::<i64>().ok()?;
            let minutes = offset.get(4..6)?.parse::<i64>().ok()?;
            if hours > 23 || minutes > 59 {
                return None;
            }
            sign * (hours * 3_600 + minutes * 60)
        }
        _ => return None,
    };
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second
        - offset_seconds;
    Some(seconds as i128 * 1_000_000_000 + nanos)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use kmp_domain::{
        BundleMetadata, BundleNode, BundleRelationship, CaseId, KmpBundle, RelationExplanation,
        RelationSemanticClass, Role, TemporalMemoryTraversal, TemporalTraversalRequest,
        TemporalWindow,
    };
    use std::collections::BTreeMap;

    #[test]
    fn a_timestamp_with_a_field_out_of_range_is_not_a_timestamp() {
        assert!(timestamp_nanos("2026-02-28T23:59:59Z").is_some());
        assert!(timestamp_nanos("2024-02-29T00:00:00Z").is_some());
        for broken in [
            "0000-00-00T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-02-29T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:60:00Z",
            "2026-01--1T00:00:00Z",
        ] {
            assert!(timestamp_nanos(broken).is_none(), "{broken}");
        }
    }

    #[test]
    fn sortable_and_rfc3339_timestamps_share_one_coordinate_space() {
        assert_eq!(
            timestamp_nanos("2026-08-27T12:00:00Z"),
            timestamp_nanos("unix:101787832000:000000000")
        );
        assert_eq!(
            timestamp_nanos("2026-08-27T14:00:00.125+02:00"),
            timestamp_nanos("unix:101787832000:125000000")
        );
    }

    #[test]
    fn projection_cursor_is_bound_to_its_selection() {
        assert_eq!(cursor_offset(None, "abc").expect("first page"), 0);
        assert_eq!(
            cursor_offset(Some("kmp-visual-v1:abc:12"), "abc").expect("same selection"),
            12
        );
        assert!(cursor_offset(Some("kmp-visual-v1:def:12"), "abc").is_err());
    }

    #[test]
    fn visual_causal_density_does_not_count_other_explanatory_classes() {
        let relation = |class: &str| VisualRelation {
            clocks: None,
            from: "a".to_string(),
            to: "b".to_string(),
            rel: "rel".to_string(),
            class: class.to_string(),
            why: None,
            evidence: None,
            confidence: None,
            method: None,
        };
        let relations = [
            relation("causal"),
            relation("evidential"),
            relation("motivational"),
        ];

        assert_eq!(causal_relation_count(&relations), 1);
    }

    #[test]
    fn missing_axis_entry_is_reported_without_using_another_clock() {
        let observed_only =
            TemporalCoordinate::cursor_time("2026-08-27T12:00:00Z", TemporalAxis::Observed)
                .expect("coordinate");
        let occurred =
            TemporalCoordinate::cursor_time("2026-08-27T12:00:00Z", TemporalAxis::Occurred)
                .expect("coordinate");

        assert!(missing_axis_entry(
            std::slice::from_ref(&observed_only),
            TemporalAxis::Occurred
        ));
        assert!(!missing_axis_entry(
            std::slice::from_ref(&observed_only),
            TemporalAxis::Observed
        ));
        assert!(!missing_axis_entry(
            &[observed_only, occurred],
            TemporalAxis::Occurred
        ));
    }

    #[test]
    fn visual_missing_keeps_source_truncation_and_axis_gap_distinct() {
        assert_eq!(
            visual_missing(true, 2),
            vec!["visual_source_entries", "temporal_positions"]
        );
        assert_eq!(visual_missing(false, 0), Vec::<String>::new());
    }

    /// V-06: a read capped to the newest entries still finds the oldest
    /// one, by one forward step from before any time the kernel holds.
    #[test]
    fn the_earliest_entry_is_found_past_a_capped_read() {
        let node =
            |id: &str| BundleNode::new(id, "memory", id, id, "ACTIVE", vec![], BTreeMap::new());
        let edge = |id: &str, occurred: &str| {
            let explanation = RelationExplanation::new(RelationSemanticClass::Structural)
                .with_dimension("lane")
                .with_scope_id("scope")
                .with_occurred_at(occurred);
            BundleRelationship::new("scope", id, "contains_entry", explanation)
        };
        let bundle = KmpBundle::new(
            CaseId::new("about").expect("about"),
            Role::new("memory").expect("role"),
            node("about"),
            vec![node("scope"), node("old"), node("middle"), node("new")],
            vec![
                edge("old", "2026-01-01T00:00:00Z"),
                edge("middle", "2026-05-01T00:00:00Z"),
                edge("new", "2026-08-01T00:00:00Z"),
            ],
            vec![],
            BundleMetadata::initial("visual-test"),
        )
        .expect("bundle");
        let capped = TemporalTraversalRequest::new(
            TemporalDirection::Goto,
            TemporalCursor::time("2026-09-01T00:00:00Z").expect("cursor"),
        )
        .with_axis(TemporalAxis::Occurred)
        .with_limit_entries(1)
        .expect("limit");
        let read = TemporalMemoryTraversal::traverse(&bundle, &capped).expect("capped read");
        assert_eq!((read.page().returned(), read.page().total()), (1, 3));
        assert_eq!(
            earliest_entry_position(&read, TemporalAxis::Occurred).as_deref(),
            Some("2026-08-01T00:00:00Z"),
            "the capped read only holds the newest"
        );
        let forward = TemporalTraversalRequest::new(
            TemporalDirection::Forward,
            TemporalCursor::time("0000-01-01T00:00:00Z").expect("cursor"),
        )
        .with_axis(TemporalAxis::Occurred)
        .with_limit_entries(1)
        .expect("limit");
        let first = TemporalMemoryTraversal::traverse(&bundle, &forward).expect("forward step");
        assert_eq!(
            earliest_entry_position(&first, TemporalAxis::Occurred).as_deref(),
            Some("2026-01-01T00:00:00Z")
        );
    }

    /// Validity is an interval: a window shows what held during any part of
    /// it, also what ended before the window did.
    #[test]
    fn the_validity_clock_shows_every_interval_that_overlaps_the_range() {
        let node =
            |id: &str| BundleNode::new(id, "memory", id, id, "ACTIVE", vec![], BTreeMap::new());
        let edge = |id: &str, from: Option<&str>, until: Option<&str>| {
            let mut explanation = RelationExplanation::new(RelationSemanticClass::Structural)
                .with_dimension("lane")
                .with_scope_id("scope");
            if let Some(value) = from {
                explanation = explanation.with_valid_from(value);
            }
            if let Some(value) = until {
                explanation = explanation.with_valid_until(value);
            }
            BundleRelationship::new("scope", id, "contains_entry", explanation)
        };
        let intervals = [
            (
                "ended-inside",
                Some("2026-08-05T00:00:00Z"),
                Some("2026-08-20T00:00:00Z"),
            ),
            (
                "began-before",
                Some("2026-07-01T00:00:00Z"),
                Some("2026-08-10T00:00:00Z"),
            ),
            ("still-open", Some("2026-07-15T00:00:00Z"), None),
            ("end-only", None, Some("2026-08-15T00:00:00Z")),
            (
                "ended-before",
                Some("2026-06-01T00:00:00Z"),
                Some("2026-08-01T00:00:00Z"),
            ),
            ("begins-after", Some("2026-09-01T00:00:00Z"), None),
        ];
        let mut nodes = vec![node("scope")];
        nodes.extend(intervals.iter().map(|(id, _, _)| node(id)));
        let edges = intervals
            .iter()
            .map(|(id, from, until)| edge(id, *from, *until))
            .collect();
        let bundle = KmpBundle::new(
            CaseId::new("about").expect("about"),
            Role::new("memory").expect("role"),
            node("about"),
            nodes,
            edges,
            vec![],
            BundleMetadata::initial("visual-test"),
        )
        .expect("bundle");
        let query = VisualProjectionQuery {
            about: "about".to_string(),
            from: "2026-08-01T00:00:00Z".to_string(),
            to: "2026-09-01T00:00:00Z".to_string(),
            axis: TemporalAxis::Validity,
            dimensions: DimensionSelection::all(),
            level_of_detail: VisualLevelOfDetail::Moment,
            bin_count: 31,
            page_entries: 20,
            cursor: None,
            depth: 1,
        };
        let read = query.temporal_query().expect("a read over the range");
        let request = TemporalTraversalRequest::new(read.direction, read.cursor)
            .with_axis(read.axis)
            .with_interval(read.interval.expect("validity reads an interval"))
            .with_limit_entries(read.limit_entries.expect("bounded"))
            .expect("limit");
        let traversal = TemporalMemoryTraversal::traverse(&bundle, &request).expect("traversal");
        let result = build_visual_projection(
            &query,
            TemporalMemoryResult {
                traversal,
                source_bundle: bundle,
                include: TemporalIncludeOptions::default(),
            },
            vec![],
        )
        .expect("projection");

        let refs: Vec<_> = result.entries.iter().map(|e| e.ref_id.as_str()).collect();
        assert_eq!(
            refs,
            ["began-before", "still-open", "ended-inside", "end-only"],
            "in the order they come to hold inside the range"
        );
        assert_eq!((result.page.total, result.source.total), (4, 4));
        assert_eq!(
            result.bins[0].total, 2,
            "what already held stands where the range starts"
        );
        assert_eq!(
            result.entries[0].coordinates[0].valid_from.as_deref(),
            Some("2026-07-01T00:00:00Z"),
            "and keeps the start it was recorded with"
        );

        let backwards = VisualProjectionQuery {
            to: query.from.clone(),
            ..query
        };
        assert!(matches!(
            backwards.temporal_query(),
            Err(ApplicationError::Validation(_))
        ));
    }

    #[test]
    fn projection_counts_missing_axis_entries_and_keeps_range_entries() {
        let node =
            |id: &str| BundleNode::new(id, "memory", id, id, "ACTIVE", vec![], BTreeMap::new());
        let edge = |id: &str, occurred: Option<&str>, observed: Option<&str>| {
            let mut explanation = RelationExplanation::new(RelationSemanticClass::Structural)
                .with_dimension("lane")
                .with_scope_id("scope");
            if let Some(value) = occurred {
                explanation = explanation.with_occurred_at(value);
            }
            if let Some(value) = observed {
                explanation = explanation.with_observed_at(value);
            }
            BundleRelationship::new("scope", id, "contains_entry", explanation)
        };
        let bundle = KmpBundle::new(
            CaseId::new("about").expect("about"),
            Role::new("memory").expect("role"),
            node("about"),
            vec![
                node("scope"),
                node("observed"),
                node("inside"),
                node("outside"),
            ],
            vec![
                edge("observed", None, Some("2026-08-15T00:00:00Z")),
                edge("inside", Some("2026-08-15T00:00:00Z"), None),
                edge("outside", Some("2026-07-15T00:00:00Z"), None),
            ],
            vec![],
            BundleMetadata::initial("visual-test"),
        )
        .expect("bundle");
        let request = TemporalTraversalRequest::new(
            TemporalDirection::Goto,
            TemporalCursor::time("2026-09-01T00:00:00Z").expect("cursor"),
        )
        .with_axis(TemporalAxis::Occurred)
        .with_window(TemporalWindow::new(20, 20));
        let traversal = TemporalMemoryTraversal::traverse(&bundle, &request).expect("traversal");
        let temporal = TemporalMemoryResult {
            traversal,
            source_bundle: bundle,
            include: TemporalIncludeOptions::default(),
        };
        let query = VisualProjectionQuery {
            about: "about".to_string(),
            from: "2026-08-01T00:00:00Z".to_string(),
            to: "2026-09-01T00:00:00Z".to_string(),
            axis: TemporalAxis::Occurred,
            dimensions: DimensionSelection::all(),
            level_of_detail: VisualLevelOfDetail::Moment,
            bin_count: 4,
            page_entries: 20,
            cursor: None,
            depth: 1,
        };
        let result = build_visual_projection(&query, temporal, vec![]).expect("projection");

        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.entries[0].ref_id, "inside");
        assert_eq!(result.page.total, 1);
        assert_eq!(result.missing, vec!["temporal_positions"]);
        let missing = result
            .metrics
            .iter()
            .find(|metric| metric.name == "missing_axis_entries")
            .expect("missing metric");
        assert_eq!(missing.value, 1.0);
        assert_eq!(missing.scope, "selected_source");
    }
}
