/* KMP ChronoLoom — loom core.
   Pure logic only: no DOM, no renderer, no fetch. Time is the primary geometry;
   everything here turns entries, coordinates and relations into positions,
   lanes, bins, clusters, prisms and axes — plain data in, plain data out.
   Loaded before loom.js; exposes a single global, KMP_LOOM. */
"use strict";

const KMP_LOOM = (() => {
  /* ---------------- clocks ----------------
     KMP has no single clock. Every coordinate may carry occurred, observed,
     ingested and a validity interval; the loom lets the reader choose which
     one is the x-axis, and never invents a time an entry does not carry. */


  const parseMs = (value) => (value ? Date.parse(value) : null);

  function labelValue(reference) {
    const parts = String(reference || "").split(":");
    if (parts.length === 5 && parts[0] === "label" && parts[1] === "v1") {
      try { return decodeURIComponent(parts[4]); } catch (_) { /* Show the original malformed ref. */ }
    }
    return reference;
  }

  function entryModel(entry) {
    const coords = (entry.coordinates || []).map((c) => ({
      dimension: c.dimension,
      scope: c.scope_id,
      value: labelValue(c.scope_id),
      sequence: c.sequence === undefined ? null : c.sequence,
      rank: c.rank === undefined ? null : c.rank,
      occurred: parseMs(c.occurred_at),
      observed: parseMs(c.observed_at),
      ingested: parseMs(c.ingested_at),
      validFrom: parseMs(c.valid_from),
      validUntil: parseMs(c.valid_until),
    }));
    const earliest = (field) =>
      coords.reduce((best, c) => (c[field] !== null && (best === null || c[field] < best) ? c[field] : best), null);
    const latest = (field) =>
      coords.reduce((best, c) => (c[field] !== null && (best === null || c[field] > best) ? c[field] : best), null);
    return {
      ref: entry.ref_id,
      kind: entry.kind,
      text: entry.text || "",
      coords,
      clocks: {
        occurred: earliest("occurred"),
        observed: earliest("observed"),
        ingested: earliest("ingested"),
        validFrom: earliest("validFrom"),
        validUntil: latest("validUntil"),
      },
    };
  }

  /* The domain's own precedence, used for ordering and for the honest
     fallback position of an entry that lacks the selected clock. */
  function fallbackMs(model) {
    const c = model.clocks;
    const t = c.occurred ?? c.validFrom ?? c.observed ?? c.ingested;
    return t === undefined ? null : t;
  }

  /* Strict reading of the selected clock — null when the entry does not
     carry it. Validity reads valid_from, or valid_until when only the end of
     the interval is known, as the kernel's projection does. */
  function strictMs(model, clock) {
    if (clock === "validity") return model.clocks.validFrom ?? model.clocks.validUntil;
    return model.clocks[clock];
  }

  /* Where the entry stands inside one window, or null when it stands outside.
     On validity a memory belongs to every window its interval overlaps; one
     whose start is earlier, or not known, stands at the window's start. The
     same rule as the kernel's projection, coordinate by coordinate. */
  function windowMs(model, clock, from, to) {
    if (clock !== "validity") {
      const t = strictMs(model, clock);
      return t !== null && t >= from && t < to ? t : null;
    }
    let first = null;
    for (const { validFrom, validUntil } of model.coords) {
      const known = validFrom ?? validUntil;
      if (known === null) continue;
      if (validFrom !== null && validFrom >= to) continue;
      if (validUntil !== null && validUntil <= from) continue;
      const t = known >= from && known < to ? known : from;
      if (first === null || t < first) first = t;
    }
    return first;
  }

  /* Where the entry sits on the axis: its own clock, or — hollow-marked by
     the renderer — the precedence fallback. An end alone does not say when a
     memory began to hold, so it is not read as a start here. */
  function placedMs(model, clock) {
    const t = clock === "validity" ? model.clocks.validFrom : strictMs(model, clock);
    return t !== null ? t : fallbackMs(model);
  }

  function minSequence(model) {
    return model.coords.reduce(
      (best, c) => (c.sequence !== null && c.sequence < best ? c.sequence : best),
      Number.MAX_SAFE_INTEGER
    );
  }

  function compareModels(a, b) {
    const ta = fallbackMs(a);
    const tb = fallbackMs(b);
    if (ta !== tb) return (ta ?? Infinity) - (tb ?? Infinity);
    const sa = minSequence(a);
    const sb = minSequence(b);
    if (sa !== sb) return sa - sb;
    return a.ref < b.ref ? -1 : a.ref > b.ref ? 1 : 0;
  }

  /* ---------------- lanes ----------------
     Dimensions are stable lanes; scopes group inside their dimension. Order
     is first-appearance so the map does not reshuffle underfoot. */

  function buildLanes(models) {
    const lanes = new Map(); // dimension -> {name, index, count, scopes: Map(scope -> count)}
    for (const model of models) {
      for (const coord of model.coords) {
        let lane = lanes.get(coord.dimension);
        if (!lane) {
          lanes.set(coord.dimension, (lane = { name: coord.dimension, index: lanes.size, count: 0, scopes: new Map() }));
        }
        lane.count += 1;
        lane.scopes.set(coord.scope, (lane.scopes.get(coord.scope) || 0) + 1);
      }
    }
    return [...lanes.values()];
  }

  /* A lane folded: the projection's bins and clusters come one per label
     (key = value); folding a key sums its labels' bins over the same span
     and merges its clusters' refs, which is exactly the picture of a lane
     that does not tell its values apart. Order is first-appearance. */
  function foldAggregates(items) {
    const folded = new Map();
    // Kinds are stored text: a kind named `constructor` or `__proto__` must
    // count like any other, so the sums live in Maps until the end.
    const kinds = new Map();
    for (const item of items || []) {
      const key = `${item.dimension}\u0000${item.from}\u0000${item.to}`;
      let cell = folded.get(key);
      if (!cell) {
        cell = { ...item, total: 0 };
        delete cell.scope_id;
        if (item.refs) cell.refs = [];
        folded.set(key, cell);
        kinds.set(key, new Map());
      }
      cell.total += Number(item.total || 0);
      const counts = kinds.get(key);
      for (const [kind, count] of Object.entries(item.by_kind || {})) {
        counts.set(kind, (counts.get(kind) || 0) + Number(count));
      }
      if (item.refs) {
        for (const ref of item.refs) if (!cell.refs.includes(ref)) cell.refs.push(ref);
      }
    }
    for (const [key, cell] of folded) cell.by_kind = Object.fromEntries(kinds.get(key));
    return [...folded.values()];
  }

  /* A lookup keyed by stored text. A kind, label or class is whatever an
     agent wrote; on a plain object `constructor`, `toString` or `__proto__`
     would find the prototype's member instead of a miss. */
  function own(table, key) {
    return table != null && Object.hasOwn(table, key) ? table[key] : undefined;
  }

  /* ---------------- extent, bins, clusters ---------------- */

  /* The window a projection's own aggregates describe.
     Cluster endpoints are exact and preferred; bins are the coarse fallback.

     An endpoint is a *label* for an instant, and a label can be less precise
     than what it names: a whole-second endpoint stands for anything inside
     that second, and even a fractional one loses everything below the
     millisecond Date.parse can hold. Reading such a label as an exact instant
     built a moment window that ended before the entry it described, and a
     populated about rendered 0/0 (#454). So each endpoint contributes its
     resolution: the window ends where the last instant the label can name
     ends, never where the label itself begins. */
  const RESOLUTION_MS = 1_000;

  function endpointResolutionMs(value) {
    if (typeof value !== "string") return RESOLUTION_MS;
    // `2026-08-31T03:12:33.731471Z` — a fraction is present, so the only
    // uncertainty left is what Date.parse truncates below the millisecond.
    return /\.\d+Z?$/.test(value.trim()) ? 1 : RESOLUTION_MS;
  }

  function projectionExtent(projection) {
    const endpoints = (source) =>
      (source || []).flatMap((item) => [
        { ms: Date.parse(item.from), slack: 0 },
        { ms: Date.parse(item.to), slack: endpointResolutionMs(item.to) },
      ]);
    const exact = endpoints(projection.clusters).filter((e) => Number.isFinite(e.ms));
    const values = exact.length
      ? exact
      : endpoints(projection.bins).filter((e) => Number.isFinite(e.ms));
    // A read keeps the newest entries of a large about; the server names
    // the earliest one apart, so "All time" still reaches it.
    const earliest = Date.parse(projection.source?.earliest);
    if (values.length && Number.isFinite(earliest)) values.push({ ms: earliest, slack: 0 });
    if (!values.length) return null;
    const t0 = Math.min(...values.map((e) => e.ms));
    const t1 = Math.max(...values.map((e) => e.ms + e.slack));
    return { t0, t1: t1 > t0 ? t1 : t0 + 1 };
  }

  /* The instants a window may name. The wire carries four-digit years, and
     whole milliseconds: a bound with a fraction would be sent rounded, and
     then compared unrounded against what came back. */
  const EARLIEST_MS = Date.parse("0001-01-01T00:00:00Z");
  const LATEST_MS = Date.parse("9999-12-31T23:59:59.999Z");
  const wholeStart = (ms) => Math.max(EARLIEST_MS, Math.floor(ms));
  const wholeEnd = (ms) => Math.min(LATEST_MS, Math.ceil(ms));

  /* An extent with a little room at both ends, so the first and the last
     memory do not sit on the edge of the scene. */
  function paddedExtent(extent) {
    const pad = Math.max(1, (extent.t1 - extent.t0) * 0.02);
    return { t0: wholeStart(extent.t0 - pad), t1: wholeEnd(extent.t1 + pad) };
  }

  /* A ref-focused intent may name entries ingested after this browser last
     probed the about. Grow the known extent before the UI clamps its window,
     otherwise the new endpoint and its trace edge never enter a projection. */
  function extentIncluding(current, from, to) {
    if (!Number.isFinite(from) || !Number.isFinite(to)) return current;
    const t0 = wholeStart(Math.min(from, to));
    const t1 = wholeEnd(Math.max(from, to));
    if (!current) return { t0, t1: t1 > t0 ? t1 : t0 + 1 };
    return {
      t0: Math.min(current.t0, t0),
      t1: Math.max(current.t1, t1 > t0 ? t1 : t0 + 1),
    };
  }

  /* ---------------- semantic zoom ladder ----------------
     The zoom changes representation, not just size. Time chooses how much
     detail is useful; actual marks per lane prevent dense memories from
     opening as overlapping walls and keep sparse long ranges out of Atlas. */

  function maxMarksPerLane(projection) {
    const counts = new Map();
    const grouped = (projection.clusters || []).length
      ? projection.clusters
      : projection.bins || [];
    if (grouped.length) {
      for (const item of grouped) {
        counts.set(item.dimension, (counts.get(item.dimension) || 0) + Number(item.total || 0));
      }
    } else {
      for (const entry of projection.entries || []) {
        const dimensions = new Set((entry.coordinates || []).map((coord) => coord.dimension));
        for (const dimension of dimensions) {
          counts.set(dimension, (counts.get(dimension) || 0) + 1);
        }
      }
    }

    let maximum = Math.max(0, ...counts.values());
    const returned = (projection.entries || []).length;
    const total = Number((projection.page && projection.page.total) || 0);
    if (!grouped.length && returned > 0 && total > returned) {
      maximum = Math.ceil(maximum * (total / returned));
    }
    const dimensionCount = Math.max(
      counts.size,
      new Set(projection.included_dimensions || []).size
    );
    if (total > 0 && dimensionCount > 0) {
      maximum = Math.max(maximum, Math.ceil(total / dimensionCount));
    }
    return maximum;
  }

  function lodFor(msPerPx, widthPx, marksPerLane) {
    const knowsDensity =
      Number.isFinite(widthPx) && widthPx > 0 &&
      Number.isFinite(marksPerLane) && marksPerLane >= 0;
    if (!knowsDensity) {
      if (msPerPx > 600e3) return "atlas";
      if (msPerPx > 20e3) return "episode";
      return "moment";
    }

    if (marksPerLane === 0) return "moment";
    const pixelsPerMark = widthPx / marksPerLane;
    if (pixelsPerMark < 12) return "atlas";
    // Sparse abouts fit as individual memories even over long periods.
    // Seven collision tracks on each about plane keep this bounded; time
    // alone must not turn fourteen readable memories into label aggregates.
    if (marksPerLane <= 64 || pixelsPerMark >= 36) return "moment";
    if (msPerPx > 600e3 && pixelsPerMark < 80) return "atlas";
    return "episode";
  }

  /* Observability shares the temporal axis but not a value axis. Each series
     is normalized only for drawing inside its own labelled strip; the exact
     value, unit and scope remain attached for selection and inspection. */
  function alignObservabilitySeries(series, t0, t1) {
    return (series || []).map((item) => {
      const points = (item.points || [])
        .filter((point) => point.at_millis >= t0 && point.at_millis <= t1)
        .sort((a, b) => a.at_millis - b.at_millis);
      const values = points.map((point) => point.value);
      const min = values.length ? Math.min(...values) : 0;
      const max = values.length ? Math.max(...values) : 0;
      const span = Math.max(Number.EPSILON, max - min);
      return {
        name: item.name,
        unit: item.unit,
        scope: item.scope,
        min,
        max,
        points: points.map((point) => ({
          ...point,
          xRatio: (point.at_millis - t0) / Math.max(1, t1 - t0),
          yRatio: max === min ? 0.5 : (point.value - min) / span,
        })),
      };
    });
  }

  /* Units determine honest display precision. A ratio is not made more
     certain by a binary float's long tail, while an exact token count should
     never grow decimals. */
  function formatMetricValue(value, unit) {
    const number = Number(value);
    if (!Number.isFinite(number)) return "—";
    const normalized = String(unit || "").trim().toLowerCase();
    if (["token", "tokens", "entry", "entries", "event", "events", "count"].includes(normalized)) {
      return Math.round(number).toLocaleString("en-US");
    }
    if (normalized === "ratio") return number.toFixed(2);
    if (normalized === "%" || normalized === "percent" || normalized === "percentage") {
      return number.toFixed(1);
    }
    if (["ms", "millisecond", "milliseconds"].includes(normalized)) {
      if (Math.abs(number) >= 100) return number.toFixed(0);
      if (Math.abs(number) >= 10) return number.toFixed(1);
      return number.toFixed(2);
    }
    if (Number.isInteger(number)) return number.toLocaleString("en-US");
    return Number(number.toPrecision(4)).toString();
  }

  /* A monotone, invertible time transform. Elapsed time is proportional.
     Event density caps long silent gaps and reports every compressed segment
     as a break so a renderer can never pass narrative spacing off as elapsed
     duration. A focus interval may reserve 70% of the axis while keeping both
     contexts visible. */
  function temporalLens({ mode = "elapsed", t0, t1, events = [], focus = null }) {
    const start = Math.min(t0, t1);
    const end = Math.max(t0 + 1, t1);
    const eventTimes = [...new Set(events.filter((t) => t >= start && t <= end))].sort((a, b) => a - b);
    let knots = [start, ...eventTimes, end].filter((t, index, all) => index === 0 || t > all[index - 1]);
    if (knots.length < 2) knots = [start, end];
    const gaps = knots.slice(1).map((t, index) => t - knots[index]);
    const positive = gaps.filter((gap) => gap > 0).sort((a, b) => a - b);
    const median = positive.length ? positive[Math.floor(positive.length / 2)] : end - start;
    const silenceCap = Math.max(1, median * 3);
    let compressedGaps = gaps.map((gap) => mode === "event_density" && gap > silenceCap);
    let weights = gaps.map((gap) => (mode === "event_density" ? Math.min(gap, silenceCap) : gap));

    const focusFrom = focus ? Math.max(start, Math.min(end, focus.from)) : null;
    const focusTo = focus ? Math.max(start, Math.min(end, focus.to)) : null;
    const hasFocus = focusFrom !== null && focusTo !== null && focusFrom < focusTo;
    if (hasFocus) {
      knots = [...new Set([...knots, focusFrom, focusTo])]
        .filter((t) => t >= start && t <= end)
        .sort((a, b) => a - b);
      const pieces = knots.slice(1).map((to, index) => {
        const from = knots[index];
        const mid = (from + to) / 2;
        const region = mid < focusFrom ? "left" : mid > focusTo ? "right" : "focus";
        const gap = to - from;
        return {
          gap,
          region,
          effective: mode === "event_density" ? Math.min(gap, silenceCap) : gap,
        };
      });
      const totals = { left: 0, focus: 0, right: 0 };
      for (const piece of pieces) totals[piece.region] += piece.effective;
      const shares = { left: 0.15, focus: 0.7, right: 0.15 };
      weights = pieces.map(
        (piece) => (piece.effective / Math.max(1, totals[piece.region])) * shares[piece.region]
      );
      compressedGaps = pieces.map(
        (piece) => mode === "event_density" && piece.gap > silenceCap
      );
    }

    const total = Math.max(Number.EPSILON, weights.reduce((sum, weight) => sum + weight, 0));
    let cursor = 0;
    const segments = weights.map((weight, index) => {
      const u0 = cursor / total;
      cursor += weight;
      const gap = knots[index + 1] - knots[index];
      return {
        t0: knots[index],
        t1: knots[index + 1],
        u0,
        u1: cursor / total,
        compressed: compressedGaps[index],
      };
    });
    // First inclusive upper boundary, matching the former linear search.
    const locate = (value, field) => {
      let lo = 0, hi = segments.length - 1;
      while (lo < hi) {
        const mid = lo + Math.floor((hi - lo) / 2);
        if (value <= segments[mid][field]) hi = mid;
        else lo = mid + 1;
      }
      return segments[lo];
    };
    const locateTime = time => locate(time, "t1");
    const locateRatio = ratio => locate(ratio, "u1");
    return {
      mode,
      segments,
      breaks: [...new Set([
        ...segments
          .filter((segment) => segment.compressed)
          .flatMap((segment) => [segment.t0, segment.t1]),
        ...(hasFocus ? [focusFrom, focusTo] : []),
      ])].filter(time => time > start && time < end),
      toRatio(time) {
        const t = Math.max(start, Math.min(end, time));
        const segment = locateTime(t);
        return segment.u0 + ((t - segment.t0) / Math.max(1, segment.t1 - segment.t0)) * (segment.u1 - segment.u0);
      },
      fromRatio(ratio) {
        const u = Math.max(0, Math.min(1, ratio));
        const segment = locateRatio(u);
        return segment.t0 + ((u - segment.u0) / Math.max(Number.EPSILON, segment.u1 - segment.u0)) * (segment.t1 - segment.t0);
      },
    };
  }

  function projectionAt(models, edges, clock, instant) {
    const entries = models.filter((model) => {
      const t = placedMs(model, clock);
      if (t === null || t > instant) return false;
      return model.clocks.validUntil === null || model.clocks.validUntil > instant;
    });
    const refs = new Set(entries.map((entry) => entry.ref));
    return {
      instant,
      entries,
      relations: (edges || []).filter(
        (edge) =>
          (refs.has(edge.source) && refs.has(edge.target)) ||
          (edge.rel === "supports" && refs.has(edge.target))
      ),
    };
  }

  /* Stable set/content diff of two projections. Evidence and validity remain
     named dimensions of the result rather than being folded into a score. */
  function diffProjections(a, b) {
    const keyed = (items, key) => new Map((items || []).map((item) => [key(item), item]));
    const entryKey = (entry) => entry.ref;
    const relationKey = (edge) => `${edge.source}\u0000${edge.rel}\u0000${edge.target}\u0000${edge.class || ""}`;
    const diffSet = (left, right, key) => {
      const l = keyed(left, key);
      const r = keyed(right, key);
      const onlyA = [...l.keys()].filter((id) => !r.has(id));
      const onlyB = [...r.keys()].filter((id) => !l.has(id));
      const changed = [...l.keys()].filter(
        (id) => r.has(id) && JSON.stringify(l.get(id)) !== JSON.stringify(r.get(id))
      );
      return { onlyA, onlyB, changed };
    };
    const entries = diffSet(a.entries, b.entries, entryKey);
    const relations = diffSet(a.relations, b.relations, relationKey);
    const isEvidence = (entry) => (entry.kind || "").toLowerCase().includes("evidence");
    const evidenceItems = (projection) => [
      ...(projection.entries || []).filter(isEvidence),
      ...(projection.relations || [])
        .filter((edge) => edge.rel === "supports" || edge.evidence)
        .map((edge) => ({
          ref: `${edge.source}\u0000${edge.rel}\u0000${edge.target}`,
          text: edge.evidence || edge.why || "",
        })),
    ];
    const evidence = diffSet(evidenceItems(a), evidenceItems(b), entryKey);
    const validity = diffSet(
      (a.entries || []).map((entry) => ({ ref: entry.ref, from: entry.clocks.validFrom, until: entry.clocks.validUntil })),
      (b.entries || []).map((entry) => ({ ref: entry.ref, from: entry.clocks.validFrom, until: entry.clocks.validUntil })),
      entryKey
    );
    return { entries, relations, evidence, validity };
  }

  /* ---------------- axis ---------------- */

  function tickLabel(ms, step) {
    const iso = new Date(ms).toISOString();
    if (step >= 86400e3) return iso.slice(5, 10);
    if (step >= 60e3) return iso.slice(11, 16);
    if (step >= 1e3) return iso.slice(11, 19);
    return iso.slice(11, 23);
  }

  /* Scene axis labels for a handful of instants. The precision follows the
     spacing between ticks (dates, HH:mm, seconds, milliseconds) and steps down
     until neighbouring ticks read differently. Dates stay on the first label
     and wherever the UTC day changes, so an intraday window reads as times and
     a midnight crossing still says which day it is. The first label names the
     zone, matching the time-window controls, which are UTC too. With `exact`
     the ticks are real event instants (Event density), so intraday labels also
     keep the seconds those instants carry. `span` (the window length) sets
     the precision when every tick is the same instant. */
  const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const LABEL_STEPS = [86400e3, 60e3, 1e3, 1];

  function axisLabels(times, options = {}) {
    const finite = times.filter((time) => Number.isFinite(time));
    if (!finite.length) return times.map(() => "");
    const distinct = [...new Set(finite)].sort((a, b) => a - b);
    let minGap = Infinity;
    for (let index = 1; index < distinct.length; index++) {
      minGap = Math.min(minGap, distinct[index] - distinct[index - 1]);
    }
    if (!Number.isFinite(minGap)) minGap = options.span > 0 ? options.span : 86400e3;
    let level = LABEL_STEPS.findIndex((step) => minGap >= step);
    if (level < 0) level = LABEL_STEPS.length - 1;
    const floorTo = (time, step) => Math.floor(time / step) * step;
    const collides = (step) =>
      distinct.some((time, index) => index > 0 && floorTo(time, step) === floorTo(distinct[index - 1], step));
    while (level < LABEL_STEPS.length - 1 && collides(LABEL_STEPS[level])) level++;
    if (options.exact) {
      while (level > 0 && level < 2 && distinct.some((time) => time % LABEL_STEPS[level] !== 0)) level++;
    }
    const step = LABEL_STEPS[level];
    const years = new Set(finite.map((time) => new Date(time).getUTCFullYear()));
    const day = (time) => {
      const date = new Date(time);
      const text = `${String(date.getUTCDate()).padStart(2, "0")} ${MONTHS[date.getUTCMonth()]}`;
      return years.size > 1 ? `${text} ${date.getUTCFullYear()}` : text;
    };
    const dayKey = (time) => new Date(time).toISOString().slice(0, 10);
    let previous = null;
    let first = true;
    return times.map((time) => {
      if (!Number.isFinite(time)) return "";
      let text;
      if (step >= 86400e3) text = day(time);
      else {
        const clock = tickLabel(time, step);
        text = previous === null || dayKey(time) !== dayKey(previous) ? `${day(time)} ${clock}` : clock;
      }
      previous = time;
      if (first) {
        first = false;
        text += " UTC";
      }
      return text;
    });
  }

  /* ---------------- relations ----------------
     Classes carry meaning; color is never the only channel — each class has
     its own dash pattern and weight, and structural threads fade first. */

  /* Edges whose ends are both drawn entries; supersession and contradiction
     keep their distinct nature instead of melting into one problem color. */
  function classifyEdges(edges, hasRef) {
    const arcs = [];
    const supersessions = [];
    const contradictions = [];
    for (const edge of edges) {
      if (!hasRef(edge.source) || !hasRef(edge.target)) continue;
      if (edge.rel === "supersedes") supersessions.push(edge);
      else if (edge.rel === "contradicts") contradictions.push(edge);
      else arcs.push(edge);
    }
    return { arcs, supersessions, contradictions };
  }

  /* ---------------- the polytemporal prism ----------------
     One entry, four rails: reality (occurred + validity), perception
     (observed), persistence (ingested), order (sequence/rank per scope).
     Absent clocks stay absent — an incomplete rail is information. */

  function prism(model) {
    const c = model.clocks;
    const stamps = [c.occurred, c.observed, c.ingested, c.validFrom, c.validUntil].filter(
      (t) => t !== null
    );
    const span = stamps.length
      ? { t0: Math.min(...stamps), t1: Math.max(...stamps) }
      : null;
    if (span && span.t0 === span.t1) span.t1 = span.t0 + 1;
    return {
      span,
      rails: {
        occurred: c.occurred,
        observed: c.observed,
        ingested: c.ingested,
        validity: c.validFrom !== null || c.validUntil !== null
          ? { from: c.validFrom, until: c.validUntil }
          : null,
      },
      order: model.coords.map((coord) => ({
        dimension: coord.dimension,
        scope: coord.scope,
        value: coord.value,
        sequence: coord.sequence,
        rank: coord.rank,
      })),
    };
  }

  /* ---------------- label selectors ----------------
     A selector is a predicate over the labels an entry stands in, in the
     kernel's four operators. The view state carries them as objects; the
     query string carries them as `key op value|value`, joined by `;` — the
     one grammar the projection read and the human's report share. A key or a
     value may itself hold a space, a `;` or a `|`; those filters travel as a
     JSON list of the same objects, which nothing inside a name can break. */

  const LABEL_OPERATORS = ["in", "notin", "exists", "notexists"];

  function normalizeSelectors(list) {
    const seen = new Set();
    const out = [];
    for (const item of list || []) {
      const key = String((item && item.key) || "").trim();
      const op = String((item && item.op) || "").trim();
      if (!key || !LABEL_OPERATORS.includes(op)) continue;
      const values = [...new Set((item.values || []).map((v) => String(v).trim()).filter(Boolean))].sort();
      if ((op === "in" || op === "notin") && !values.length) continue;
      const selector = { key, op, values: op === "in" || op === "notin" ? values : [] };
      const id = JSON.stringify(selector);
      if (seen.has(id)) continue;
      seen.add(id);
      out.push(selector);
    }
    // Selectors conjoin, so their order carries no meaning: sorted, two
    // filters that mean the same thing read the same on the wire.
    const rank = (s) => `${s.key}\u0000${LABEL_OPERATORS.indexOf(s.op)}\u0000${s.values.join("|")}`;
    return out.sort((a, b) => (rank(a) < rank(b) ? -1 : rank(a) > rank(b) ? 1 : 0));
  }

  const breaksLabelGrammar = (text) => /[\s;|]/.test(text) || text.startsWith("[");

  function labelQuery(selectors) {
    const list = normalizeSelectors(selectors);
    if (list.some((s) => [s.key, ...s.values].some(breaksLabelGrammar))) return JSON.stringify(list);
    return list
      .map((s) => (s.values.length ? `${s.key} ${s.op} ${s.values.join("|")}` : `${s.key} ${s.op}`))
      .join(";");
  }

  function parseLabelQuery(text) {
    if (String(text || "").trimStart().startsWith("[")) return normalizeSelectors(JSON.parse(text));
    return normalizeSelectors(
      String(text || "")
        .split(";")
        .map((clause) => clause.trim())
        .filter(Boolean)
        .map((clause) => {
          const [key, op, ...rest] = clause.split(/\s+/);
          return { key, op, values: rest.join(" ").split("|") };
        })
    );
  }

  /* A batch of refs in one parameter: joined by commas, or as a JSON list
     when a ref holds a comma of its own. */
  function refListQuery(refs) {
    return refs.some((ref) => ref.includes(",") || ref.startsWith("[")) ? JSON.stringify(refs) : refs.join(",");
  }

  function parseRefList(text) {
    const raw = String(text || "").trim();
    const refs = raw.startsWith("[") ? JSON.parse(raw) : raw.split(",");
    return refs.map((ref) => String(ref).trim()).filter(Boolean);
  }

  /* ---------------- search ---------------- */

  function parseQuery(raw) {
    const query = { text: [], kind: null, dim: null, id: null };
    for (const token of raw.trim().toLowerCase().split(/\s+/).filter(Boolean)) {
      if (token.startsWith("kind:")) query.kind = token.slice(5);
      else if (token.startsWith("dim:")) query.dim = token.slice(4);
      else if (token.startsWith("id:")) query.id = token.slice(3);
      else query.text.push(token);
    }
    query.empty = !query.text.length && !query.kind && !query.dim && !query.id;
    return query;
  }

  function matchesQuery(query, fields) {
    if (query.empty) return false;
    if (query.kind && !fields.kind.includes(query.kind)) return false;
    if (query.id && !fields.id.includes(query.id)) return false;
    if (query.dim && !(fields.dim || "").includes(query.dim)) return false;
    for (const term of query.text) {
      if (!fields.text.includes(term) && !fields.id.includes(term)) return false;
    }
    return true;
  }

  /* View responses are complete snapshots, not patches. Normalize cleared
     optional facets so local browser state cannot survive a newer revision. */
  function agentStateFacets(state) {
    const focus = state.focus || {};
    const range = focus.time_range || null;
    const refs = Array.isArray(focus.refs) ? focus.refs : [];
    return {
      search: typeof state.search === "string" ? state.search : "",
      range,
      refs,
      explicitRange: Boolean(range && range.from && range.to),
    };
  }

  return {
    entryModel,
    fallbackMs,
    labelValue,
    strictMs,
    windowMs,
    placedMs,
    compareModels,
    buildLanes,
    foldAggregates,
    own,
    projectionExtent,
    paddedExtent,
    extentIncluding,
    maxMarksPerLane,
    lodFor,
    alignObservabilitySeries,
    formatMetricValue,
    temporalLens,
    projectionAt,
    diffProjections,
    tickLabel,
    axisLabels,
    classifyEdges,
    prism,
    parseQuery,
    matchesQuery,
    agentStateFacets,
    LABEL_OPERATORS,
    normalizeSelectors,
    labelQuery,
    parseLabelQuery,
    refListQuery,
    parseRefList,
  };
})();
