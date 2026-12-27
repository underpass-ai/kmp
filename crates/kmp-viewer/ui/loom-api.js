/* KMP ChronoLoom — the backend port.
   The one door to the kernel: every read the loom makes goes through
   KMP_APP.api.call, which speaks HTTP to the sibling /api/* routes — or
   defers to the MCP Apps bridge when a host mounted one (KMP_APP_API).
   Nothing here invents data the kernel did not return. */
"use strict";

globalThis.KMP_APP = globalThis.KMP_APP || {};

KMP_APP.api = (() => {
  /* `signal` lets a caller abandon a read it no longer wants: the browser
     closes the connection and the server drops the read from its queue. */
  async function call(path, params, method = "GET", { signal } = {}) {
    const finish = KMP_APP.loading?.beginRequest(path, params, method);
    try {
      if (globalThis.KMP_APP_API) return await globalThis.KMP_APP_API(path, params || {}, method);
      const query = params
        ? "?" +
          Object.entries(params)
            .filter(([, v]) => v !== undefined && v !== null && v !== "")
            .map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(v)}`)
            .join("&")
        : "";
      const response = await fetch(path + query, { method, signal });
      const body = await response.json().catch(() => ({}));
      if (!response.ok) {
        const error = new Error(body.error || `${path} failed with ${response.status}`);
        error.status = response.status;
        if (response.status === 401) sessionEnded();
        throw error;
      }
      return body;
    } finally {
      finish?.();
    }
  }

  /* The capability belongs to one MCP process. A 401 means that process
     restarted or stopped: nothing this page holds is live any more, and
     only a new link opens the new session. */
  function sessionEnded() {
    KMP_APP.dom?.setNotice?.(
      "session",
      "This ChronoLoom session has ended; ask the agent to open the loom again for a new link",
    );
    KMP_APP.provenance?.idle?.("Session ended", "Open the new link to continue");
  }

  /* The whole span the kernel could ever hold; the extent probe's frame. */
  const EXTENT_FROM = "0001-01-01T00:00:00Z";
  const EXTENT_TO = "9999-12-31T23:59:59.999Z";

  async function fetchProjection(about, axis, from, to, lod = "atlas", bins = 128, labels = "", signal) {
    const params = {
      about,
      from: from || EXTENT_FROM,
      to: to || EXTENT_TO,
      lod,
      bins,
      limit: 2048,
    };
    if (axis) params.axis = axis;
    if (labels) params.labels = labels;
    return call("/api/projection", params, "GET", { signal });
  }

  /* A read the caller abandoned is not a failure to report. */
  const aborted = (error) => error?.name === "AbortError";

  return { call, fetchProjection, aborted, EXTENT_FROM, EXTENT_TO };
})();
