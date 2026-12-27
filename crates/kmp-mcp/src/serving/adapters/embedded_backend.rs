use super::cross_language_judge::CrossLanguageJudge;
use super::curate_doubt_cache::CurateDoubtCache;
use super::curate_review_cache::CurateReviewCache;
use super::doubt_band_judge::DoubtBandJudge;
use super::embedded::{
    CommittedHistoryNotice, EmbeddedAskTool, EmbeddedCondenseTool, EmbeddedCurateTool,
    EmbeddedIngestTool, EmbeddedInspectTool, EmbeddedNearTool, EmbeddedReadTelemetry,
    EmbeddedRelabelTool, EmbeddedRelateTool, EmbeddedSummariesAuditTool, EmbeddedTemporalMoveTool,
    EmbeddedTraceTool, EmbeddedVisualProjectionTool, EmbeddedWakeTool, FrozenRecallReads,
};
use super::judgement_reranker::JudgementReranker;
use super::lexical_index::lexical_sidecar::LexicalSidecar;
#[cfg(test)]
use super::lexical_index_config::LexicalIndexConfig;
use super::observed_judgement::ObservedJudgement;
use super::process_frozen_recalls::ProcessFrozenRecalls;
use super::store_config_loads::StoreConfigLoads;
use super::verdict_book_access::VerdictBookAccess;
use super::verdict_ledger::VerdictLedger;
use super::wake_focus_judge::WakeFocusJudge;
use super::write_expansions_config::WriteExpansionsConfig;
use super::write_relations_config::WriteRelationsConfig;
use crate::contract::{TIME_TOOL, TimeMove};
use crate::curate::domain::lifecycle_mode::LifecycleMode;
use crate::curate::domain::partner_cap::PartnerCap;
use crate::curate::domain::partner_filter::PartnerFilter;
use crate::curate::domain::paths_corridor::PathsCorridor;
use crate::serving::judgement_site::JudgementSite;
use crate::serving::lexical_index_mode::LexicalIndexMode;
use crate::serving::ports::judgement_model::JudgementModel;
use crate::serving::ports::semantic_candidate_provider::SemanticCandidateProvider;
use crate::serving::tool_success_result;
use crate::serving::{KernelMcpToolBackend, KernelMcpToolFuture, ToolError};
use kmp_domain::TemporalDirection;
use kmp_embedded::{CommitNativeBundle, EmbeddedKernel};
use kmp_proto_mapping::v1beta1::{AskGate, LexicalBridge, LexicalIndexCache};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

