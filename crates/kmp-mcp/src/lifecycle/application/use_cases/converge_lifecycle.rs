use crate::lifecycle::application::use_cases::defer_plugin_cache_pruning::DeferPluginCachePruning;
use crate::lifecycle::application::use_cases::install_lexical_bridge::InstallLexicalBridge;
use crate::lifecycle::domain::bridge_installation::BridgeInstallation;
use crate::lifecycle::domain::cache_deferral::CacheDeferral;
use crate::lifecycle::domain::engine_install_dir::EngineInstallDir;
use crate::lifecycle::domain::host::Host;
use crate::lifecycle::domain::host_convergence::HostConvergence;
use crate::lifecycle::domain::host_engine_proof::HostEngineProof;
use crate::lifecycle::domain::host_installation::HostInstallation;
use crate::lifecycle::domain::host_skip_reason::HostSkipReason;
use crate::lifecycle::domain::lifecycle_action::LifecycleAction;
use crate::lifecycle::domain::lifecycle_error::LifecycleError;
use crate::lifecycle::domain::lifecycle_plan::LifecyclePlan;
use crate::lifecycle::domain::lifecycle_receipt::LifecycleReceipt;
use crate::lifecycle::domain::lifecycle_request::LifecycleRequest;
use crate::lifecycle::domain::plugin_tree_parity::PluginTreeParity;
use crate::lifecycle::domain::release_version::ReleaseVersion;
use crate::lifecycle::domain::tree_digest::TreeDigest;
use crate::lifecycle::ports::bridge_store::BridgeStore;
use crate::lifecycle::ports::engine_store::EngineStore;
use crate::lifecycle::ports::host_gateway::HostGateway;
use crate::lifecycle::ports::plugin_cache::PluginCache;
use crate::lifecycle::ports::release_repository::ReleaseRepository;

/// Shared application orchestration behind the setup and update use cases.
pub(super) struct ConvergeLifecycle<'a> {
    hosts: &'a dyn HostGateway,
    releases: &'a dyn ReleaseRepository,
    engines: &'a dyn EngineStore,
    caches: &'a dyn PluginCache,
    tables: &'a dyn BridgeStore,
}

impl<'a> ConvergeLifecycle<'a> {
    pub fn new(
        hosts: &'a dyn HostGateway,
        releases: &'a dyn ReleaseRepository,
        engines: &'a dyn EngineStore,
        caches: &'a dyn PluginCache,
        tables: &'a dyn BridgeStore,
    ) -> Self {
        Self {
            hosts,
            releases,
            engines,
            caches,
            tables,
        }
    }

