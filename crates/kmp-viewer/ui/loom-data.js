/* KMP ChronoLoom — the data use cases.
   Loading an about, its projection at the right rung, and the telemetry
   aligned over the window. These orchestrate the backend port and hand the
   results to the state; rendering is the scene's and the panels' business.
   Exposes KMP_APP.data. */
"use strict";

globalThis.KMP_APP = globalThis.KMP_APP || {};

KMP_APP.data = (() => {
  const { model, view, sync, tracePick } = KMP_APP.state;
  const fetchProjection = (...args) => KMP_APP.api.fetchProjection(...args);
  const api = (...args) => KMP_APP.api.call(...args);
  const showError = (message) => KMP_APP.dom.showError(message);

  function lanesFromProjection(projection, entries) {
    if (entries.length) return KMP_LOOM.buildLanes(entries);
    const counts = new Map();
    const source = (projection.clusters || []).length
      ? projection.clusters
      : projection.bins || [];
    for (const item of source) {
      counts.set(
        item.dimension,
        (counts.get(item.dimension) || 0) + Number(item.total || 0),
      );
    }
    for (const dimension of projection.included_dimensions || []) {
      if (!counts.has(dimension)) counts.set(dimension, 0);
    }
    return [...counts].map(([name, count], index) => ({
      name,
      index,
      count,
      scopes: new Map(),
    }));
  }

  // Index every currently projected owner for selection and evidence panels.
  // The individual projections still define the separate scene planes.
  function refreshEntries() {
    const projections = [{about: model.about, projection: model.projection || {}},
      ...model.layerProjections];
    const entries = projections.flatMap(({about, projection}) =>
      (projection.entries || []).map(KMP_LOOM.entryModel).map((entry) => ({...entry, about})));
    model.byRef = new Map(entries.map((entry) => [entry.ref, entry]));
    model.entries = [...model.byRef.values()].sort(KMP_LOOM.compareModels);
    model.total = projections.reduce((count, {projection}) => count + Number(projection.page?.total || 0), 0);
    model.lanes = lanesFromProjection(model.projection, model.entries);
    model.proofEdges = projections.flatMap(({ projection }) => projection.relations || []).map((edge) => ({
      ...edge,
      source: edge.from,
      target: edge.to,
    }));
    const classified = KMP_LOOM.classifyEdges(model.proofEdges, (ref) =>
      model.byRef.has(ref),
    );
    model.edges = classified.arcs;
    model.supersessions = classified.supersessions;
    model.contradictions = classified.contradictions;
    model.supersededRefs = new Set(
      classified.supersessions.map((edge) => edge.target),
    );
  }

  function applyProjection(projection, lod) {
    model.projection = projection;
    model.currentLod = lod;
    model.maxMarksPerLane = KMP_LOOM.maxMarksPerLane(projection);
    // Label aggregates stay distinct from individual memories.
    model.bins = KMP_LOOM.foldAggregates(projection.bins);
    model.clusters = KMP_LOOM.foldAggregates(projection.clusters);
    refreshEntries();
    const fullSpan = view.full && view.full.t1 - view.full.t0;
    if (
      !view.layerAbouts.length &&
      fullSpan &&
      view.t1 - view.t0 >= fullSpan * 0.999
    ) {
      model.overviewBins = model.bins;
    }
    KMP_APP.viewport.updateAxisLens();
    KMP_APP.panels.renderRail();
    KMP_APP.panels.renderStats();
    KMP_APP.panels.refreshSearch();
    KMP_APP.scene.requestDraw();
    KMP_APP.scene.drawNavigator();
    return KMP_APP.layers?.load();
  }

  /* Only the newest window's read is worth its cost: each one makes the
     server read the whole about. A newer request aborts the older one,
     which also takes it out of the server's queue. */
  let projectionRead = null;
  function supersedeProjectionRead() {
    projectionRead?.abort();
    projectionRead = typeof AbortController === "function" ? new AbortController() : null;
    return projectionRead?.signal;
  }

  async function loadProjection() {
    if (!model.about || !view.full) return;
    KMP_APP.layers?.invalidate();
    const generation = ++model.loadGeneration;
    const signal = supersedeProjectionRead();
    const width = Math.max(1, KMP_APP.scene.canvas().clientWidth || 1);
    const msPerPx = (view.t1 - view.t0) / width;
    let lod =
      view.requestedLod ||
      KMP_LOOM.lodFor(msPerPx, width, model.maxMarksPerLane);
    const bins = Math.max(24, Math.min(512, Math.floor(width / 7)));
    const fetchAt = (level) =>
      fetchProjection(
        model.about,
        view.clock,
        new Date(Math.round(view.t0)).toISOString(),
        new Date(Math.round(view.t1)).toISOString(),
        level,
        bins,
        KMP_LOOM.labelQuery(view.selectors),
        signal,
      );
    try {
      let projection = await fetchAt(lod);
      if (generation !== model.loadGeneration) return;
      // The projection is the authority for the detail it actually carries.
      // HTTP and MCP Apps both serialize this field; retaining the request is
      // only a compatibility fallback for older fixture adapters.
      lod = projection.level_of_detail || lod;
      const resolvedLod = KMP_LOOM.lodFor(
        msPerPx,
        width,
        KMP_LOOM.maxMarksPerLane(projection),
      );
      if (!view.requestedLod && resolvedLod !== lod) {
        projection = await fetchAt(resolvedLod);
        if (generation !== model.loadGeneration) return;
        lod = projection.level_of_detail || resolvedLod;
      }
      await applyProjection(projection, lod);
      if (generation !== model.loadGeneration) return;
      KMP_APP.dom.setNotice("partial", partialNotice(projection));
      showError("");
    } catch (error) {
      if (KMP_APP.api.aborted(error)) return;
      if (generation === model.loadGeneration) showError(error.message);
    }
  }

  const count = (value) => Number(value || 0).toLocaleString("en-US");

  /* What a partial projection leaves out, said for as long as the window
     shows it. A read takes the newest entries of an about up to the
     window's end; a Memories page takes the first entries of the window. */
  function partialNotice(projection) {
    const source = projection.source;
    if ((projection.missing || []).includes("visual_source_entries")) {
      return source && source.total > source.read
        ? `Showing the newest ${count(source.read)} of ${count(source.total)} memories up to this window's end; move the window earlier to see older ones`
        : "This about holds more memories than one read takes; the oldest are left out of this window";
    }
    if (projection.page?.has_more) {
      return `Showing ${count(projection.page.returned)} of ${count(projection.page.total)} memories in this window; zoom in to see the rest`;
    }
    return "";
  }

  /* A chip changed: the kernel filters, so the projection is asked again,
     and both faces hear about it. */
  async function setSelectors(selectors) {
    view.selectors = KMP_LOOM.normalizeSelectors(selectors);
    KMP_APP.panels.renderChips();
    if (!model.about) return;
    // The extent may move under a filter; re-probe like a fresh about.
    await KMP_APP.data.loadAbout(model.about, false);
    KMP_APP.sync.reportView();
  }

  function scheduleProjection() {
    clearTimeout(scheduleProjection.timer);
    scheduleProjection.timer = setTimeout(() => loadProjection(), 120);
  }

  /* An agent intent is atomic: its framed projection must load before its
     trace or selection applies, so the debounce is cancelled outright. */
  function cancelScheduledProjection() {
    clearTimeout(scheduleProjection.timer);
  }

  async function loadObservability(series = view.overlays) {
    view.overlays = [...new Set(series || [])];
    if (!view.overlays.length || !view.full) {
      model.observability = { series: [], exemplars: [] };
      KMP_APP.panels.renderPulseLegend();
      KMP_APP.scene.requestDraw();
      return;
    }
    try {
      model.observability = await api("/api/observability", {
        about: model.about,
        from_ms: Math.max(0, Math.floor(view.t0)),
        to_ms: Math.max(0, Math.ceil(view.t1)),
        series: view.overlays.join(","),
        limit: 4096,
      });
      if (model.observability.missing && model.observability.missing.length) {
        showError(
          `telemetry series unavailable: ${model.observability.missing.join(", ")}`,
        );
      }
      KMP_APP.panels.renderPulseLegend();
      KMP_APP.scene.requestDraw();
    } catch (error) {
      model.observability = { series: [], exemplars: [] };
      // Never reserve a permanent blank pulse band. The error remains
      // visible in the status slot long enough to diagnose; the lanes
      // immediately get their space back.
      view.overlays = [];
      KMP_APP.panels.renderPulseLegend();
      showError(error.message);
      KMP_APP.scene.requestDraw();
    }
  }

  function scheduleObservability() {
    if (!view.overlays.length) return;
    clearTimeout(scheduleObservability.timer);
    scheduleObservability.timer = setTimeout(() => loadObservability(), 120);
  }

  async function loadAbout(
    about,
    announce = true,
    { deferProjection = false, preserveOverview = false } = {},
  ) {
    const previouslyApplying = sync.applying;
    sync.applying = true;
    try {
      const generation = ++model.loadGeneration;
      // Episode carries exact cluster endpoints without downloading entry
      // bodies. It is the cheap extent probe; the next request uses that
      // exact visible range and the rung the screen can actually display.
      // A chip belongs to the about whose catalogue named it; a fresh
      // about starts without any, unless the caller is applying a snapshot
      // that carries them.
      if (about !== model.about && !previouslyApplying) view.selectors = [];
      const probe = await fetchProjection(
        about,
        view.clock,
        KMP_APP.api.EXTENT_FROM,
        KMP_APP.api.EXTENT_TO,
        "episode",
        128,
        KMP_LOOM.labelQuery(view.selectors),
        supersedeProjectionRead(),
      );
      if (generation !== model.loadGeneration) return;
      const combined = KMP_APP.layers
        ? await KMP_APP.layers.extent(
            about,
            view.clock,
            view.selectors,
            probe,
            preserveOverview,
          )
        : null;
      if (generation !== model.loadGeneration) return;
      const extent = KMP_LOOM.projectionExtent(probe);
      // The clicked about becomes the current about even when this clock is
      // empty: keeping the previous about's picture on screen presented
      // stale data as if it belonged to the one the user selected (#421).
      model.about = about;
      model.maxMarksPerLane = KMP_LOOM.maxMarksPerLane(probe);
      model.overviewBins = combined
        ? combined.bins
        : KMP_LOOM.foldAggregates(probe.bins);
      const hasExtent = combined ? Boolean(combined.full) : Boolean(extent);
      if (hasExtent) {
        if (combined) view.full = combined.full;
        else view.full = KMP_LOOM.paddedExtent(extent);
        view.t0 = view.full.t0;
        view.t1 = view.full.t1;
        view.windowStack = [];
      }
      model.observability = { series: [], exemplars: [] };
      view.selectedRef = null;
      if (view.trace) {
        // The drawn path goes with the picture it was drawn on; its two ends
        // must not go on being reported as if it were still there.
        tracePick.from = null;
        tracePick.to = null;
      }
      view.trace = null;
      view.searchHits = new Set();
      view.hiddenLanes = new Set();
      KMP_APP.panels.renderChips();
      view.pinA = null;
      view.pinB = null;
      view.diff = null;
      view.focusRange = null;
      KMP_APP.panels.syncFocusButton();
      KMP_APP.panels.renderDiffPanel();
      KMP_APP.panels.hideTraceBox();
      KMP_APP.panels.renderDetailEmpty();
      if (!hasExtent) {
        // An explicit empty state for the active clock: zero entries, lanes
        // and relations, a cleared canvas and navigator, and the
        // empty-clock explanation — nothing announced, because there is no
        // range to share.
        view.full = null;
        view.windowStack = [];
        KMP_APP.dom.setNotice("partial", "");
        applyProjection(
          {
            entries: [],
            page: { total: 0 },
            bins: [],
            clusters: [],
            relations: [],
            metrics: probe.metrics || [],
            missing: probe.missing || [],
          },
          "atlas",
        );
        KMP_APP.viewport.setClock(view.clock, true, false);
        KMP_APP.panels.renderAbouts();
        KMP_APP.panels.renderRail();
        KMP_APP.panels.renderStats();
        KMP_APP.scene.requestDraw();
        KMP_APP.scene.drawNavigator();
        return;
      }
      KMP_APP.viewport.setClock(view.clock, true, false);
      if (!deferProjection) await loadProjection();
      KMP_APP.panels.renderAbouts();
      sync.applying = previouslyApplying;
      if (announce && !previouslyApplying) await KMP_APP.sync.viewOpen();
    } catch (error) {
      if (!KMP_APP.api.aborted(error)) showError(error.message);
    } finally {
      sync.applying = previouslyApplying;
    }
  }

  /* "All time" means all the store holds now, not all it held when the page
     read the extent: memories written since may stand outside it. The extent
     is read again and the window opened on it; the selection stays. */
  let allTimeRead = 0;
  async function showAllTime() {
    if (!model.about) return;
    const turn = ++allTimeRead;
    const { about } = model;
    const { clock, t0, t1 } = view;
    let known = null;
    try {
      // One about: the full-window projection that follows brings the
      // navigator's bins; several need theirs combined here.
      const combine = view.layerAbouts.length > 0;
      known = await KMP_APP.layers.extent(about, clock, view.selectors, null, combine);
    } catch (error) {
      if (turn === allTimeRead) showError(error.message);
    }
    // Another about, clock or window chosen while this read ran is newer.
    if (turn !== allTimeRead || about !== model.about || clock !== view.clock) return;
    if (t0 !== view.t0 || t1 !== view.t1) return;
    const remember = Boolean(view.full);
    if (known?.full) {
      view.full = known.full;
      if (known.bins.length) model.overviewBins = known.bins;
    }
    if (view.full) KMP_APP.viewport.setWindow(view.full.t0, view.full.t1, remember);
  }

  return {
    showAllTime,
    lanesFromProjection,
    applyProjection,
    partialNotice,
    refreshEntries,
    setSelectors,
    loadProjection,
    scheduleProjection,
    cancelScheduledProjection,
    loadObservability,
    scheduleObservability,
    loadAbout,
  };
})();