/// In-process kernel backend: the same JSON argument builders and response
/// shapes as live mode, with the application service called directly instead
/// of a gRPC channel — identical tool JSON by construction.
pub struct EmbeddedKernelMcpBackend {
    kernel: EmbeddedKernel,
    data_dir: String,
    commit_native: Option<CommitNativeBundle>,
    /// What reads say while the store and its committed bundle disagree.
    committed_history: CommittedHistoryNotice,
    /// The word table `ask` bridges languages with, read once beside the
    /// store. Silent when none is installed.
    lexical_bridge: LexicalBridge,
    lexical_cache: Arc<LexicalIndexCache>,
    /// First pages of paged Wake and Ask reads, kept so their continuations
    /// cut pages instead of reading again while the store stands still.
    frozen_recalls: ProcessFrozenRecalls,
    semantic: Result<Option<Arc<dyn SemanticCandidateProvider>>, String>,
    /// TypeSafe Jev for `kmp_curate`, opted into per store. Off without
    /// `typesafe.json`; an error names why a present opt-in cannot run.
    judgement: Result<Option<Arc<dyn JudgementModel>>, String>,
    /// Verdicts already judged, beside the store (`judgements.sqlite3`):
    /// only with a working `typesafe.json`, unless `judgement-book.json`
    /// turns it off.
    ledger: Option<Arc<VerdictLedger>>,
    /// Ask re-ranking by the same model, opted into separately because it
    /// sends text on every Ask.
    rerank: Result<Option<Arc<JudgementReranker>>, String>,
    /// Wake focused on its intent by the same model, its own opt-in.
    wake_focus: Result<Option<Arc<WakeFocusJudge>>, String>,
    /// The ask doubt band judged by the same model (`ask-judge.json`).
    doubt_band: Result<Option<Arc<DoubtBandJudge>>, String>,
    /// The same model as the cross-language judge of Ask
    /// (`ask-cross-language.json`).
    cross_language: Result<Option<Arc<CrossLanguageJudge>>, String>,
    /// Relations proposed after each write, opted into by
    /// `write-relations.json` beside `typesafe.json`.
    write_relations: bool,
    /// Search expansions judged at write (`write-expansions.json` beside
    /// `typesafe.json`): off without the file; an error names why a present
    /// file cannot apply.
    write_expansions: Result<Option<WriteExpansionsConfig>, String>,
    /// Whether and how focused reviews propose write-time lifecycle pairs
    /// (`write-relations.json` `lifecycle`).
    lifecycle: LifecycleMode,
    /// The largest about a review without `focus` pairs orphans in:
    /// `curate.json` `partner_facts`, the default without it, or what an
    /// evaluation names.
    partner_cap: PartnerCap,
    /// What the pairs of that partner round must pass (`curate.json`
    /// `partner_filter`, off by default).
    partner_filter: PartnerFilter,
    /// Whether a goal path search reads its corridor (`curate.json`
    /// `paths_corridor`, on by default).
    paths_corridor: PathsCorridor,
    /// The anchored ask gate: [`AskGate::STORE_DEFAULT`] (on) unless
    /// `ask-gate.json` beside the store says otherwise; a file that cannot
    /// apply is reported and the default stands.
    ask_gate: Option<AskGate>,
    curate_reviews: CurateReviewCache,
    curate_doubts: CurateDoubtCache,
    /// The lexical index beside the store (`lexical-index.sqlite3`),
    /// followed after writes and before asks and, by default, answering every
    /// ask it can hold (P13); `KMP_LEXICAL_INDEX` chooses (`off`, `shadow`,
    /// `verify`).
    lexical: LexicalSidecar,
}

