/* KMP ChronoLoom — the loom's state.
   One place for everything the application knows: the memory model the
   kernel returned, the view the person is holding, and the sync ledger the
   shared aggregate advances. The objects are stable references — modules
   destructure them once and mutate properties, never reassign — so every
   module reads the same truth.
   Pure besides the data: no DOM, no renderer, no fetch. Exposes KMP_APP.state. */
"use strict";

globalThis.KMP_APP = globalThis.KMP_APP || {};

KMP_APP.state = (() => {
  /* What the kernel said: the current about, its projection, entries,
     lanes, relations and telemetry. */
  const model = {
    about: null,
    layerProjections: [],
    abouts: [],
    projection: null,
    currentLod: "atlas",
    maxMarksPerLane: 0,
    total: 0,
    bins: [],
    clusters: [],
    overviewBins: [],
    loadGeneration: 0,
    entries: [], // entryModels, ordered
    byRef: new Map(),
    lanes: [], // [{name, index, count, scopes}]
    edges: [], // explanatory arcs (classified)
    supersessions: [],
    contradictions: [],
    proofEdges: [],
    supersededRefs: new Set(),
    observability: { series: [], exemplars: [] },
  };

  /* What the person is holding: clock, window, filters, selection, trace. */
  const view = {
    clock: "occurred",
    layerAbouts: [],
    sceneMode: "3d",
    layerGap: 130,
    layerOpacity: 23,
    relationMode: "selection",
    requestedLod: null,
    relationClasses: null,
    full: null, // {t0, t1} extent on the current clock
    t0: 0, // window
    t1: 1,
    windowStack: [],
    selectedRef: null,
    hiddenLanes: new Set(),
    dimmedKinds: new Set(),
    searchHits: new Set(),
    trace: null, // {refs:Set, edgeKeys:Set}
    paths: null, // KMP_APP.pathModel.overlay of the view's drawn paths
    selectors: [], // [{key, op, values}] — the kernel filters by them
    overlays: [],
    lensMode: "elapsed",
    focusRange: null,
    pinA: null,
    pinB: null,
    diff: null,
  };

  /* The shared-aggregate ledger: revision, echo suppression, report debounce. */
  const sync = {
    revision: 0,
    applying: false,
    reportTimer: null,
    lastReport: "",
    lastReportRevision: null, // the revision that report produced
    polling: false,
  };

  /* The two ends a trace is being picked from. Mutated in place. */
  const tracePick = { from: null, to: null };

  /* How faded an entry draws under the active filters. The domain of "what
     is emphasized right now", independent of any renderer. */
  /* Clamps a requested window into the known extent with a one-second
     floor — the arithmetic of setWindow, kept pure and testable. The window
     is whole milliseconds, which is what a projection is asked for: with a
     fraction, the first group of a grouped view fell just outside it. */
  function clampWindow(full, t0, t1, minSpan = 1000) {
    const clamped0 = Math.max(full.t0, Math.min(Math.floor(t0), full.t1 - minSpan));
    const clamped1 = Math.min(full.t1, Math.max(Math.ceil(t1), clamped0 + minSpan));
    return { t0: clamped0, t1: clamped1 };
  }

  /* A window of a given length carried to a new start: it keeps its length
     and stops at the edge of the extent, where clampWindow would cut it. */
  function slideWindow(full, t0, span) {
    const size = Math.min(Math.round(span), full.t1 - full.t0);
    const start = Math.max(full.t0, Math.min(full.t1 - size, Math.round(t0)));
    return { t0: start, t1: start + size };
  }

  return { model, view, sync, tracePick, clampWindow, slideWindow };
})();
