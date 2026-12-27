/* Scene composition adapter: the use cases see this port, never Three.js. */
"use strict";
KMP_APP.scene = (() => {
  const { model, view } = KMP_APP.state;
  const { $ } = KMP_APP.dom;
  const canvas = () => $("loom-canvas");
  let renderer = null,
    frame = null,
    current = null,
    currentByRef = new Map(),
    interrupted = false;
  function sceneState() {
    return {
      mode: view.sceneMode,
      gap: view.layerGap,
      opacity: view.layerOpacity,
      selected: view.selectedRef,
      relations: view.relationMode,
      relationClasses: view.relationClasses,
      clock: view.clock,
      from: view.t0,
      to: view.t1,
      scale: view.lensMode,
      dimmedKinds: view.dimmedKinds,
      searchHits: view.searchHits,
      hiddenLanes: view.hiddenLanes,
      trace: view.trace,
      paths: view.paths,
    };
  }
  function draw() {
    frame = null;
    if (!renderer) return;
    const layers = [
      {
        about: model.about || "Memory",
        projection: model.projection || {},
        lod: model.currentLod,
      },
      ...(model.layerProjections || []),
    ];
    const state = sceneState();
    current = KMP_APP.sceneModel.layout(layers, state, (time) =>
      KMP_APP.viewport.lens().toRatio(time),
    );
    currentByRef = new Map(current.nodes.map(node => [node.entry.ref, node.entry]));
    renderer.update(current, state);
    $("lod-chip").textContent = model.currentLod;
    $("lod-mode").value = view.requestedLod || "";
    $("scene-empty").hidden = interrupted || current.nodes.length > 0;
    $("scene-count").textContent =
      `${layers.length} about${layers.length === 1 ? "" : "s"} · ${current.nodes.length} ${model.currentLod === "moment" ? "memories" : "aggregates"}`;
  }
  function requestDraw() {
    if (!frame) frame = requestAnimationFrame(draw);
  }
  async function picked(ref) {
    const mark = currentByRef.get(ref);
    if (!mark) return;
    if (mark.about !== model.about) await KMP_APP.layers.activate(mark.about);
    if (mark.aggregate) {
      const pad = Math.max(1000, (mark.to - mark.from) * 0.15);
      KMP_APP.viewport.setWindow(mark.from - pad, mark.to + pad);
    } else {
      await KMP_APP.selection.selectEntry(ref);
    }
  }
  function hover(ref, event) {
    const tip = $("tooltip");
    const mark = currentByRef.get(ref);
    tip.hidden = !mark;
    if (!mark) return;
    tip.textContent = `${mark.about} · ${mark.text}`;
    const bounds = $("scene-world").getBoundingClientRect();
    tip.style.left = `${Math.min(bounds.width - 280, Math.max(8, event.clientX - bounds.left + 12))}px`;
    tip.style.top = `${Math.max(8, event.clientY - bounds.top - 55)}px`;
  }
  function showUnavailable(title, reason) {
    $("scene-empty").hidden = true;
    $("scene-unavailable-title").textContent = title;
    $("scene-unavailable-reason").textContent = reason;
    $("scene-unavailable").hidden = false;
  }
  /* The renderer could not start. The stage says so in place of a blank
     canvas; every scene call below already does nothing without one. */
  function unavailable(reason) {
    renderer = null;
    showUnavailable(
      "The 3D scene cannot start in this browser.",
      `This browser has WebGL turned off or cannot use it.${reason ? ` It said: ${reason}` : ""}`,
    );
    KMP_APP.loadingView?.halt("scene");
  }
  /* The browser took the graphics context away, or gave it back. Meanwhile
     nothing is drawn: the stage says so, and hides the names and dates that
     would otherwise float over a blank canvas. */
  function contextChanged(available) {
    interrupted = !available;
    $("scene-labels").hidden = interrupted;
    if (interrupted) {
      showUnavailable(
        "The 3D scene was interrupted.",
        "The browser took the graphics away from this page. The scene returns when the browser gives them back; if it does not, reload the page.",
      );
      KMP_APP.dom.setNotice("renderer", "3D scene interrupted: the browser took the graphics away");
      return;
    }
    $("scene-unavailable").hidden = true;
    KMP_APP.dom.setNotice("renderer", "");
    requestDraw();
  }
  async function setup() {
    renderer?.dispose();
    renderer = new KMP_APP.three.MemoryScene(
      $("scene-world"),
      canvas(),
      picked,
      hover,
      contextChanged,
    );
    renderer.controls.addEventListener("start", () =>
      KMP_APP.control.humanGesture(),
    );
    requestDraw();
  }
  function wire() {
    KMP_APP.theme.wire();
    for (const button of document.querySelectorAll("[data-scene-mode]")) {
      button.addEventListener("click", () => {
        view.sceneMode = button.dataset.sceneMode;
        for (const item of document.querySelectorAll("[data-scene-mode]"))
          item.setAttribute("aria-pressed", String(item === button));
        KMP_APP.control.humanGesture();
        requestDraw();
      });
    }
    $("camera-reset").addEventListener("click", () => {
      renderer?.resetCamera();
      KMP_APP.control.humanGesture();
    });
    for (const button of document.querySelectorAll("[data-camera]"))
      button.addEventListener("click", () => {
        renderer?.nudge(button.dataset.camera);
        KMP_APP.control.humanGesture();
      });
    $("lod-mode").addEventListener("change", (event) => {
      view.requestedLod = event.target.value || null;
      KMP_APP.data.loadProjection();
      KMP_APP.sync.reportView();
    });
    $("layer-gap").addEventListener("input", (event) => {
      view.layerGap = Number(event.target.value);
      requestDraw();
    });
    $("layer-opacity").addEventListener("input", (event) => {
      view.layerOpacity = Number(event.target.value);
      requestDraw();
    });
    $("relation-mode").addEventListener("change", (event) => {
      view.relationMode = event.target.value;
      requestDraw();
    });
  }
  return {
    canvas,
    setup,
    unavailable,
    wire,
    requestDraw,
    drawNavigator: () => KMP_APP.navigator.draw(),
    applyTheme: () => KMP_APP.theme.applyTheme(),
    palette: () => KMP_APP.theme.palette(),
    kindColor: (kind) => KMP_APP.theme.kindColor(kind),
    classColor: (name) => KMP_APP.theme.classColor(name),
    relationColor: (relation) => KMP_APP.theme.relationColor(relation),
    pulseColors: () => KMP_APP.theme.pulseColors(),
  };
})();