impl EmbeddedKernelMcpBackend {
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        Self::open_with_engine(
            data_dir,
            kmp_embedded::default_engine_for_data_dir(data_dir),
        )
    }

    /// `engine` is what a fresh directory gets; an existing one must agree
    /// (ADR-018). `None` defers to the directory, or the default.
    pub fn open_with_engine(
        data_dir: &Path,
        engine: Option<kmp_embedded::StorageEngine>,
    ) -> Result<Self, String> {
        Self::open_with_engine_and_commit_native(data_dir, engine, None)
    }

    pub fn open_with_engine_and_commit_native(
        data_dir: &Path,
        engine: Option<kmp_embedded::StorageEngine>,
        commit_native: Option<CommitNativeBundle>,
    ) -> Result<Self, String> {
        let kernel = EmbeddedKernel::open_with_engine(data_dir, engine)
            .map_err(|error| error.to_string())?;
        // Before anything reads: a pull or a fresh clone is caught up, and an
        // interrupted write is published, whenever the histories prove it.
        let committed_history = commit_native
            .as_ref()
            .map(|bundle| CommittedHistoryNotice::on_open(bundle, kernel.store()))
            .unwrap_or_default();
        let loads = StoreConfigLoads::load(data_dir, VerdictBookAccess::Open);
        loads.report(data_dir).emit();
        let StoreConfigLoads {
            judgement,
            // Reported above; no judging site needs it.
            jev_provider: _,
            ledger,
            rerank,
            wake_focus,
            doubt_band,
            cross_language,
            write_relations,
            write_expansions,
            lexical_bridge,
            semantic,
            ask_gate,
            curate,
            index_limits,
        } = loads;
        let lifecycle = write_relations
            .as_ref()
            .map(WriteRelationsConfig::lifecycle)
            .unwrap_or_default();
        let (partner_cap, partner_filter, paths_corridor) =
            curate.unwrap_or((PartnerCap::DEFAULT, PartnerFilter::Off, PathsCorridor::On));
        let lexical = LexicalSidecar::open(
            data_dir,
            LexicalIndexMode::from_env(),
            index_limits.unwrap_or_default(),
        );
        Ok(Self {
            kernel,
            data_dir: data_dir.display().to_string(),
            commit_native,
            committed_history,
            lexical_bridge,
            lexical_cache: Arc::default(),
            frozen_recalls: ProcessFrozenRecalls::default(),
            semantic,
            judgement,
            ledger: ledger.ok().flatten(),
            rerank,
            wake_focus,
            doubt_band,
            cross_language,
            write_relations: write_relations.is_some(),
            write_expansions,
            lifecycle,
            // An evaluation hook; a release build reads only curate.json.
            partner_cap: crate::environment::eval_hooks::partner_facts()
                .as_deref()
                .and_then(PartnerCap::named)
                .unwrap_or(partner_cap),
            partner_filter,
            paths_corridor,
            ask_gate: ask_gate.unwrap_or(AskGate::STORE_DEFAULT),
            curate_reviews: CurateReviewCache::default(),
            curate_doubts: CurateDoubtCache::default(),
            lexical,
        })
    }

    /// The store's judgement observed for one call site, when it can run.
    fn observed(&self, site: JudgementSite) -> Option<ObservedJudgement> {
        match &self.judgement {
            Ok(Some(model)) => Some(ObservedJudgement::at_site(
                model,
                self.ledger.as_ref(),
                site,
            )),
            _ => None,
        }
    }

    /// The table `ask` bridges languages with on this store.
    pub fn lexical_bridge(&self) -> &LexicalBridge {
        &self.lexical_bridge
    }

    /// The storage engine this session's store is on.
    pub fn engine(&self) -> kmp_embedded::StorageEngine {
        self.kernel.engine()
    }

    /// The same backend with the lexical sidecar in `mode`, whatever
    /// `KMP_LEXICAL_INDEX` says: for tests that must not share one process
    /// environment.
    #[cfg(test)]
    pub(crate) fn with_lexical_index(mut self, mode: LexicalIndexMode) -> Self {
        let data_dir = std::path::Path::new(&self.data_dir);
        let limits = LexicalIndexConfig::load(data_dir).unwrap_or_default();
        self.lexical = LexicalSidecar::open(data_dir, mode, limits);
        self
    }

    pub fn data_dir(&self) -> &str {
        &self.data_dir
    }

    /// The opened kernel, for composition roots that mount additional
    /// in-process surfaces (the viewer) over this same session's store.
    pub fn kernel(&self) -> &EmbeddedKernel {
        &self.kernel
    }
}

