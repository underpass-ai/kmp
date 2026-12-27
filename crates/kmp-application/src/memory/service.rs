use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kmp_domain::{
    AuthorNodeCard, BundleNode, BundleRelationship, ContextEventStore, DimensionScopeMode,
    DimensionSelection, DimensionSelectionMode, EntryLabels, GraphNeighborhoodReader, KmpBundle,
    KmpMode, LabelSelector, MemoryAboutIndexReader, MemoryDimensionIdentity, MemoryRelationType,
    NodeCard, NodeCardRejection, NodeCardStore, NodeDetailReader, NodeRelationshipReader,
    ProjectionWriter, ResolutionTier, SnapshotStore, TemporalCoordinate, TemporalMemoryTraversal,
    TemporalTraversalRequest, labels_by_entry,
};

use crate::ApplicationError;
use crate::commands::CommandApplicationService;
use crate::memory::{
    AskMemoryQuery, ExistingMemoryRefs, InspectMemoryQuery, InspectMemoryResult, InspectedEvidence,
    MemoryIngestCommand, MemoryIngestOutcome, MemoryRelabelCommand, MemoryRelabelOutcome,
    RelateMemoryQuery, TemporalMemoryQuery, TemporalMemoryResult, TraceMemoryQuery, VisualLabel,
    VisualProjectionQuery, VisualProjectionResult, WakeMemoryQuery, build_visual_projection,
    crosses_abouts, relabel_logical_digest, replayed_relabel_outcome, translate_memory_ingest,
    translate_memory_relabel, validate_ref_token, validate_supplied_entry_ref,
    validate_supplied_member_ref,
};
use crate::queries::{
    ContextRenderOptions, EndpointHint, GetContextPathQuery, GetContextPathResult, GetContextQuery,
    GetContextResult, GetNodeDetailQuery, GetNodeRelationshipsQuery,
    MAX_NATIVE_GRAPH_TRAVERSAL_DEPTH, QueryApplicationService, RenderDemand,
    render_graph_bundle_on_demand,
};

const MEMORY_EXISTING_REFS_LOOKUP_DEPTH: u32 = 1;

/// How many times a write whose translation depends on the labels an entry
/// stands in reads them again because another write got in between.
const LABEL_READ_ATTEMPTS: usize = 8;

#[path = "recall_read.rs"]
mod recall_read;
#[path = "temporal_catalogue.rs"]
mod temporal_catalogue;
#[path = "temporal_index_cache.rs"]
mod temporal_index_cache;
#[path = "temporal_index_identity.rs"]
mod temporal_index_identity;
#[path = "temporal_index_read.rs"]
mod temporal_index_read;
#[path = "temporal_support_read.rs"]
mod temporal_support_read;
#[path = "visual_projection_cache.rs"]
mod visual_projection_cache;
#[path = "visual_projection_identity.rs"]
mod visual_projection_identity;
#[path = "visual_projection_retention.rs"]
mod visual_projection_retention;

pub struct KernelMemoryApplicationService<G, D, S, E, W> {
    query_application: Arc<QueryApplicationService<G, D, S>>,
    command_application: Arc<CommandApplicationService<E, W>>,
    /// The derived card view, when this kernel has one. Mounted the way read
    /// snapshots are, as one object-safe port, so a backend that stores no
    /// cards composes without carrying a generic for a table it never reads.
    node_cards: Option<Arc<dyn NodeCardStore>>,
    temporal_index_cache: Arc<std::sync::Mutex<temporal_index_cache::TemporalIndexCache>>,
    visual_projection_cache: Arc<std::sync::Mutex<visual_projection_cache::VisualProjectionCache>>,
    /// Coordinate frontiers this process's own writes left, at the about
    /// revision each holds for.
    sequence_frontiers:
        Arc<std::sync::Mutex<super::sequence_frontier_cache::SequenceFrontierCache>>,
}

impl<G, D, S, E, W> KernelMemoryApplicationService<G, D, S, E, W> {
    pub fn new(
        query_application: Arc<QueryApplicationService<G, D, S>>,
        command_application: Arc<CommandApplicationService<E, W>>,
    ) -> Self {
        Self {
            query_application,
            command_application,
            node_cards: None,
            temporal_index_cache: Arc::new(std::sync::Mutex::new(Default::default())),
            sequence_frontiers: Arc::new(std::sync::Mutex::new(Default::default())),
            visual_projection_cache: Arc::new(std::sync::Mutex::new(Default::default())),
        }
    }

    /// Mounts the store that holds reader-authored cards. Without it,
    /// condensing is refused by name rather than answered with silence.
    pub fn with_node_cards(mut self, node_cards: Arc<dyn NodeCardStore>) -> Self {
        self.node_cards = Some(node_cards);
        self
    }

    /// Authors or refreshes one node's compact card.
    ///
    /// The outer result is this service failing; the inner one is the card
    /// policy refusing a write the store could have performed. A caller that
    /// collapses them turns "your card is out of date" into "memory is down".
    pub async fn condense(
        &self,
        command: AuthorNodeCard,
    ) -> Result<Result<NodeCard, NodeCardRejection>, ApplicationError> {
        let Some(cards) = &self.node_cards else {
            return Err(ApplicationError::Validation(
                "this kernel serves no reader-authored cards; kmp_condense needs a store with \
                 the card view mounted"
                    .into(),
            ));
        };
        Ok(cards.author_node_card(command).await?)
    }
}