    pub fn execute(&self, request: LifecycleRequest) -> Result<LifecycleReceipt, LifecycleError> {
        let inventory = self.hosts.inventory();
        let installed = inventory.installed().to_vec();
        let target = self.target_for(&request)?;
        let found = self.hosts.available_hosts();
        let mut unusable = self.unusable_hosts(&request, &installed, &found)?;
        // A host whose inventory could not be read is left alone with its
        // reason when nobody asked for it, and is the failure when somebody
        // did; it never stops the hosts that answered (S11).
        for (host, reason) in inventory.unreadable() {
            if request.requested_hosts().contains(host) {
                return Err(LifecycleError::InvalidHostResponse(format!(
                    "{host} could not be inspected: {reason}"
                )));
            }
            unusable.push(HostSkipReason::InventoryFailed {
                host: *host,
                detail: reason.clone(),
            });
        }
        let usable = |host: &Host| !unusable.iter().any(|reason| reason.host() == *host);
        let available: Vec<Host> = found.into_iter().filter(|host| usable(host)).collect();
        let converging: Vec<HostInstallation> = installed
            .iter()
            .filter(|installation| usable(&installation.host()))
            .cloned()
            .collect();
        let plan = LifecyclePlan::decide(&request, &converging, &available, target)?;
        let skipped: Vec<HostConvergence> = unusable
            .iter()
            .filter(|reason| !plan.hosts().contains(&reason.host()))
            .map(|reason| {
                let previous = installed
                    .iter()
                    .find(|installation| installation.host() == reason.host())
                    .cloned();
                HostConvergence::skipped(reason, previous, plan.target().clone())
            })
            .collect();
        if plan.is_dry_run() {
            let selected = plan
                .hosts()
                .iter()
                .map(|host| {
                    let previous = installed
                        .iter()
                        .find(|installation| installation.host() == *host)
                        .cloned();
                    HostConvergence::planned(plan.action(), *host, previous, plan.target().clone())
                })
                .chain(skipped)
                .collect();
            return Ok(LifecycleReceipt::planned(
                plan.action(),
                plan.target().clone(),
                selected,
            ));
        }

        let artifact = match self.engines.running_engine(plan.target())? {
            Some(artifact) => artifact,
            None => self.releases.engine(plan.target())?,
        };
        artifact.require_release(plan.target())?;
        self.engines.stage_and_prove(&artifact, plan.target())?;

        let mut converged = Vec::new();
        let mut host_results = Vec::new();
        let mut proofs = Vec::new();
        for host in plan.hosts() {
            let previous = installed
                .iter()
                .find(|installation| installation.host() == *host)
                .cloned();
            let installation = match plan.action() {
                LifecycleAction::Update => self.hosts.refresh(*host, plan.target())?,
                LifecycleAction::Setup => match previous.as_ref() {
                    // Kept as it is only when it is really there: a registry
                    // entry whose directory is gone, or a registration with
                    // no skills, is refreshed instead (S13).
                    Some(installation)
                        if installation.participates_in_convergence()
                            && installation.require_release(plan.target()).is_ok()
                            && self
                                .hosts
                                .verify_on_disk(installation, plan.target())
                                .is_ok() =>
                    {
                        installation.clone()
                    }
                    Some(_) => self.hosts.refresh(*host, plan.target())?,
                    None => self.hosts.provision(*host, plan.target())?,
                },
            };
            installation.require_release(plan.target())?;
            // "Completed" is said only of what is on disk (S12, S13).
            self.hosts.verify_on_disk(&installation, plan.target())?;
            if host.owns_plugin_engine() {
                let destination = EngineInstallDir::new(installation.root().engine_dir())?;
                let executable = self.engines.install(&artifact, &destination)?;
                proofs.push(HostEngineProof::new(
                    *host,
                    self.engines.prove(&executable, plan.target())?,
                ));
            }
            host_results.push(HostConvergence::completed(
                plan.action(),
                previous,
                installation.clone(),
            ));
            converged.push(installation);
        }

        let plugin_tree = self.require_equal_plugin_trees(&converged)?;
        // Only now: the release is installed, its tools answered, every host
        // points at it, and both trees agree. Before that moment a superseded
        // version is still a rollback (#451). It is still not the moment to
        // delete one — a session opened before this update is reading its
        // skills out of exactly that directory (#521) — so the convergence
        // says what it superseded and the next process start collects it.
        let deferred = self.defer_superseded(&converged, plan.target());

        // PATH is the final mutation only when a converged host actually
        // consumes it. If a prior gate failed, the previous shared engine is
        // untouched; a Claude-only plan never mutates it at all.
        if let Some(shared_consumer) = converged
            .iter()
            .find(|installation| !installation.host().owns_plugin_engine())
        {
            let primary = self.engines.install(&artifact, plan.install_dir())?;
            proofs.push(HostEngineProof::new(
                shared_consumer.host(),
                self.engines.prove(&primary, plan.target())?,
            ));
        }

        // Last, and never a gate. The engine is installed, its tools have
        // answered and every host points at it; a retrieval aid that could
        // not be fetched does not undo any of that (#517).
        let lexical_bridge = self.install_lexical_bridge(&request, plan.target());
        host_results.extend(skipped);

        Ok(LifecycleReceipt::completed(
            plan.action(),
            plan.target().clone(),
            host_results,
            proofs,
            plugin_tree,
            deferred,
            lexical_bridge,
        ))
    }