impl KernelMcpToolBackend for EmbeddedKernelMcpBackend {
    fn backend_name(&self) -> &'static str {
        "embedded"
    }

    fn bridges_languages(&self) -> bool {
        !self.lexical_bridge.is_silent()
    }

    /// Each tool whose Jev opt-in took effect when the store opened: the
    /// review and summary audit with `typesafe.json` and a key, Wake with
    /// `wake-focus.json`, Ask with `rerank.json`, `ask-judge.json` or
    /// `ask-cross-language.json`, the
    /// writer with `write-relations.json` or `write-expansions.json`.
    fn open_world_tools(&self) -> Vec<&'static str> {
        if !matches!(self.judgement, Ok(Some(_))) {
            return Vec::new();
        }
        let mut tools = vec!["kmp_curate", "kmp_summaries_audit"];
        if matches!(self.wake_focus, Ok(Some(_))) {
            tools.push("kmp_wake");
        }
        if matches!(self.rerank, Ok(Some(_)))
            || matches!(self.doubt_band, Ok(Some(_)))
            || matches!(self.cross_language, Ok(Some(_)))
        {
            tools.push("kmp_ask");
        }
        if self.write_relations || matches!(self.write_expansions, Ok(Some(_))) {
            tools.push("kmp_write_memory");
        }
        tools
    }

    fn call_tool<'a>(&'a self, name: &'a str, arguments: &'a Value) -> KernelMcpToolFuture<'a> {
        Box::pin(async move {
            let writes = writes_memory(name);
            if !writes && let Some(bundle) = &self.commit_native {
                self.committed_history.refresh(bundle, self.kernel.store());
            }
            let outcome = self.dispatch(name, arguments).await;
            // A write the log now holds is followed by the lexical sidecar
            // at once (DESIGN L6); asks follow whatever other writers did.
            if outcome.is_ok() && writes {
                self.lexical.catch_up(self.kernel.store(), None).await;
                if let Ok(Some(semantic)) = &self.semantic {
                    semantic.warm(written_texts(arguments));
                }
                if let Some(bundle) = &self.commit_native {
                    self.committed_history.note_published(bundle);
                }
            }
            outcome.map(|result| self.committed_history.qualify(name, result))
        })
    }
}