impl<G, D, S, E, W> KernelMemoryApplicationService<G, D, S, E, W>
where
    G: GraphNeighborhoodReader + MemoryAboutIndexReader + NodeRelationshipReader + Send + Sync,
    D: NodeDetailReader + Send + Sync,
    S: SnapshotStore + Send + Sync,
    E: ContextEventStore + Send + Sync,
    W: ProjectionWriter + Send + Sync,
{
    pub async fn ingest(
        &self,
        command: MemoryIngestCommand,
    ) -> Result<MemoryIngestOutcome, ApplicationError> {
        // A reviewed write, or one of links alone, is bound to the context
        // its caller read: only the caller can decide to read it again.
        let attempts = if super::write_neighborhood::requires_review(&command)
            || command.memory.entries.is_empty()
        {
            1
        } else {
            LABEL_READ_ATTEMPTS
        };
        let mut attempt = 1;
        loop {
            // The last attempt asks less: two memories sharing a sequence is
            // a lesser harm than a write refused because others keep writing.
            let hold_sequences = attempt < attempts;
            match self.ingest_once(&command, hold_sequences).await {
                Err(ApplicationError::RetryableConflict(_)) if attempt < attempts => attempt += 1,
                result => return result,
            }
        }
    }

    async fn ingest_once(
        &self,
        command: &MemoryIngestCommand,
        hold_sequences: bool,
    ) -> Result<MemoryIngestOutcome, ApplicationError> {
        let reviewing = super::write_neighborhood::requires_review(command);
        // An attachment has no entries of its own: its endpoint admission
        // depends on stored refs, including for fallback links that need no
        // semantic review. Bind that read to the atomic commit as well.
        let consistent_read = reviewing || command.memory.entries.is_empty();
        let read_guard = if consistent_read {
            Some(self.command_application.projection_read().await)
        } else {
            None
        };
        // SQLite publishes events and projections together. Sampling each
        // about before and after reading rejects a mixed-version neighborhood
        // even when another process commits between the individual queries.
        let mut revisions = BTreeMap::new();
        if consistent_read {
            revisions.insert(
                command.about.clone(),
                self.command_application
                    .memory_revision(&command.about)
                    .await?,
            );
        }
        // A write that reads no neighbourhood for review asks the store only
        // what its translation will ask (DESIGN L6, write in O(delta)); a
        // store that cannot answer that way, and a reviewed write, read the
        // about's depth-1 neighbourhood as before.
        let pointed = if consistent_read {
            None
        } else {
            self.existing_memory_refs_for_write(command).await?
        };
        let mut read_at = pointed.as_ref().map(|pointed| pointed.revision);
        let mut bundles = match pointed {
            Some(_) => Vec::new(),
            None => {
                let _projected = match consistent_read {
                    true => None,
                    false => {
                        let guard = self.command_application.projection_read().await;
                        read_at = Some(
                            self.command_application
                                .memory_revision(&command.about)
                                .await?,
                        );
                        Some(guard)
                    }
                };
                self.existing_memory_bundle(&command.about)
                    .await?
                    .into_iter()
                    .collect::<Vec<_>>()
            }
        };
        let (mut existing, pointed) = match pointed {
            Some(pointed) => (pointed.existing.clone(), Some(pointed)),
            None => (
                bundles
                    .first()
                    .map(existing_refs_from_bundle)
                    .unwrap_or_default(),
                None,
            ),
        };
        // A write over a stored entry takes off the labels it read there, and
        // one that leaves its sequence to the kernel takes the next after the
        // highest it read, so each commits only if the about has not changed
        // since that read. Otherwise two sessions writing at once gave their
        // memories the same sequence, and a read walking by it skipped one.
        if let Some(read_at) = read_at
            && command.memory.entries.iter().any(|entry| {
                existing.standing_labels.contains_key(&entry.id)
                    || (hold_sequences
                        && entry
                            .coordinates
                            .iter()
                            .any(|coordinate| coordinate.sequence.is_none()))
            })
        {
            revisions.insert(command.about.clone(), read_at);
        }
        // A relation that declares an equivalence across abouts must land
        // on a ref that exists somewhere; the translation refuses it unless
        // this read found it, and reads nothing for any other relation.
        for relation in &command.memory.relations {
            let Ok(relation_type) = MemoryRelationType::new(&relation.rel) else {
                continue;
            };
            let target_ref = relation.target_ref.trim().to_string();
            if !crosses_abouts(&command.about, relation, &relation_type, &target_ref) {
                continue;
            }
            match self
                .query_application
                .get_node_detail(GetNodeDetailQuery {
                    node_id: target_ref.clone(),
                })
                .await
            {
                Ok(detail) => {
                    if consistent_read {
                        let owner =
                            detail.node.properties.get("memory_about").ok_or_else(|| {
                                ApplicationError::Validation(
                                    "foreign endpoint lacks memory ownership".into(),
                                )
                            })?;
                        if !bundles
                            .iter()
                            .any(|bundle| bundle.root_node_id().as_str() == owner)
                        {
                            revisions.insert(
                                owner.clone(),
                                self.command_application.memory_revision(owner).await?,
                            );
                            if let Some(bundle) = self.existing_memory_bundle(owner).await? {
                                bundles.push(bundle);
                            }
                        }
                    }
                    existing.foreign.insert(target_ref);
                }
                Err(ApplicationError::NotFound(_)) => {}
                Err(error) => return Err(error),
            }
        }
        for relation in &command.memory.relations {
            // Only a memory the store holds can have been replaced before.
            if super::reinstatement::is_replacement(relation)
                && existing.refs.contains(&relation.source_ref)
                && self
                    .replaced_in_turn(&relation.target_ref, &relation.source_ref)
                    .await?
            {
                existing.reinstated.insert(relation.source_ref.clone());
            }
        }
        let (mut update_context, mut outcome) = translate_memory_ingest(command, &existing)?;
        update_context.expected_revision = revisions.get(&command.about).copied();
        if reviewing
            && self
                .command_application
                .accepted_outcome(&command.idempotency_key)
                .await?
                .is_none()
        {
            let neighborhood = super::write_neighborhood::build_neighborhood(command, &bundles);
            for about in &neighborhood.abouts {
                if revisions.get(about).copied()
                    != Some(self.command_application.memory_revision(about).await?)
                {
                    return Err(ApplicationError::RetryableConflict(
                        "write neighborhood changed during read; retry the same logical write to refresh it".into(),
                    ));
                }
            }
            if command.neighborhood_review.as_deref() != Some(neighborhood.token.as_str()) {
                outcome.neighborhood = Some(neighborhood);
                outcome.receipt_ref = None;
                outcome.clocks = None;
                outcome.accepted = super::MemoryAcceptedCounts {
                    entries: 0,
                    relations: 0,
                    evidence: 0,
                };
                outcome.created_dimensions.clear();
                return Ok(outcome);
            }
        }
        drop(read_guard);
        if command.dry_run {
            outcome.receipt_ref = None;
            // No ingestion clock was committed by a preview.
            outcome.clocks = None;
            outcome
                .warnings
                .push("dry_run=true; validated memory without writing to the kernel".to_string());
            return Ok(outcome);
        }

        let accepted = self
            .command_application
            .update_context_after_read(update_context, &revisions)
            .await?;
        // Nobody wrote between the frontiers' read and this commit when it
        // moved the about exactly one revision: what it assigned is the
        // about's frontier now.
        if let Some(pointed) = &pointed
            && !accepted.replayed
            && accepted.accepted_version.revision == pointed.revision + 1
            && !pointed.frontiers.is_empty()
        {
            let frontiers =
                super::write_catalogue::advanced(command, &pointed.existing, &pointed.frontiers);
            if let Ok(mut cache) = self.sequence_frontiers.lock() {
                cache.remember(
                    &command.about,
                    &frontiers,
                    accepted.accepted_version.revision,
                );
            }
        }
        outcome.read_after_write_ready = true;
        outcome.replayed = accepted.replayed;
        if accepted.replayed {
            // The new translation has a new ingestion time. Only the accepted
            // receipt can describe the clocks of the original logical write.
            outcome.clocks = accepted.replayed_receipt.and_then(|receipt| {
                serde_json::from_str::<serde_json::Value>(&receipt.payload_json)
                    .ok()
                    .and_then(|body| serde_json::from_value(body["clocks"].clone()).ok())
            });
        }
        outcome.warnings.extend(accepted.warnings);
        Ok(outcome)
    }

    /// Changes the labels one entry stands in without rewriting its text.
    /// Read like a write: the about's catalogue and the entry's coordinates
    /// come from the store, the translation refuses what only the caller
    /// can fix, and one `memory_relabel` change goes to the log.
    pub async fn relabel(
        &self,
        command: MemoryRelabelCommand,
    ) -> Result<MemoryRelabelOutcome, ApplicationError> {
        let mut attempt = 1;
        loop {
            match self.relabel_once(&command).await {
                Err(ApplicationError::RetryableConflict(_)) if attempt < LABEL_READ_ATTEMPTS => {
                    attempt += 1;
                }
                result => return result,
            }
        }
    }

    /// One reading of the entry's labels and the change it allows, committed
    /// only if the about still stands where it was read: two relabels that
    /// each take off the label the other left would leave the entry in none.
    async fn relabel_once(
        &self,
        command: &MemoryRelabelCommand,
    ) -> Result<MemoryRelabelOutcome, ApplicationError> {
        let read_guard = self.command_application.projection_read().await;
        let revisions = BTreeMap::from([(
            command.about.clone(),
            self.command_application
                .memory_revision(&command.about)
                .await?,
        )]);
        let existing = self.existing_memory_refs(&command.about).await?;
        let current = self
            .entry_coordinates(&command.about, &command.ref_id, &existing)
            .await?;
        // A relabel translated after its own first apply refuses the labels
        // that apply put there, so an accepted key is answered before the
        // translation, the way ingest's replay is answered after it.
        if !command.idempotency_key.trim().is_empty()
            && let Some(accepted) = self
                .command_application
                .accepted_outcome(&command.idempotency_key)
                .await?
        {
            if accepted.logical_digest.as_deref() != Some(relabel_logical_digest(command).as_str())
            {
                return Err(ApplicationError::Ports(kmp_domain::PortError::Conflict(
                    format!(
                        "idempotency key '{}' was already accepted with different content, \
                         possibly in another about: keys are global to the store, not per about. \
                         Use a new key for new content",
                        command.idempotency_key
                    ),
                )));
            }
            return replayed_relabel_outcome(command, &current);
        }
        let (mut update_context, mut outcome) =
            translate_memory_relabel(command, &existing, &current)?;
        update_context.expected_revision = revisions.get(&command.about).copied();
        drop(read_guard);
        if command.dry_run {
            outcome.warnings.push(
                "dry_run=true; validated the relabel against the store without writing to the kernel"
                    .to_string(),
            );
            return Ok(outcome);
        }

        let accepted = self
            .command_application
            .update_context_after_read(update_context, &revisions)
            .await?;
        outcome.read_after_write_ready = true;
        outcome.warnings.extend(accepted.warnings);
        Ok(outcome)
    }

    /// Whether `replacer` replaced `replaced`, directly or through the
    /// memories it replaced.
    async fn replaced_in_turn(
        &self,
        replacer: &str,
        replaced: &str,
    ) -> Result<bool, ApplicationError> {
        let mut walked = BTreeSet::new();
        let mut pending = vec![replacer.to_string()];
        while let Some(node_id) = pending.pop() {
            if !walked.insert(node_id.clone()) {
                continue;
            }
            let links = match self
                .query_application
                .get_node_relationships(GetNodeRelationshipsQuery { node_id })
                .await
            {
                Ok(links) => links,
                // A ref this same write creates has replaced nothing yet.
                Err(ApplicationError::NotFound(_)) => continue,
                Err(error) => return Err(error),
            };
            for link in links
                .outgoing
                .into_iter()
                .filter(|link| link.relationship_type == super::reinstatement::SUPERSEDES)
            {
                if link.target_node_id == replaced {
                    return Ok(true);
                }
                pending.push(link.target_node_id);
            }
        }
        Ok(false)
    }

    /// The coordinates an entry stands in now, read off its `contains_entry`
    /// edges — the same reading `kmp_inspect` returns as the raw record.
    async fn entry_coordinates(
        &self,
        about: &str,
        ref_id: &str,
        existing: &ExistingMemoryRefs,
    ) -> Result<Vec<TemporalCoordinate>, ApplicationError> {
        validate_supplied_entry_ref(about, "ref", ref_id).map_err(ApplicationError::Validation)?;
        if !existing.refs.contains(ref_id) {
            return Err(ApplicationError::NotFound(format!(
                "`{ref_id}` is not a memory of `{about}`"
            )));
        }
        let links = self
            .query_application
            .get_node_relationships(GetNodeRelationshipsQuery {
                node_id: ref_id.to_string(),
            })
            .await?;
        inspect_raw_coordinates(ref_id, Some(&links))
    }

    /// The abouts the memory currently indexes, for consumers that render an
    /// index of what can be recalled — a viewer's sidebar, a CLI listing.
    pub async fn list_abouts(&self) -> Result<Vec<String>, ApplicationError> {
        self.query_application.list_memory_abouts().await
    }

    async fn read_snapshot(&self) -> Result<Option<Self>, ApplicationError> {
        Ok(self.query_application.read_snapshot().await?.map(|query| {
            let mut snapshot = Self::new(Arc::new(query), Arc::clone(&self.command_application));
            snapshot.temporal_index_cache = Arc::clone(&self.temporal_index_cache);
            snapshot.visual_projection_cache = Arc::clone(&self.visual_projection_cache);
            snapshot
        }))
    }

    /// The revision a read opened now would stand on: the identity
    /// `GetContextResult::read_revision` carries. Equal revisions mean no
    /// commit, from this process or any other, lies between the two reads.
    /// `None` when the store cannot certify one (no snapshots, or a commit
    /// raced the pin), and then nothing may be reused.
    pub async fn read_revision(
        &self,
    ) -> Result<Option<kmp_domain::GraphReadRevision>, ApplicationError> {
        match self.read_snapshot().await? {
            Some(snapshot) => snapshot.query_application.graph_read_revision().await,
            None => Ok(None),
        }
    }

    pub async fn wake(&self, query: WakeMemoryQuery) -> Result<GetContextResult, ApplicationError> {
        self.wake_on_demand(query, RenderDemand::Measured).await
    }

    /// Wake, rendering only what the caller will consume of the prompt.
    pub async fn wake_on_demand(
        &self,
        query: WakeMemoryQuery,
        demand: RenderDemand,
    ) -> Result<GetContextResult, ApplicationError> {
        let snapshot = self.read_snapshot().await?;
        snapshot
            .as_ref()
            .unwrap_or(self)
            .wake_snapshot(query, demand)
            .await
    }

    /// The wake's render of a bundle it read, as [`Self::wake_on_demand`]
    /// renders it: a caller that read with [`RenderDemand::Summary`] and
    /// finds it needs the flat sections renders them from the same bundle.
    pub fn render_wake(
        query: &WakeMemoryQuery,
        bundle: &KmpBundle,
        demand: RenderDemand,
    ) -> crate::queries::RenderedContext {
        crate::queries::render_graph_bundle_on_demand(bundle, &wake_render_options(query), demand)
    }

    async fn wake_snapshot(
        &self,
        query: WakeMemoryQuery,
        demand: RenderDemand,
    ) -> Result<GetContextResult, ApplicationError> {
        let render_options = wake_render_options(&query);
        let dimensions = query.dimensions.resolve_current_about(&query.about);
        self.selected_recall_context(
            &query.about,
            &query.role,
            query.depth,
            &dimensions,
            &render_options,
            demand,
        )
        .await
    }

    pub async fn ask(&self, query: AskMemoryQuery) -> Result<GetContextResult, ApplicationError> {
        self.ask_on_demand(query, RenderDemand::Measured).await
    }

    /// Ask, rendering only what the caller will consume of the prompt. The
    /// answer is ranked from the bundle; the prompt is read by nobody but
    /// an API that returns it and a quality observer.
    pub async fn ask_on_demand(
        &self,
        query: AskMemoryQuery,
        demand: RenderDemand,
    ) -> Result<GetContextResult, ApplicationError> {
        let snapshot = self.read_snapshot().await?;
        snapshot
            .as_ref()
            .unwrap_or(self)
            .ask_snapshot(query, demand)
            .await
    }

    /// An ask's recall context built from the part of the about the caller
    /// read point by point (DESIGN L6, P13), assembled as [`Self::ask_on_demand`]
    /// assembles the whole about. The caller answers for `parts` holding
    /// every candidate the ask can rank and the neighbourhood its rescues
    /// walk.
    pub async fn ask_from_parts(
        &self,
        query: &AskMemoryQuery,
        parts: super::RecallParts,
        demand: RenderDemand,
    ) -> Result<GetContextResult, ApplicationError> {
        let render_options = memory_render_options(
            query.token_budget,
            query.max_tier,
            KmpMode::ReasonPreserving,
            EndpointHint::Neighborhood,
        );
        let dimensions = query.dimensions.resolve_current_about(&query.about);
        self.recall_context_from_parts(
            &query.about,
            "answerer",
            &dimensions,
            &render_options,
            demand,
            parts,
        )
        .await
    }

    async fn ask_snapshot(
        &self,
        query: AskMemoryQuery,
        demand: RenderDemand,
    ) -> Result<GetContextResult, ApplicationError> {
        let render_options = memory_render_options(
            query.token_budget,
            query.max_tier,
            KmpMode::ReasonPreserving,
            EndpointHint::Neighborhood,
        );
        let dimensions = query.dimensions.resolve_current_about(&query.about);
        self.selected_recall_context(
            &query.about,
            "answerer",
            query.depth,
            &dimensions,
            &render_options,
            demand,
        )
        .await
    }

    pub async fn temporal(
        &self,
        query: TemporalMemoryQuery,
    ) -> Result<TemporalMemoryResult, ApplicationError> {
        let snapshot = self.read_snapshot().await?;
        snapshot
            .as_ref()
            .unwrap_or(self)
            .temporal_snapshot(query)
            .await
    }

    async fn temporal_snapshot(
        &self,
        query: TemporalMemoryQuery,
    ) -> Result<TemporalMemoryResult, ApplicationError> {
        let (index, dimensions) = self.temporal_index_read(&query).await?;
        let request = temporal_request(&query, &dimensions)?;
        let traversal = index.traverse(&request)?;
        let source_bundle = filter_bundle_by_memory_dimensions_with_labels(
            index.bundle(),
            &dimensions,
            &traversal.proof_labels(index.bundle())?,
        )?;
        // Source-node metadata (including receipt clocks) can affect a
        // relation even when its body was not requested. Admit all selected
        // proof nodes before projecting paths, lifecycle and evidence.
        let node_refs = kmp_domain::TemporalProofPlan::select(
            &source_bundle,
            &traversal,
            query.include.dependencies,
        )?
        .body_refs()
        .clone();
        let source_bundle = self
            .query_application
            .materialize_selected_nodes(source_bundle, &node_refs)
            .await?;
        let source_bundle = self
            .materialize_temporal_supports(source_bundle, &node_refs)
            .await?;
        let mut result = TemporalMemoryResult {
            traversal,
            source_bundle,
            include: query.include,
        };
        let selected = if result.include.evidence || result.include.dependencies {
            kmp_domain::TemporalProofPlan::select(
                &result.source_bundle,
                &result.traversal,
                result.include.dependencies,
            )?
            .body_refs()
            .clone()
        } else if result.include.raw_refs {
            result
                .traversal
                .entries()
                .iter()
                .map(|entry| entry.ref_id().to_string())
                .collect()
        } else {
            BTreeSet::new()
        };
        result.source_bundle = self
            .query_application
            .materialize_selected_details(result.source_bundle, &selected)
            .await?;
        Ok(result)
    }

    /// The context a temporal read traverses, as the graph returned it:
    /// the read's dimension filter has not narrowed it yet, so the whole
    /// catalogue of the about is still in the bundle.
    async fn temporal_read(
        &self,
        query: &TemporalMemoryQuery,
        include_details: bool,
    ) -> Result<TemporalRead, ApplicationError> {
        let dimensions = query.dimensions.resolve_current_about(&query.about);
        let roots = self.memory_context_roots(&query.about, &dimensions).await?;
        let scopes = requested_dimension_scopes(&query.about, &dimensions, &roots);
        let mut bundles = Vec::with_capacity(roots.len());
        for root in roots {
            let request = kmp_domain::NeighborhoodRequest::new(
                root,
                crate::queries::clamp_native_graph_traversal_depth(query.depth),
            )
            .with_scopes(scopes.clone());
            bundles.push(if include_details {
                self.query_application
                    .read_context_bundle(&request, "temporal-reader")
                    .await?
            } else {
                self.query_application
                    .read_context_catalogue(&request, "temporal-reader")
                    .await?
            });
        }
        Ok(TemporalRead {
            bundle: super::merge_memory_bundles::merge(bundles)?,
            dimensions,
        })
    }

    /// A range- and level-of-detail-aware read model for renderers.
    ///
    /// This stays on the application facade: storage never gains a viewer
    /// query and renderers never reach into an engine. The temporal move
    /// narrows by the selected clock first; bins, clusters and moment entries
    /// are then projected on a channel whose result is not a model prompt.
    pub async fn visual_projection(
        &self,
        query: VisualProjectionQuery,
    ) -> Result<VisualProjectionResult, ApplicationError> {
        let snapshot = self.read_snapshot().await?;
        snapshot
            .as_ref()
            .unwrap_or(self)
            .visual_projection_snapshot(query)
            .await
    }

    async fn visual_projection_snapshot(
        &self,
        query: VisualProjectionQuery,
    ) -> Result<VisualProjectionResult, ApplicationError> {
        let temporal_query = query.temporal_query()?;
        let identity = self
            .query_application
            .graph_read_revision()
            .await?
            .map(
                |revision| visual_projection_identity::VisualProjectionIdentity {
                    revision,
                    query: query.clone(),
                },
            );
        if let Some(identity) = &identity {
            // Drop the cache lock before cloning the caller's owned result.
            let cached = self
                .visual_projection_cache
                .lock()
                .ok()
                .and_then(|mut cache| cache.get(identity));
            if let Some(cached) = cached {
                return Ok(cached.as_ref().clone());
            }
        }
        let read = self.temporal_read(&temporal_query, true).await?;
        // The catalogue is read before the filter: a renderer draws the
        // about's labels, and says which are empty in this range. Under
        // `scope_ids` the graph read itself is narrowed to those scopes, so
        // the catalogue is what that read reached.
        let catalogue = VisualLabel::catalogue(&read.bundle);
        let declarations = if query.level_of_detail == super::VisualLevelOfDetail::Moment {
            super::visual_projection::declared_equivalences(&read.bundle)
        } else {
            Vec::new()
        };
        let temporal = temporal_result(temporal_query.clone(), &read)?;
        let mut projection = build_visual_projection(&query, temporal, catalogue)?;
        if projection.source.read < projection.source.total {
            // The read kept the newest entries; the oldest is found apart,
            // by one forward step from before any time the kernel holds.
            projection.source.earliest = earliest_visual_position(&temporal_query, &read)?;
        }
        super::visual_projection::include_owned_declarations(&mut projection, declarations);
        if let Some(identity) = identity
            && let Ok(mut cache) = self.visual_projection_cache.lock()
        {
            cache.put(identity, &projection);
        }
        Ok(projection)
    }

    /// The neighbourhood `relate` reads: the same load as `ask` over the
    /// abouts the selection names or resolves. Where the facts fall in time,
    /// and what they have to do with each other, is read from the bundle
    /// afterwards; the store is asked for nothing it does not hold.
    pub async fn relate(
        &self,
        query: RelateMemoryQuery,
    ) -> Result<GetContextResult, ApplicationError> {
        self.relate_on_demand(query, RenderDemand::Measured).await
    }

    /// Relate, rendering only what the caller will consume of the prompt.
    pub async fn relate_on_demand(
        &self,
        query: RelateMemoryQuery,
        demand: RenderDemand,
    ) -> Result<GetContextResult, ApplicationError> {
        let snapshot = self.read_snapshot().await?;
        snapshot
            .as_ref()
            .unwrap_or(self)
            .relate_snapshot(query, demand)
            .await
    }

    async fn relate_snapshot(
        &self,
        query: RelateMemoryQuery,
        demand: RenderDemand,
    ) -> Result<GetContextResult, ApplicationError> {
        let render_options = memory_render_options(
            query.token_budget,
            query.max_tier,
            KmpMode::ReasonPreserving,
            EndpointHint::Neighborhood,
        );
        let dimensions = query.dimensions.resolve_current_about(&query.about);
        let result = self
            .memory_context(
                &query.about,
                "relater",
                query.depth,
                &dimensions,
                &render_options,
            )
            .await?;
        apply_dimension_selection(result, &dimensions, &render_options, demand)
    }

    /// Library-level seed discovery. The MCP transport does not expose this
    /// internal role policy until its progressive agent surface is designed.
    pub async fn evidence_paths(
        &self,
        request: kmp_domain::EvidencePathRequest,
    ) -> Result<kmp_domain::EvidencePathResult, ApplicationError> {
        request
            .validate()
            .map_err(|e| ApplicationError::Validation(e.to_string()))?;
        validate_supplied_entry_ref(&request.about, "evidence seed", &request.from)
            .map_err(ApplicationError::Validation)?;
        if let Some(kmp_domain::TemporalCursor::Ref(reference)) = request.temporal.cursor() {
            validate_supplied_entry_ref(&request.about, "as_of.ref", reference)
                .map_err(ApplicationError::Validation)?;
        }
        self.query_application.evidence_paths(&request).await
    }

    pub async fn trace_search(
        &self,
        request: kmp_domain::TraceSearchRequest,
    ) -> Result<kmp_domain::TraceSearchResult, ApplicationError> {
        request
            .validate()
            .map_err(|e| ApplicationError::Validation(e.to_string()))?;
        for reference in std::iter::once(&request.from).chain(request.targets.iter()) {
            validate_supplied_entry_ref(&request.about, "trace search ref", reference)
                .map_err(ApplicationError::Validation)?;
        }
        if let Some(kmp_domain::TemporalCursor::Ref(reference)) = request.temporal.cursor() {
            validate_supplied_entry_ref(&request.about, "as_of.ref", reference)
                .map_err(ApplicationError::Validation)?;
        }
        self.query_application.trace_search(&request).await
    }

    pub async fn trace(
        &self,
        query: TraceMemoryQuery,
    ) -> Result<GetContextPathResult, ApplicationError> {
        let snapshot = self.read_snapshot().await?;
        snapshot
            .as_ref()
            .unwrap_or(self)
            .trace_snapshot(query)
            .await
    }

    async fn trace_snapshot(
        &self,
        query: TraceMemoryQuery,
    ) -> Result<GetContextPathResult, ApplicationError> {
        self.validate_read_members(
            &query.about,
            &[("from", query.from.as_str()), ("to", query.to.as_str())],
        )
        .await?;
        self.query_application
            .get_context_path(GetContextPathQuery {
                root_node_id: query.from,
                target_node_id: query.to,
                role: query.role,
                subtree_depth: Some(0),
                render_options: ContextRenderOptions {
                    focus_node_id: None,
                    token_budget: (query.token_budget > 0).then_some(query.token_budget),
                    max_tier: Some(ResolutionTier::L2EvidencePack),
                    rehydration_mode: KmpMode::ReasonPreserving,
                    endpoint_hint: EndpointHint::FocusedPath,
                },
                // A single destination is a bounded bidirectional search
                // (DESIGN L7): it may stop on a work limit, which the answer
                // reports as partial instead of reading everything reachable.
                // A widened call brings its own, larger allowance.
                limits: Some(
                    query
                        .limits
                        .unwrap_or_else(kmp_domain::TraceSearchLimits::single_destination),
                ),
            })
            .await
    }

    /// Resolve the selected headers and coordinates together without loading proof bodies.
    pub async fn read_nodes(
        &self,
        request: kmp_domain::MemoryNodesRequest,
    ) -> Result<kmp_domain::MemoryNodesResult, ApplicationError> {
        request.validate()?;
        self.query_application.read_nodes(&request).await
    }

    pub async fn inspect(
        &self,
        query: InspectMemoryQuery,
    ) -> Result<InspectMemoryResult, ApplicationError> {
        let snapshot = self.read_snapshot().await?;
        snapshot
            .as_ref()
            .unwrap_or(self)
            .inspect_snapshot(query)
            .await
    }

    async fn inspect_snapshot(
        &self,
        query: InspectMemoryQuery,
    ) -> Result<InspectMemoryResult, ApplicationError> {
        if query.ref_id.starts_with("receipt:") {
            if query.expect_revision.is_some() {
                return Err(ApplicationError::Validation(
                    "a receipt is immutable command detail and carries no body revision; \
                     drop expect to inspect one"
                        .into(),
                ));
            }
            let reference = kmp_domain::MemoryReceiptRef::parse(&query.ref_id)
                .ok_or_else(|| ApplicationError::Validation("invalid receipt ref".into()))?;
            if reference.about() != query.about {
                return Err(ApplicationError::Validation(
                    "receipt ref belongs to another about".into(),
                ));
            }
            let accepted = self
                .command_application
                .accepted_outcome(reference.idempotency_key())
                .await?
                .ok_or_else(|| {
                    ApplicationError::NotFound(format!("receipt not found: {}", query.ref_id))
                })?;
            return super::receipt::inspect_receipt(query, accepted);
        }
        self.validate_read_members(&query.about, &[("ref", query.ref_id.as_str())])
            .await?;
        let include_incoming = query.include_incoming;
        let include_outgoing = query.include_outgoing;
        let include_details = query.include_details;
        let detail = self
            .query_application
            .get_node_detail(GetNodeDetailQuery {
                node_id: query.ref_id.clone(),
            })
            .await?;
        // Canonical expansion. The store keeps one body version per node, so
        // the only promise it can keep is "exactly the revision you declared,
        // or a conflict naming the one that is here". It never reconstructs
        // an older body, and it returns no text when it cannot keep it.
        if let Some(expected) = query.expect_revision {
            let actual = detail.detail.as_ref().map(|body| body.revision);
            if actual != Some(expected) {
                return Err(ApplicationError::Ports(kmp_domain::PortError::Conflict(
                    match actual {
                        Some(actual) => format!(
                            "`{}` is at body revision {actual}, not the declared {expected}; \
                             this store keeps one body version per entry, so the declared one \
                             cannot be shown. Inspect without expect to read revision {actual}",
                            query.ref_id
                        ),
                        None => format!(
                            "`{}` has no stored body, so body revision {expected} cannot be \
                             expanded",
                            query.ref_id
                        ),
                    },
                )));
            }
        }

        // Evidence is part of Inspect's contract independently of whether the
        // caller asks to render the incoming links. Resolve the direct graph
        // once, then follow only typed evidence sources.
        let links = self
            .query_application
            .get_node_relationships(GetNodeRelationshipsQuery {
                node_id: query.ref_id.clone(),
            })
            .await?;
        let mut evidence = Vec::new();
        let supporting_refs = links
            .incoming
            .iter()
            .filter(|relationship| relationship.relationship_type == "supports")
            .map(|relationship| relationship.source_node_id.clone())
            .collect::<BTreeSet<_>>();
        // One source has no dispatches to amortize. Keep its existing direct
        // operation; collect typed nodes and bodies together for larger sets.
        let sources = if supporting_refs.len() == 1 {
            let node_id = supporting_refs.into_iter().next().expect("one source");
            vec![match self
                .query_application
                .get_node_detail(GetNodeDetailQuery { node_id })
                .await
            {
                Ok(detail) => Some(detail),
                Err(ApplicationError::NotFound(_)) => None,
                Err(error) => return Err(error),
            }]
        } else {
            self.query_application
                .get_node_details(supporting_refs.into_iter().collect())
                .await?
        };
        // A stale edge is not evidence; a present typed source with no body
        // retains the same fallback as the single-node operation.
        for evidence_detail in sources.into_iter().flatten() {
            if !is_memory_evidence_kind(&evidence_detail.node.node_kind) {
                continue;
            }
            evidence.push(InspectedEvidence {
                supports: projected_evidence_supports(&evidence_detail, &query.ref_id),
                detail: evidence_detail,
            });
        }
        let raw_coordinates = if query.include_raw {
            inspect_raw_coordinates(&query.ref_id, Some(&links))?
        } else {
            Vec::new()
        };

        Ok(InspectMemoryResult {
            detail,
            incoming: if include_incoming {
                links.incoming.clone()
            } else {
                Vec::new()
            },
            outgoing: if include_outgoing {
                links.outgoing.clone()
            } else {
                Vec::new()
            },
            evidence,
            raw_coordinates,
            include_details,
            include_raw: query.include_raw,
        })
    }

    async fn existing_memory_refs(
        &self,
        about: &str,
    ) -> Result<ExistingMemoryRefs, ApplicationError> {
        Ok(self
            .existing_memory_bundle(about)
            .await?
            .as_ref()
            .map(existing_refs_from_bundle)
            .unwrap_or_default())
    }

    /// What the translation of `command` reads of its about, point by
    /// point: the catalogue first, then the refs and coordinates the
    /// translation will ask about against it, the frontiers this process
    /// already holds at the about's revision taken from memory. `None` when
    /// the store cannot answer this way.
    async fn existing_memory_refs_for_write(
        &self,
        command: &MemoryIngestCommand,
    ) -> Result<Option<super::pointed_write::PointedWrite>, ApplicationError> {
        let about = command.about.as_str();
        let revision = self.command_application.memory_revision(about).await?;
        let first = kmp_domain::MemoryWriteFactsRequest::new(about);
        let Some(facts) = self.query_application.memory_write_facts(&first).await? else {
            return Ok(None);
        };
        let existing = super::write_catalogue::catalogue(about, &facts);
        let mut pointed = super::pointed_write::PointedWrite {
            existing,
            revision,
            frontiers: BTreeMap::new(),
        };
        if !facts.exists {
            return Ok(Some(pointed));
        }
        let mut request = super::write_catalogue::request(command, &pointed.existing);
        if let Ok(cache) = self.sequence_frontiers.lock() {
            request
                .sequence_keys
                .retain(|key| match cache.lookup(about, key, revision) {
                    Some(frontier) => {
                        pointed.frontiers.insert(key.clone(), frontier);
                        false
                    }
                    None => true,
                });
        }
        if !request.refs.is_empty() || !request.sequence_keys.is_empty() {
            let Some(answered) = self.query_application.memory_write_facts(&request).await? else {
                return Ok(None);
            };
            pointed
                .frontiers
                .extend(answered.sequence_frontiers.clone());
            pointed.existing = super::write_catalogue::answered(pointed.existing, &answered);
        }
        for (key, frontier) in &pointed.frontiers {
            if *frontier > 0 {
                pointed
                    .existing
                    .max_sequences
                    .insert(key.clone(), *frontier);
            }
        }
        Ok(Some(pointed))
    }

    async fn existing_memory_bundle(
        &self,
        about: &str,
    ) -> Result<Option<KmpBundle>, ApplicationError> {
        match self
            .query_application
            .get_context_on_demand(
                GetContextQuery {
                    root_node_id: about.to_string(),
                    role: "memory".to_string(),
                    // Existing-ref validation only needs direct structural memory edges:
                    // anchor -> dimensions, anchor -> entries, and anchor -> evidence.
                    // Full semantic traversal here grows with every writer relation and
                    // makes repeated ingest progressively slower.
                    depth: MEMORY_EXISTING_REFS_LOOKUP_DEPTH,
                    requested_scopes: Vec::new(),
                    render_options: ContextRenderOptions::default(),
                },
                RenderDemand::Skip,
            )
            .await
        {
            Ok(result) => Ok(Some(result.bundle)),
            Err(ApplicationError::NotFound(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn validate_read_members(
        &self,
        about: &str,
        members: &[(&str, &str)],
    ) -> Result<(), ApplicationError> {
        let mut graph_members = Vec::new();
        for (path, member_ref) in members {
            validate_ref_token(path, member_ref).map_err(ApplicationError::Validation)?;
            if validate_supplied_member_ref(about, path, member_ref).is_err() {
                graph_members.push((*path, *member_ref));
            }
        }
        if graph_members.is_empty() {
            return Ok(());
        }

        let visible = match self
            .query_application
            .get_context_on_demand(
                GetContextQuery {
                    root_node_id: about.to_string(),
                    role: "memory-boundary".to_string(),
                    depth: MAX_NATIVE_GRAPH_TRAVERSAL_DEPTH,
                    requested_scopes: Vec::new(),
                    render_options: ContextRenderOptions::default(),
                },
                RenderDemand::Skip,
            )
            .await
        {
            Ok(result) => bundle_node_ids(&result.bundle),
            Err(ApplicationError::NotFound(_)) => BTreeSet::new(),
            Err(error) => return Err(error),
        };
        for (path, member_ref) in graph_members {
            if !visible.contains(member_ref) {
                return Err(ApplicationError::Validation(format!(
                    "`{path}` `{member_ref}` does not belong to about `{about}`"
                )));
            }
        }
        Ok(())
    }

    async fn memory_context(
        &self,
        about: &str,
        role: &str,
        depth: u32,
        dimensions: &DimensionSelection,
        render_options: &ContextRenderOptions,
    ) -> Result<GetContextResult, ApplicationError> {
        let roots = self.memory_context_roots(about, dimensions).await?;
        let requested_scopes = requested_dimension_scopes(about, dimensions, &roots);
        let mut results = Vec::new();
        for root in &roots {
            // Rendered once, by the caller, after the selection filters the
            // merged bundle: a render of any bundle before that is discarded.
            results.push(
                self.query_application
                    .get_context_on_demand(
                        GetContextQuery {
                            root_node_id: root.clone(),
                            role: role.to_string(),
                            depth,
                            requested_scopes: requested_scopes.clone(),
                            render_options: render_options.clone(),
                        },
                        RenderDemand::Skip,
                    )
                    .await?,
            );
        }

        merge_context_results(results)
    }

    async fn memory_context_roots(
        &self,
        current_about: &str,
        selection: &DimensionSelection,
    ) -> Result<Vec<String>, ApplicationError> {
        if selection.scope_mode() != DimensionScopeMode::AllAbouts {
            return context_roots(current_about, selection);
        }

        let roots = if should_filter_all_abouts_by_dimensions(selection) {
            // Kinds from `include`, exact ids from `scope_ids`, keys and
            // values from the positive selectors: the index resolves any of
            // them, and the filter that follows reads them all. The union is
            // a superset of what the conjoined filter keeps, never less.
            let dimension_ids = index_dimension_ids(selection);
            self.query_application
                .list_memory_abouts_by_dimensions(&dimension_ids)
                .await?
        } else {
            self.query_application.list_memory_abouts().await?
        };

        let roots = prioritize_current_about(normalize_about_roots(roots), current_about);
        if roots.is_empty() {
            return Err(ApplicationError::NotFound(
                "no memory abouts found for ALL_ABOUTS scope".to_string(),
            ));
        }
        Ok(roots)
    }
}

/// One temporal read before its filter: the context the graph returned and
/// the selection resolved against the current about.
struct TemporalRead {
    bundle: KmpBundle,
    dimensions: DimensionSelection,
}

/// Narrows the read to its selection and traverses it.
fn temporal_result(
    query: TemporalMemoryQuery,
    read: &TemporalRead,
) -> Result<TemporalMemoryResult, ApplicationError> {
    let TemporalRead { bundle, dimensions } = read;

    let request = temporal_request(&query, dimensions)?;

    let traversal = TemporalMemoryTraversal::traverse(bundle, &request)?;
    let source_bundle = filter_bundle_by_memory_dimensions_with_labels(
        bundle,
        dimensions,
        &traversal.proof_labels(bundle)?,
    )?;
    Ok(TemporalMemoryResult {
        traversal,
        source_bundle,
        include: query.include,
    })
}

/// The earliest position on the query's clock among the entries its
/// selection matches: the first entry one forward step from before any time
/// the kernel holds.
fn earliest_visual_position(
    query: &TemporalMemoryQuery,
    read: &TemporalRead,
) -> Result<Option<String>, ApplicationError> {
    let earliest = TemporalMemoryQuery {
        direction: kmp_domain::TemporalDirection::Forward,
        cursor: Some(kmp_domain::TemporalCursor::time(EARLIEST_TIME_CURSOR)?),
        limit_entries: Some(1),
        ..query.clone()
    };
    let request = temporal_request(&earliest, &read.dimensions)?;
    let traversal = TemporalMemoryTraversal::traverse(&read.bundle, &request)?;
    Ok(super::visual_projection::earliest_entry_position(
        &traversal, query.axis,
    ))
}

/// Before any time a timestamp can name.
const EARLIEST_TIME_CURSOR: &str = "0000-01-01T00:00:00Z";

fn temporal_request(
    query: &TemporalMemoryQuery,
    dimensions: &DimensionSelection,
) -> Result<TemporalTraversalRequest, ApplicationError> {
    let request = TemporalTraversalRequest::new(query.direction, query.cursor.clone())
        .with_entry_selection(query.entry_selection.clone())
        .with_axis(query.axis)
        .with_dimensions(dimensions.clone())
        .with_requested_dimensions(query.dimensions.clone())
        .with_window(query.window);
    let request = if let Some(interval) = query.interval.clone() {
        request.with_interval(interval)
    } else {
        request
    };
    let request = if let Some(limit_entries) = query.limit_entries {
        request.with_limit_entries(limit_entries)?
    } else {
        request
    };

    Ok(request)
}

fn bundle_node_ids(bundle: &KmpBundle) -> BTreeSet<String> {
    std::iter::once(bundle.root_node().node_id())
        .chain(bundle.neighbor_nodes().iter().map(BundleNode::node_id))
        .map(ToString::to_string)
        .collect()
}

fn projected_evidence_supports(
    evidence: &crate::queries::GetNodeDetailResult,
    inspected_ref: &str,
) -> Vec<String> {
    evidence
        .node
        .properties
        .get("payload_supports")
        .and_then(|value| serde_json::from_str::<Vec<String>>(value).ok())
        .filter(|supports| !supports.is_empty())
        .unwrap_or_else(|| vec![inspected_ref.to_string()])
}

fn should_filter_all_abouts_by_dimensions(selection: &DimensionSelection) -> bool {
    selection.scope_mode() == DimensionScopeMode::AllAbouts
        && ((selection.mode() == DimensionSelectionMode::Only
            && !selection.dimensions().is_empty())
            || !selection.scope_ids().is_empty()
            || selection.selectors().iter().any(LabelSelector::is_positive))
}

fn index_dimension_ids(selection: &DimensionSelection) -> Vec<String> {
    let mut dimension_ids = Vec::new();
    if selection.mode() == DimensionSelectionMode::Only {
        dimension_ids.extend(selection.dimensions().iter().cloned());
    }
    dimension_ids.extend(selection.scope_ids().iter().cloned());
    dimension_ids.extend(selection.positive_selector_ids());
    dimension_ids
}

fn inspect_raw_coordinates(
    ref_id: &str,
    links: Option<&crate::queries::GetNodeRelationshipsResult>,
) -> Result<Vec<TemporalCoordinate>, ApplicationError> {
    let Some(links) = links else {
        return Ok(Vec::new());
    };

    let mut coordinates = Vec::new();
    for relationship in links.incoming.iter().chain(links.outgoing.iter()) {
        if relationship.relationship_type != "contains_entry"
            || relationship.target_node_id != ref_id
        {
            continue;
        }
        if let Some(coordinate) =
            TemporalCoordinate::from_relation_explanation(&relationship.explanation)?
        {
            coordinates.push(coordinate);
        }
    }

    Ok(coordinates)
}

fn wake_render_options(query: &WakeMemoryQuery) -> ContextRenderOptions {
    memory_render_options(
        query.token_budget,
        query.max_tier,
        KmpMode::ResumeFocused,
        EndpointHint::Neighborhood,
    )
}

fn memory_render_options(
    token_budget: u32,
    max_tier: Option<ResolutionTier>,
    rehydration_mode: KmpMode,
    endpoint_hint: EndpointHint,
) -> ContextRenderOptions {
    ContextRenderOptions {
        focus_node_id: None,
        token_budget: (token_budget > 0).then_some(token_budget),
        max_tier,
        rehydration_mode,
        endpoint_hint,
    }
}

fn requested_dimension_scopes(
    _current_about: &str,
    selection: &DimensionSelection,
    _context_roots: &[String],
) -> Vec<String> {
    // Hints are keys, bare values or complete refs. The adapter compares
    // them to the decoded label identity; callers never manufacture refs.
    if !selection.scope_ids().is_empty() {
        return selection.scope_ids().iter().cloned().collect();
    }
    if selection.mode() == DimensionSelectionMode::Only {
        return selection.dimensions().iter().cloned().collect();
    }
    Vec::new()
}

fn context_roots(
    current_about: &str,
    selection: &DimensionSelection,
) -> Result<Vec<String>, ApplicationError> {
    match selection.scope_mode() {
        DimensionScopeMode::Abouts if !selection.abouts().is_empty() => {
            Ok(selection.abouts().iter().cloned().collect())
        }
        DimensionScopeMode::CurrentAbout => Ok(vec![current_about.to_string()]),
        DimensionScopeMode::Abouts => Err(ApplicationError::Validation(
            "dimension scope ABOUTS requires at least one about".to_string(),
        )),
        DimensionScopeMode::AllAbouts => Err(ApplicationError::Validation(
            "dimension scope ALL_ABOUTS must be resolved through the memory about index"
                .to_string(),
        )),
    }
}

fn apply_dimension_selection(
    mut result: GetContextResult,
    dimensions: &DimensionSelection,
    render_options: &ContextRenderOptions,
    demand: RenderDemand,
) -> Result<GetContextResult, ApplicationError> {
    result.bundle = filter_bundle_by_memory_dimensions(&result.bundle, dimensions)?;
    result.rendered = render_graph_bundle_on_demand(&result.bundle, render_options, demand);
    Ok(result)
}

fn normalize_about_roots(values: Vec<String>) -> Vec<String> {
    values
        .into_iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn prioritize_current_about(mut roots: Vec<String>, current_about: &str) -> Vec<String> {
    let current_about = current_about.trim();
    if current_about.is_empty() {
        return roots;
    }
    if let Some(position) = roots.iter().position(|root| root == current_about) {
        let root = roots.remove(position);
        roots.insert(0, root);
    }
    roots
}

fn filter_bundle_by_memory_dimensions(
    bundle: &KmpBundle,
    dimensions: &DimensionSelection,
) -> Result<KmpBundle, ApplicationError> {
    filter_bundle_by_memory_dimensions_with_labels(bundle, dimensions, &labels_by_entry(bundle))
}

fn filter_bundle_by_memory_dimensions_with_labels(
    bundle: &KmpBundle,
    dimensions: &DimensionSelection,
    labels: &BTreeMap<String, EntryLabels>,
) -> Result<KmpBundle, ApplicationError> {
    let mut included_node_ids = BTreeSet::from([bundle.root_node().node_id().to_string()]);
    let mut selected_entry_ids = BTreeSet::new();
    let node_kinds = bundle_node_kinds(bundle);

    for relationship in bundle
        .relationships()
        .iter()
        .filter(|relationship| relationship.relationship_type() == "contains_entry")
    {
        if contains_entry_selected(relationship, dimensions, labels) {
            included_node_ids.insert(relationship.source_node_id().to_string());
            included_node_ids.insert(relationship.target_node_id().to_string());
            selected_entry_ids.insert(relationship.target_node_id().to_string());
        }
    }

    for relationship in bundle.relationships().iter().filter(|relationship| {
        relationship.relationship_type() == "supports"
            && selected_entry_ids.contains(relationship.target_node_id())
            && node_kinds
                .get(relationship.source_node_id())
                .is_some_and(|kind| is_memory_evidence_kind(kind))
    }) {
        included_node_ids.insert(relationship.source_node_id().to_string());
    }

    let neighbor_nodes = bundle
        .neighbor_nodes()
        .iter()
        .filter(|node| included_node_ids.contains(node.node_id()))
        .cloned()
        .collect::<Vec<_>>();
    let relationships = bundle
        .relationships()
        .iter()
        .filter(|relationship| {
            if relationship.relationship_type() == "contains_entry" {
                return contains_entry_selected(relationship, dimensions, labels);
            }
            included_node_ids.contains(relationship.source_node_id())
                && included_node_ids.contains(relationship.target_node_id())
        })
        .cloned()
        .collect::<Vec<_>>();
    let node_details = bundle
        .node_details()
        .iter()
        .filter(|detail| included_node_ids.contains(detail.node_id()))
        .cloned()
        .collect::<Vec<_>>();

    KmpBundle::new(
        bundle.root_node_id().clone(),
        bundle.role().clone(),
        bundle.root_node().clone(),
        neighbor_nodes,
        relationships,
        node_details,
        bundle.metadata().clone(),
    )
    .map_err(Into::into)
}

/// A `contains_entry` edge survives when its coordinate passes the
/// coordinate filters and the entry it points at passes every selector:
/// the first reads one coordinate, the second the entry's whole label map.
fn contains_entry_selected(
    relationship: &BundleRelationship,
    dimensions: &DimensionSelection,
    labels: &BTreeMap<String, EntryLabels>,
) -> bool {
    let explanation = relationship.explanation();
    let coordinate_passes = dimensions.includes_coordinate(
        explanation.dimension().unwrap_or_default(),
        explanation.scope_id().unwrap_or_default(),
    );
    coordinate_passes
        && (!dimensions.has_selectors()
            || dimensions.admits(
                labels
                    .get(relationship.target_node_id())
                    .unwrap_or(&EntryLabels::default()),
            ))
}

fn bundle_node_kinds(bundle: &KmpBundle) -> BTreeMap<&str, &str> {
    let mut node_kinds =
        BTreeMap::from([(bundle.root_node().node_id(), bundle.root_node().node_kind())]);
    for node in bundle.neighbor_nodes() {
        node_kinds.insert(node.node_id(), node.node_kind());
    }
    node_kinds
}

fn is_memory_evidence_kind(kind: &str) -> bool {
    matches!(kind, "memory_evidence" | "evidence")
}

fn existing_refs_from_bundle(bundle: &KmpBundle) -> ExistingMemoryRefs {
    let mut refs = BTreeSet::from([bundle.root_node().node_id().to_string()]);
    let mut dimensions = BTreeSet::new();
    let mut max_sequences = BTreeMap::new();

    let mut labels = BTreeSet::new();
    let mut standing_labels = BTreeMap::<String, BTreeSet<String>>::new();
    for node in bundle.neighbor_nodes() {
        refs.insert(node.node_id().to_string());
        if node.node_kind() == "memory_dimension" {
            dimensions.insert(node.node_id().to_string());
            if let Some(kind) = node.properties().get("dimension_kind") {
                let value = MemoryDimensionIdentity::parse(node.node_id())
                    .map(|identity| identity.dimension_id().to_string())
                    .unwrap_or_else(|| node.node_id().to_string());
                labels.insert((kind.clone(), value));
            }
        }
    }

    for relationship in bundle
        .relationships()
        .iter()
        .filter(|relationship| relationship.relationship_type() == "contains_entry")
    {
        dimensions.insert(relationship.source_node_id().to_string());
        standing_labels
            .entry(relationship.target_node_id().to_string())
            .or_default()
            .insert(relationship.source_node_id().to_string());
        let explanation = relationship.explanation();
        if let (Some(dimension), Some(scope_id), Some(sequence)) = (
            explanation.dimension(),
            explanation.scope_id(),
            explanation.sequence(),
        ) {
            max_sequences
                .entry((dimension.to_string(), scope_id.to_string()))
                .and_modify(|current: &mut u32| *current = (*current).max(sequence))
                .or_insert(sequence);
        }
    }

    ExistingMemoryRefs {
        refs,
        dimensions,
        labels,
        max_sequences,
        standing_labels,
        reinstated: BTreeSet::new(),
        foreign: BTreeSet::new(),
    }
}

/// Merge the bundles of several roots. The rendered context is left as the
/// first read's: the caller renders the merged bundle once it is final.
fn merge_context_results(
    mut results: Vec<GetContextResult>,
) -> Result<GetContextResult, ApplicationError> {
    let mut result = results.remove(0);
    if results.is_empty() {
        return Ok(result);
    }

    let bundles = std::iter::once(result.bundle)
        .chain(results.into_iter().map(|other| other.bundle))
        .collect();
    result.bundle = super::merge_memory_bundles::merge(bundles)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use kmp_domain::{BundleMetadata, CaseId, RelationExplanation, RelationSemanticClass, Role};

    use super::*;

    #[test]
    fn all_abouts_scope_requires_about_index_resolution() {
        let selection = DimensionSelection::all().with_all_about_scope();
        let error = context_roots("question:current", &selection)
            .expect_err("ALL_ABOUTS must not fall back to current about directly");

        assert!(matches!(
            error,
            ApplicationError::Validation(message)
                if message.contains("resolved through the memory about index")
        ));
    }

    #[test]
    fn requested_scopes_preserves_keys_as_index_hints() {
        let selection = DimensionSelection::only(["timeline"]).with_all_about_scope();
        let scopes = requested_dimension_scopes(
            "question:current",
            &selection,
            &["question:a".to_string(), "question:b".to_string()],
        );

        assert_eq!(scopes, vec!["timeline".to_string()]);
    }

    #[test]
    fn requested_scopes_preserves_values_and_exact_refs_as_index_hints() {
        let selection = DimensionSelection::only(["conversation"])
            .with_about_scope(["question:a", "question:b"])
            .with_scope_ids([
                "conversation:alpha",
                "label:v1:question%3Ab:conversation:conversation%3Abeta",
            ]);
        let scopes = requested_dimension_scopes("question:current", &selection, &[]);

        assert_eq!(
            scopes,
            vec![
                "conversation:alpha".to_string(),
                "label:v1:question%3Ab:conversation:conversation%3Abeta".to_string()
            ]
        );
    }

    #[test]
    fn bundle_filter_narrows_same_dimension_kind_by_exact_scope_id() {
        let bundle = scoped_conversation_bundle();
        let selection = DimensionSelection::only(["conversation"])
            .resolve_current_about("question:a")
            .with_scope_ids(["conversation:alpha"]);

        let filtered =
            filter_bundle_by_memory_dimensions(&bundle, &selection).expect("bundle should filter");
        let node_ids = filtered
            .neighbor_nodes()
            .iter()
            .map(|node| node.node_id())
            .collect::<Vec<_>>();
        let relationships = filtered
            .relationships()
            .iter()
            .map(|relationship| {
                (
                    relationship.source_node_id(),
                    relationship.target_node_id(),
                    relationship.relationship_type(),
                )
            })
            .collect::<Vec<_>>();

        assert!(node_ids.contains(&"label:v1:question%3Aa:conversation:conversation%3Aalpha"));
        assert!(node_ids.contains(&"claim:alpha"));
        assert!(!node_ids.contains(&"label:v1:question%3Aa:conversation:conversation%3Abeta"));
        assert!(!node_ids.contains(&"claim:beta"));
        assert_eq!(
            relationships,
            vec![(
                "label:v1:question%3Aa:conversation:conversation%3Aalpha",
                "claim:alpha",
                "contains_entry"
            )]
        );
    }

    #[test]
    fn bundle_filter_only_pulls_support_sources_when_source_is_memory_evidence() {
        let bundle = scoped_conversation_bundle_with_supports();
        let selection = DimensionSelection::only(["conversation"])
            .resolve_current_about("question:a")
            .with_scope_ids(["conversation:alpha"]);

        let filtered =
            filter_bundle_by_memory_dimensions(&bundle, &selection).expect("bundle should filter");
        let node_ids = filtered
            .neighbor_nodes()
            .iter()
            .map(|node| node.node_id())
            .collect::<Vec<_>>();
        let relationships = filtered
            .relationships()
            .iter()
            .map(|relationship| {
                (
                    relationship.source_node_id(),
                    relationship.target_node_id(),
                    relationship.relationship_type(),
                )
            })
            .collect::<Vec<_>>();

        assert!(node_ids.contains(&"claim:alpha"));
        assert!(node_ids.contains(&"evidence:alpha"));
        assert!(!node_ids.contains(&"claim:beta"));
        assert_eq!(
            relationships,
            vec![
                (
                    "label:v1:question%3Aa:conversation:conversation%3Aalpha",
                    "claim:alpha",
                    "contains_entry"
                ),
                ("evidence:alpha", "claim:alpha", "supports")
            ]
        );
    }

    #[test]
    fn normalize_about_roots_trims_sorts_and_deduplicates() {
        assert_eq!(
            normalize_about_roots(vec![
                " question:b ".to_string(),
                String::new(),
                "question:a".to_string(),
                "question:b".to_string(),
            ]),
            vec!["question:a".to_string(), "question:b".to_string()]
        );
    }

    /// A sweep is narrowed by dimension kind through `include` and by exact
    /// scope through `scope_ids`; either alone is enough to ask the index.
    #[test]
    fn a_sweep_is_narrowed_by_kinds_or_by_exact_scopes() {
        let by_kind = DimensionSelection::only(["incident"]).with_all_about_scope();
        assert!(should_filter_all_abouts_by_dimensions(&by_kind));
        let by_scope = DimensionSelection::all()
            .with_all_about_scope()
            .with_scope_ids(["incident:north-outage"]);
        assert!(should_filter_all_abouts_by_dimensions(&by_scope));
        let whole_sweep = DimensionSelection::all().with_all_about_scope();
        assert!(!should_filter_all_abouts_by_dimensions(&whole_sweep));
        let inside_one_about = DimensionSelection::only(["incident"]);
        assert!(!should_filter_all_abouts_by_dimensions(&inside_one_about));
    }

    #[test]
    fn prioritize_current_about_keeps_all_roots_but_moves_current_first() {
        assert_eq!(
            prioritize_current_about(
                vec![
                    "question:a".to_string(),
                    "question:current".to_string(),
                    "question:z".to_string(),
                ],
                "question:current",
            ),
            vec![
                "question:current".to_string(),
                "question:a".to_string(),
                "question:z".to_string()
            ]
        );
    }

    #[test]
    fn bundle_filter_reads_selectors_over_the_entry_not_the_coordinate() {
        use kmp_domain::LabelSelectorOperator;

        let bundle = scoped_conversation_bundle();
        let keeps = |selection: DimensionSelection| {
            filter_bundle_by_memory_dimensions(&bundle, &selection)
                .expect("bundle should filter")
                .relationships()
                .iter()
                .filter(|relationship| relationship.relationship_type() == "contains_entry")
                .map(|relationship| relationship.target_node_id().to_string())
                .collect::<Vec<_>>()
        };
        let selector = |key: &str, operator: LabelSelectorOperator, values: &[&str]| {
            LabelSelector::new(key, operator, values.iter().copied()).expect("selector")
        };

        assert_eq!(
            keeps(DimensionSelection::all().with_selectors([selector(
                "conversation",
                LabelSelectorOperator::In,
                &["conversation:alpha"]
            )])),
            vec!["claim:alpha"]
        );
        assert_eq!(
            keeps(DimensionSelection::all().with_selectors([selector(
                "conversation",
                LabelSelectorOperator::NotIn,
                &["conversation:alpha"]
            )])),
            vec!["claim:beta"]
        );
        assert!(
            keeps(DimensionSelection::all().with_selectors([selector(
                "conversation",
                LabelSelectorOperator::NotExists,
                &[]
            )]))
            .is_empty()
        );
        assert_eq!(
            keeps(DimensionSelection::all().with_selectors([selector(
                "conversation",
                LabelSelectorOperator::Exists,
                &[]
            )])),
            vec!["claim:alpha", "claim:beta"]
        );
    }

    #[test]
    fn all_abouts_index_reads_positive_selectors_and_never_the_except_list() {
        use kmp_domain::LabelSelectorOperator;

        let by_selector = DimensionSelection::all()
            .with_all_about_scope()
            .with_selectors([
                LabelSelector::new(
                    "incident",
                    LabelSelectorOperator::Exists,
                    Vec::<String>::new(),
                )
                .expect("selector"),
                LabelSelector::new("env", LabelSelectorOperator::In, ["prod"]).expect("selector"),
            ]);
        assert!(should_filter_all_abouts_by_dimensions(&by_selector));
        assert_eq!(index_dimension_ids(&by_selector), vec!["incident", "prod"]);

        let negative_only = DimensionSelection::except(["task"])
            .with_all_about_scope()
            .with_selectors([LabelSelector::new(
                "customer",
                LabelSelectorOperator::NotIn,
                ["acme"],
            )
            .expect("selector")]);
        assert!(!should_filter_all_abouts_by_dimensions(&negative_only));
        assert!(index_dimension_ids(&negative_only).is_empty());
    }

    fn scoped_conversation_bundle() -> KmpBundle {
        KmpBundle::new(
            CaseId::new("question:a").expect("case id should be valid"),
            Role::new("temporal-reader").expect("role should be valid"),
            BundleNode::new(
                "question:a",
                "question",
                "Question A",
                "Test question",
                "ACTIVE",
                Vec::new(),
                BTreeMap::new(),
            ),
            vec![
                memory_dimension_node("label:v1:question%3Aa:conversation:conversation%3Aalpha"),
                memory_dimension_node("label:v1:question%3Aa:conversation:conversation%3Abeta"),
                claim_node("claim:alpha"),
                claim_node("claim:beta"),
            ],
            vec![
                contains_entry(
                    "label:v1:question%3Aa:conversation:conversation%3Aalpha",
                    "claim:alpha",
                    1,
                ),
                contains_entry(
                    "label:v1:question%3Aa:conversation:conversation%3Abeta",
                    "claim:beta",
                    2,
                ),
                cross_scope_constraint("claim:beta", "claim:alpha"),
            ],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("test bundle should be valid")
    }

    fn scoped_conversation_bundle_with_supports() -> KmpBundle {
        KmpBundle::new(
            CaseId::new("question:a").expect("case id should be valid"),
            Role::new("temporal-reader").expect("role should be valid"),
            BundleNode::new(
                "question:a",
                "question",
                "Question A",
                "Test question",
                "ACTIVE",
                Vec::new(),
                BTreeMap::new(),
            ),
            vec![
                memory_dimension_node("label:v1:question%3Aa:conversation:conversation%3Aalpha"),
                memory_dimension_node("label:v1:question%3Aa:conversation:conversation%3Abeta"),
                claim_node("claim:alpha"),
                claim_node("claim:beta"),
                evidence_node("evidence:alpha"),
            ],
            vec![
                contains_entry(
                    "label:v1:question%3Aa:conversation:conversation%3Aalpha",
                    "claim:alpha",
                    1,
                ),
                contains_entry(
                    "label:v1:question%3Aa:conversation:conversation%3Abeta",
                    "claim:beta",
                    2,
                ),
                supports("claim:beta", "claim:alpha"),
                supports("evidence:alpha", "claim:alpha"),
            ],
            Vec::new(),
            BundleMetadata::initial("test"),
        )
        .expect("test bundle should be valid")
    }

    fn memory_dimension_node(node_id: &str) -> BundleNode {
        BundleNode::new(
            node_id,
            "memory_dimension",
            node_id,
            "Conversation scope",
            "ACTIVE",
            Vec::new(),
            BTreeMap::new(),
        )
    }

    fn claim_node(node_id: &str) -> BundleNode {
        BundleNode::new(
            node_id,
            "claim",
            node_id,
            "Claim",
            "ACTIVE",
            Vec::new(),
            BTreeMap::new(),
        )
    }

    fn evidence_node(node_id: &str) -> BundleNode {
        BundleNode::new(
            node_id,
            "memory_evidence",
            node_id,
            "Evidence",
            "ACTIVE",
            Vec::new(),
            BTreeMap::new(),
        )
    }

    fn contains_entry(scope_id: &str, target_node_id: &str, sequence: u32) -> BundleRelationship {
        BundleRelationship::new(
            scope_id,
            target_node_id,
            "contains_entry",
            RelationExplanation::new(RelationSemanticClass::Structural)
                .with_dimension("conversation")
                .with_scope_id(scope_id)
                .with_sequence(sequence),
        )
    }

    fn cross_scope_constraint(source_node_id: &str, target_node_id: &str) -> BundleRelationship {
        BundleRelationship::new(
            source_node_id,
            target_node_id,
            "contextual_constraint",
            RelationExplanation::new(RelationSemanticClass::Constraint)
                .with_rationale("Off-scope relation must not leak through exact scope filtering.")
                .with_confidence("medium"),
        )
    }

    fn supports(source_node_id: &str, target_node_id: &str) -> BundleRelationship {
        BundleRelationship::new(
            source_node_id,
            target_node_id,
            "supports",
            RelationExplanation::new(RelationSemanticClass::Evidential)
                .with_rationale("Support relation for scoped filtering.")
                .with_confidence("medium"),
        )
    }
}
