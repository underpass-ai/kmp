/* KMP ChronoLoom — selection and trace use cases.
   Selecting an entry is evidence work: the entry is inspected through the
   same read the agent uses, revealed at Moment when the current rung has no
   body for it, and its audit path is fetched rather than guessed.
   Exposes KMP_APP.selection. */
"use strict";

globalThis.KMP_APP = globalThis.KMP_APP || {};

KMP_APP.selection = (() => {
  const { model, view, tracePick } = KMP_APP.state;
  const api = (...args) => KMP_APP.api.call(...args);
  const showError = (message) => KMP_APP.dom.showError(message);

  /* The selection made last wins. Each one reads the kernel, some move the
     window first, and an answer that arrives after a newer choice is late. */
  let selectionTurn = 0;

  async function readRecord(ref, about) {
    const inspect = await api("/api/node", { about, id: ref, raw: "1" });
    const entry = KMP_LOOM.entryModel({
      ref_id: inspect.node.id,
      kind: inspect.node.kind,
      text: inspect.node.summary || inspect.node.title || "",
      coordinates: inspect.raw_coordinates || [],
    });
    return { inspect, entry };
  }

  /* A coarse projection has no entry bodies, so a ref an agent names cannot
     be resolved from model.byRef yet. Inspecting it gives us its real
     clocks; move to a Moment-sized window around that clock, then ask the
     projection for the entry rather than pretending the selection was
     honoured. */
  async function revealEntryAtMoment(ref, { inspect, entry }) {
    const instant = KMP_LOOM.strictMs(entry, view.clock);
    if (instant === null) {
      throw new Error(`cannot reveal ${ref}: it has no ${view.clock} time`);
    }
    const momentSpan = Math.max(1000, 8000 * Math.max(1, KMP_APP.scene.canvas().clientWidth));
    // The extent probe may predate this memory. Include its inspected clock
    // before setWindow clamps the reveal range against that cached extent.
    view.full = KMP_LOOM.extentIncluding(view.full, instant - momentSpan / 2, instant + momentSpan / 2);
    KMP_APP.viewport.setWindow(instant - momentSpan / 2, instant + momentSpan / 2);
    KMP_APP.data.cancelScheduledProjection();
    await KMP_APP.data.loadProjection();
    if (!model.byRef.has(ref)) {
      throw new Error(`cannot reveal ${ref}: it is not present in the Moment projection`);
    }
    return inspect;
  }

  /* Selects a memory, or any other record a relation names: evidence, a
     label, the about itself. Those have no place in time, and neither has a
     memory without the selected clock: the panel shows the record and the
     window stays where it is. `keepWindow` leaves it there for any record: a
     move that named its own place keeps it, whatever is selected. */
  async function selectEntry(ref, { keepWindow = false } = {}) {
    const turn = ++selectionTurn;
    const about = model.about;
    const overtaken = () => turn !== selectionTurn || about !== model.about;
    try {
      let m = model.byRef.get(ref);
      const record = await readRecord(ref, m?.about || about);
      if (overtaken()) return false;
      if (!m) {
        if (keepWindow || KMP_LOOM.strictMs(record.entry, view.clock) === null) m = record.entry;
        else {
          await revealEntryAtMoment(ref, record);
          if (overtaken()) return false;
          m = model.byRef.get(ref);
        }
      }
      view.selectedRef = ref;
      KMP_APP.scene.requestDraw();
      KMP_APP.sync.reportView();
      KMP_APP.panels.renderPrism(m);
      KMP_APP.panels.renderDetail(record.inspect, m);
      return true;
    } catch (error) {
      if (!overtaken()) showError(error.message);
      return false;
    }
  }

  async function runTrace({
    framePath = false,
    preserveWindow = false,
  } = {}) {
    try {
      const owner = model.byRef.get(tracePick.from)?.about || model.about;
      const trace = await api("/api/trace", { about: owner, from: tracePick.from, to: tracePick.to });
      let framed = true;
      if (framePath) {
        // The proof path was the final authoritative frame before this
        // optimization, after the earlier focus frame. Ask for that exact
        // stable ref set once; frameRefs retains its caps, snapshot checks
        // and missing-node evidence.
        framed = await KMP_APP.sync.frameRefs(
          trace.nodes.map((node) => node.id),
        );
      } else if (!preserveWindow) {
        const missingEndpoint = [tracePick.from, tracePick.to].find(
          (ref) => ref && !model.byRef.has(ref)
        );
        if (missingEndpoint)
          await revealEntryAtMoment(missingEndpoint, await readRecord(missingEndpoint, model.about));
      }
      view.trace = {
        refs: new Set(trace.nodes.map((n) => n.id)),
        edgeKeys: new Set(trace.edges.map((e) => `${e.source} ${e.rel} ${e.target}`)),
      };
      KMP_APP.panels.renderTrace(trace);
      KMP_APP.scene.requestDraw();
      KMP_APP.sync.reportView();
      showError("");
      return framePath ? framed : true;
    } catch (error) {
      showError(error.message);
      return false;
    }
  }

  return { selectEntry, runTrace };
})();