    /// The hosts a run that names no host leaves alone. A host whose
    /// connection comes from a package KMP cannot install (Pi's
    /// `pi-runtime`) is skipped unless that package is a usable
    /// registration — whether setup found it on PATH or an earlier run
    /// installed it and the package has since gone — so Pi never fails a
    /// setup or update for every other host. Naming the host explicitly still
    /// insists on it, and fails with the remedy.
    fn unusable_hosts(
        &self,
        request: &LifecycleRequest,
        installed: &[HostInstallation],
        found: &[Host],
    ) -> Result<Vec<HostSkipReason>, LifecycleError> {
        if !request.names_no_hosts() {
            return Ok(Vec::new());
        }
        let would_converge = |host: Host| {
            installed.iter().any(|installation| {
                installation.host() == host && installation.participates_in_convergence()
            }) || (request.autodetects_hosts() && found.contains(&host))
        };
        let mut unusable = Vec::new();
        for host in Host::CONVERGENCE_ORDER {
            if host.external_package().is_none() || !would_converge(host) {
                continue;
            }
            if let Some(reason) =
                HostSkipReason::for_status(host, &self.hosts.runtime_status(host)?)
            {
                unusable.push(reason);
            }
        }
        Ok(unusable)
    }

    /// The machine's table, or a reported reason there is none.
    fn install_lexical_bridge(
        &self,
        request: &LifecycleRequest,
        target: &ReleaseVersion,
    ) -> BridgeInstallation {
        let Some(destination) = request.bridge_dir() else {
            return BridgeInstallation::Unavailable {
                reason: "this platform has no user data directory to install a table into"
                    .to_string(),
            };
        };
        InstallLexicalBridge::new(self.releases, self.tables).execute(
            request.bridge(),
            destination,
            target,
        )
    }

    /// Housekeeping, never a gate, and never immediate: a cache that will not
    /// tidy up does not undo a convergence that is already proved, and a
    /// convergence that removed a live session's skill root would not be
    /// tidying up at all (#521). Only a versioned plugin cache has superseded
    /// releases; a Pi agent home is not one, and its siblings are the user's
    /// own directories (#849).
    fn defer_superseded(
        &self,
        converged: &[HostInstallation],
        target: &ReleaseVersion,
    ) -> Vec<(Host, CacheDeferral)> {
        let defer = DeferPluginCachePruning::new(self.caches);
        converged
            .iter()
            .filter(|installation| installation.host().installs_plugin_tree())
            .filter_map(|installation| {
                let deferral = defer.execute(installation.root(), target);
                (!deferral.is_empty()).then(|| (installation.host(), deferral))
            })
            .collect()
    }

    fn target_for(&self, request: &LifecycleRequest) -> Result<ReleaseVersion, LifecycleError> {
        match request.target() {
            Some(version) => Ok(version.clone()),
            None if request.action() == LifecycleAction::Setup => Ok(ReleaseVersion::current()),
            None => self.releases.latest(),
        }
    }

    /// Only hosts that install the marketplace plugin tree take part; a
    /// Pi agent home is never one, and digesting such a home made every
    /// convergence fail (#849).
    fn require_equal_plugin_trees(
        &self,
        installations: &[HostInstallation],
    ) -> Result<Option<TreeDigest>, LifecycleError> {
        let digests = installations
            .iter()
            .filter(|installation| installation.host().installs_plugin_tree())
            .map(|installation| {
                self.engines
                    .digest_tree(installation.root())
                    .map(|digest| (installation.host(), digest))
            })
            .collect::<Result<Vec<_>, _>>()?;
        PluginTreeParity::of(digests).require_identical()
    }
}
