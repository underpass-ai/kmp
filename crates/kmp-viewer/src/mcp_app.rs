/// Self-contained MCP App resource: identical renderer and view semantics to
/// the loopback adapter, with host-proxied tool calls instead of HTTP
/// fetches. The script-tag modules are inlined in the exact order
/// `index.html` loads them, so both faces run the same composition.
pub fn mcp_app_html() -> &'static str {
    include_str!(concat!(env!("OUT_DIR"), "/chronoloom-mcp-app.html"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_resource_is_self_contained_for_a_zero_domain_csp() {
        let html = mcp_app_html();
        assert!(html.starts_with("<!doctype html>"));
        assert!(!html.contains("src=\"/assets/"));
        assert!(!html.contains("href=\"/assets/"));
        assert!(html.contains("ui/initialize"));
        assert!(html.contains("kmp_view_read_projection"));
    }

    #[test]
    fn the_shared_loom_always_names_who_controls_the_view() {
        let html = mcp_app_html();
        assert!(html.contains("shared-control"));
        assert!(html.contains("kmp_view_take_control"));
        assert!(html.contains("Agent guiding"));
        assert!(html.contains("state.can_undo"));
    }

    #[test]
    fn agent_trace_frames_its_path_before_drawing_it() {
        let html = mcp_app_html();
        assert!(html.contains("framed = await frameRefs(refs)"));
        assert!(
            html.contains(
                "const inspect = await api(\"/api/node\", { about, id: ref, raw: \"1\" })"
            )
        );
        assert!(html.contains("await KMP_APP.data.loadProjection()"));
        assert!(
            html.contains("view.full = KMP_LOOM.extentIncluding(view.full, lo - pad, hi + pad)")
        );
        assert!(html.contains("framed = await KMP_APP.sync.frameRefs("));
        assert!(html.contains("trace.nodes.map((node) => node.id)"));
        assert!(html.contains("framePath: !explicitRange"));
        assert!(html.contains("preserveWindow: explicitRange"));
    }

    /// #463: the shared loom's browser half reconciles a full snapshot — it
    /// normalizes the cleared facets, drops a stale explicit range on a
    /// ref-only focus, and always applies the snapshot's search.
    #[test]
    fn a_new_agent_snapshot_replaces_stale_browser_filters() {
        let html = mcp_app_html();
        assert!(html.contains("const facets = KMP_LOOM.agentStateFacets(state)"));
        assert!(html.contains("view.focusRange = null"));
        assert!(html.contains("KMP_APP.panels.setSearch(facets.search)"));
    }

    #[test]
    fn every_projection_query_uses_the_clock_visible_on_the_loom() {
        let html = mcp_app_html();
        assert_eq!(
            html.matches("fetchProjection(\n        model.about,\n        view.clock,")
                .count(),
            1
        );
        assert_eq!(
            html.matches("fetchProjection(\n        about,\n        view.clock,")
                .count(),
            1
        );
    }
}