/// The texts of the entries a write stored, in its own arguments: a dry run
/// stored none.
fn written_texts(arguments: &Value) -> Vec<String> {
    if arguments.get("dry_run").and_then(Value::as_bool) == Some(true) {
        return Vec::new();
    }
    arguments
        .pointer("/memory/entries")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("text").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// Whether a tool can append to the store's log.
fn writes_memory(name: &str) -> bool {
    matches!(
        name,
        "kmp_ingest"
            | "kernel_remember"
            | "kernel_ingest_context"
            | "kmp_curate"
            | "kmp_relabel"
            | "kmp_condense"
    )
}

impl EmbeddedKernelMcpBackend {
    async fn dispatch(&self, name: &str, arguments: &Value) -> Result<Value, ToolError> {
        let service = self.kernel.service();
        let observer = self.kernel.quality_observer();
        {
            let telemetry = EmbeddedReadTelemetry::new(observer.as_ref());
            match name {
                "kmp_ingest" | "kernel_remember" | "kernel_ingest_context" => {
                    EmbeddedIngestTool::new(
                        &service,
                        self.commit_native.as_ref(),
                        self.kernel.store(),
                    )
                    .call(arguments)
                    .await
                }
                "kmp_wake" => {
                    EmbeddedWakeTool::new(
                        &service,
                        telemetry,
                        &self.wake_focus,
                        FrozenRecallReads::new(&self.frozen_recalls, &service),
                    )
                    .call(arguments)
                    .await
                }
                "kmp_ask" => {
                    EmbeddedAskTool::new(
                        &service,
                        telemetry,
                        &self.lexical_bridge,
                        &self.semantic,
                        &self.rerank,
                        &self.lexical_cache,
                        FrozenRecallReads::new(&self.frozen_recalls, &service),
                    )
                    .with_gate(self.ask_gate)
                    .with_doubt_band(&self.doubt_band)
                    .with_cross_language(&self.cross_language)
                    .with_lexical_sidecar(&self.lexical, self.kernel.store())
                    .call(arguments)
                    .await
                }
                TIME_TOOL => {
                    let (direction, name) = match TimeMove::from_arguments(arguments)? {
                        TimeMove::Near => {
                            return EmbeddedNearTool::new(&service).call(arguments).await;
                        }
                        TimeMove::Goto => (TemporalDirection::Goto, "goto"),
                        TimeMove::Rewind => (TemporalDirection::Rewind, "rewind"),
                        TimeMove::Forward => (TemporalDirection::Forward, "forward"),
                    };
                    EmbeddedTemporalMoveTool::new(&service, direction, name)
                        .call(arguments)
                        .await
                }
                "kmp_relate" => {
                    EmbeddedRelateTool::new(&service, telemetry, &self.lexical_bridge)
                        .call(arguments)
                        .await
                }
                "kmp_curate" => {
                    let observed = self.observed(JudgementSite::of_curate(arguments));
                    // Internal: the write dispatcher asks which proposed
                    // search expansions belong to their memories. Nothing
                    // is kept without the store's opt-in and a working Jev.
                    if arguments.get("mode").and_then(Value::as_str) == Some("judge_expansions") {
                        let answer = match (&self.write_expansions, &observed, &self.judgement) {
                            (Ok(Some(config)), Some(model), _) => {
                                super::expansion_judge::judge_expansions(model, config, arguments)
                                    .await
                            }
                            (Ok(None), _, _) => json!({"enabled": false,
                                "reason": "the store has not opted in (write-expansions.json beside typesafe.json)"}),
                            (Err(error), _, _) => json!({"enabled": false, "reason": error}),
                            (_, None, Err(error)) => json!({"enabled": false,
                                "reason": format!("Jev cannot run: {error}")}),
                            (_, None, Ok(_)) => json!({"enabled": false,
                                "reason": "write expansions need typesafe.json beside the store"}),
                        };
                        return Ok(tool_success_result(answer));
                    }
                    let (judgement, warning) = match (&observed, &self.judgement) {
                        (Some(model), _) => (Some(model as &dyn JudgementModel), None),
                        (None, Err(error)) => (None, Some(error.as_str())),
                        (None, Ok(_)) => (None, None),
                    };
                    // Internal: the write dispatcher asks for the relations
                    // the memories it just wrote are missing. Off unless the
                    // store opted in and Jev can run.
                    let mut arguments = arguments.clone();
                    if arguments.get("mode").and_then(Value::as_str) == Some("write_proposals") {
                        if !self.write_relations || judgement.is_none() {
                            return Ok(tool_success_result(json!({"enabled": false})));
                        }
                        arguments["mode"] = json!("review");
                    }
                    let arguments = &arguments;
                    EmbeddedCurateTool::new(
                        &service,
                        telemetry,
                        &self.lexical_bridge,
                        judgement,
                        warning,
                        &self.curate_reviews,
                        &self.curate_doubts,
                    )
                    .with_lifecycle(self.lifecycle)
                    .with_partners(self.partner_cap, self.partner_filter)
                    .with_paths_corridor(self.paths_corridor)
                    .call(arguments)
                    .await
                }
                "kmp_trace" => {
                    EmbeddedTraceTool::new(&service, telemetry)
                        .call(arguments)
                        .await
                }
                "kmp_inspect" => EmbeddedInspectTool::new(&service).call(arguments).await,
                "kmp_relabel" => {
                    EmbeddedRelabelTool::new(
                        &service,
                        self.commit_native.as_ref(),
                        self.kernel.store(),
                    )
                    .call(arguments)
                    .await
                }
                "kmp_condense" => {
                    EmbeddedCondenseTool::new(
                        &service,
                        self.commit_native.as_ref(),
                        self.kernel.store(),
                    )
                    .call(arguments)
                    .await
                }
                // The one read that is made off the event log rather than
                // the projections: a summary's earlier revisions are what
                // say whether the text moved after it was written.
                "kmp_summaries_audit" => {
                    let observed = self.observed(JudgementSite::Summaries);
                    let judgement = observed.as_ref().map(|model| model as &dyn JudgementModel);
                    EmbeddedSummariesAuditTool::new(self.kernel.store(), judgement)
                        .call(arguments)
                        .await
                }
                "kmp_view_read_nodes" => {
                    super::embedded::EmbeddedMemoryNodesTool::new(&service)
                        .call(arguments)
                        .await
                }
                "kmp_view_read_projection" => {
                    EmbeddedVisualProjectionTool::new(&service)
                        .call(arguments)
                        .await
                }
                other => Err(ToolError::unknown_tool(format!(
                    "unknown KMP tool `{other}`"
                ))),
            }
        }
    }
}
