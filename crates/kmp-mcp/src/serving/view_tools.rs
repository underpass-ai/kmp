//! The agent's half of ChronoLoom: three tools that move a view, and nothing
//! else.
//!
//! The principle these enforce is the whole reason they are small: an agent
//! controls *semantic view intentions*, never DOM events, screen coordinates
//! or code. It cannot say "move the camera to x=438"; it says "focus these
//! refs, on occurred time, between these two instants, showing causal and
//! evidential relations" — and the loom decides what that looks like.
//!
//! They never write memory. `kmp_write_memory` and `kmp_ingest` are not
//! reachable from a view action, by construction: these handlers map tool
//! calls onto the view context's commands and DTOs, and nothing else.

pub(crate) use crate::serving::projection_names::ProjectionNames;
pub(crate) use crate::serving::unhonored_projection::UnhonoredProjection;
pub(crate) use crate::serving::unhonored_refs::UnhonoredRefs;
use serde_json::{Value, json};

use kmp_viewer::{
    ApplyIntentCommand, Clock, DEFAULT_VIEW_ID, FocusDto, LabelSelectorDto, OpenViewCommand,
    ProjectionDto, SemanticZoom, TimeRangeDto, TraceSelectionDto, ViewError, ViewIntentDto,
    ViewRegistry, ViewState, logical_digest, view_link, view_state_dto,
};

use crate::serving::ToolError;
use crate::viewer::unrendered_view_notice;

pub(crate) const VIEW_TOOLS: [&str; 3] = [
    "kmp_view_open",
    "kmp_view_apply_intent",
    "kmp_view_get_state",
];

pub(crate) fn is_view_tool(name: &str) -> bool {
    VIEW_TOOLS.contains(&name) || matches!(name, "kmp_view_undo" | "kmp_view_take_control")
}

pub(super) fn view_id_of(arguments: &Value) -> String {
    arguments
        .get("view_id")
        .and_then(Value::as_str)
        .unwrap_or(DEFAULT_VIEW_ID)
        .to_string()
}

fn state_result(state: &ViewState, extra: Value, viewer_url: Option<&str>) -> Value {
    let snapshot = view_state_dto(state);
    let mut result = json!({
        "view_id": snapshot.view_id,
        "view_revision": snapshot.view_revision,
        "state": snapshot,
    });
    if let (Some(result), Some(extra)) = (result.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            result.insert(key.clone(), value.clone());
        }
    }
    if let (Some(result), Some(url)) = (result.as_object_mut(), viewer_url) {
        result.insert("url".into(), view_link(url, state.view_id.as_str()).into());
    }
    result
}

fn view_error(error: ViewError) -> ToolError {
    match error {
        ViewError::Conflict {
            expected, actual, ..
        } => ToolError::conflict(format!(
            "the view moved before it could be opened: expected revision {expected}, it is at {actual}"
        )),
        ViewError::UnknownView(id) => ToolError::not_found(format!("no view under `{id}`")),
        ViewError::IdempotencyConflict { key } => ToolError::conflict(format!(
            "idempotency key '{}' was already accepted with different content",
            key.as_str()
        )),
        ViewError::Invalid(message) => ToolError::invalid_argument(message),
    }
}

/// Opens or rehydrates a view. The `about` must exist: a view onto memory
/// that is not there would render an empty loom that looks like an answer.
///
/// [#443](https://github.com/underpass-ai/kmp/issues/443) asked whether this
/// refusal and `apply_intent`'s should be one rule, since both answer the
/// same kind of absence, and split them deliberately. They are not the same
/// situation. An open *is* the claim that there is memory here to look at,
/// and it has nothing to fall back on: everything the resulting loom shows is
/// the about, so an absent about leaves a window that is empty in every
/// pane — precisely the false impression this guard exists to prevent, and
/// no warning riding alongside it un-renders a screen a person is already
/// reading as an answer. An intent, by contrast, moves a loom that is already
/// open over memory that is really there, so a ref it cannot frame costs the
/// view one element and not its honesty; that verb degrades and names what it
/// dropped. Do not collapse the two: the asymmetry is the decision.
/// `viewer` is the link, `Ok(None)` when this session has no viewer, or why
/// the viewer could not start (which address, what refused it).
pub(crate) fn open(
    arguments: &Value,
    about_exists: bool,
    viewer: Result<Option<&str>, String>,
) -> Result<Value, ToolError> {
    let viewer_url = viewer.as_ref().ok().copied().flatten();
    let Some(about) = arguments.get("about").and_then(Value::as_str) else {
        return Err(ToolError::invalid_argument(
            "kmp_view_open needs `about`: the memory the loom should weave",
        ));
    };
    if !about_exists {
        return Err(super::unknown_about::unknown_view_about(about));
    }
    let expected_revision = arguments.get("expected_revision").and_then(Value::as_u64);
    let guard = super::view_open_guard::unchecked_guard(arguments, about, expected_revision);
    let command = OpenViewCommand {
        view_id: arguments
            .get("view_id")
            .and_then(Value::as_str)
            .map(str::to_string),
        about: Some(about.to_string()),
        expected_revision,
        actor: "agent".to_string(),
        explanation: Some("opened a different about".to_string()),
    };
    let state = ViewRegistry::shared()
        .open_view(command)
        .map_err(view_error)?;
    let mut extra = json!({
        "opened": true,
        "viewer_available": viewer_url.is_some(),
        "clocks": Clock::NAMES,
        "semantic_zoom_ladder": SemanticZoom::NAMES,
    });
    let unrendered = viewer_url
        .is_none()
        .then(|| unrendered_view_notice(viewer.err()));
    let unhonored = unrendered.into_iter().chain(guard).collect::<Vec<_>>();
    if !unhonored.is_empty() {
        extra["unhonored"] = json!(unhonored);
    }
    Ok(state_result(&state, extra, viewer_url))
}

/// Reads the view without changing it — semantic state, never pixels.
pub(crate) fn get_state(arguments: &Value, viewer_url: Option<&str>) -> Result<Value, ToolError> {
    let view_id = view_id_of(arguments);
    let Some(state) = ViewRegistry::shared().view_state(Some(&view_id)) else {
        return Err(ToolError::not_found(format!(
            "no view under `{view_id}` — open one with kmp_view_open first"
        )));
    };
    Ok(state_result(
        &state,
        json!({
            "viewer_available": viewer_url.is_some(),
            "reads": "the semantic state of the view, not its pixels",
            "observability": "projection.overlays are queried for the current range and drawn on the shared temporal axis",
        }),
        viewer_url,
    ))
}

/// The app's human handoff uses the same aggregate as the loopback button.
pub(crate) fn take_control(arguments: &Value) -> Result<Value, ToolError> {
    let expected = arguments
        .get("expected_revision")
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            ToolError::invalid_argument("expected_revision must be an unsigned integer")
        })?;
    let state = ViewRegistry::shared()
        .take_control(Some(&view_id_of(arguments)), expected)
        .map_err(view_error)?;
    Ok(state_result(&state, json!({"human_control": true}), None))
}

/// MCP App transport for the aggregate's existing reversible operation. It
/// is never advertised to the model-facing tool surface.
pub(crate) fn undo(arguments: &Value) -> Result<Value, ToolError> {
    let view_id = view_id_of(arguments);
    match ViewRegistry::shared().undo(Some(&view_id), "human") {
        Ok(state) => Ok(state_result(&state, json!({"undone": true}), None)),
        Err(ViewError::UnknownView(id)) => Err(ToolError::not_found(format!(
            "no view under `{id}` — open one with kmp_view_open first"
        ))),
        Err(ViewError::Conflict { .. }) => Err(ToolError::conflict(
            "the view moved before undo could be applied".to_string(),
        )),
        Err(error) => Err(view_error(error)),
    }
}

/// Builds the intent a tool call describes, refusing shapes it does not
/// mean. Vocabulary (clocks, rungs, classes) is the view context's to
/// refuse; shapes are this boundary's.
fn intent_from(arguments: &Value) -> Result<(ViewIntentDto, Vec<String>), ToolError> {
    let mut intent = ViewIntentDto::default();
    let mut refs = Vec::new();

    if let Some(target) = arguments.get("target")
        && let Some(about) = target.get("about").and_then(Value::as_str)
    {
        // Checked like every other reference an intent names: kmp_view_open
        // refuses an absent about, and this is the same door.
        refs.push(about.to_string());
        intent.about = Some(about.to_string());
    }
    if let Some(focus) = arguments.get("focus") {
        let mut built = FocusDto::default();
        if let Some(range) = focus.get("time_range") {
            if let Some(axis) = range.get("axis").and_then(Value::as_str) {
                intent.clock = Some(axis.to_string());
            }
            built.time_range = Some(TimeRangeDto {
                from: range
                    .get("from")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                to: range.get("to").and_then(Value::as_str).map(str::to_string),
            });
        }
        if let Some(list) = focus.get("refs").and_then(Value::as_array) {
            for entry in list {
                let Some(reference) = entry.as_str() else {
                    return Err(ToolError::invalid_argument(
                        "focus.refs holds memory refs, which are strings",
                    ));
                };
                refs.push(reference.to_string());
            }
            built.refs = refs.clone();
        }
        intent.focus = Some(built);
    }
    if let Some(projection) = arguments.get("projection") {
        let strings = |key: &str| {
            projection.get(key).and_then(Value::as_array).map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
        };
        intent.projection = Some(ProjectionDto {
            abouts: strings("abouts"),
            semantic_zoom: projection
                .get("semantic_zoom")
                .and_then(Value::as_str)
                .map(str::to_string),
            dimensions: strings("dimensions"),
            labels: label_selectors(projection)?,
            relation_classes: strings("relation_classes"),
            overlays: strings("overlays"),
        });
    }
    if let Some(selection) = arguments.get("selection") {
        intent.selection = Some(match selection {
            Value::Null => None,
            Value::String(reference) => {
                refs.push(reference.clone());
                Some(reference.clone())
            }
            _ => {
                return Err(ToolError::invalid_argument(
                    "selection is a memory ref or null",
                ));
            }
        });
    }
    if let Some(trace) = arguments.get("trace") {
        intent.trace = Some(match trace {
            Value::Null => None,
            _ => {
                let (Some(from), Some(to)) = (
                    trace.get("from").and_then(Value::as_str),
                    trace.get("to").and_then(Value::as_str),
                ) else {
                    return Err(ToolError::invalid_argument(
                        "a trace needs two ends: `from` and `to`",
                    ));
                };
                refs.push(from.to_string());
                refs.push(to.to_string());
                Some(TraceSelectionDto {
                    from: from.to_string(),
                    to: to.to_string(),
                })
            }
        });
    }
    intent.paths = crate::serving::view_paths_request::requested_paths(arguments, &mut refs)?;
    if let Some(search) = arguments.get("search") {
        intent.search = Some(match search {
            Value::Null => None,
            Value::String(text) => Some(text.clone()),
            _ => return Err(ToolError::invalid_argument("search is text or null")),
        });
    }
    Ok((intent, refs))
}

/// `projection.labels` as `{ key, op, values }` objects — the shape is this
/// boundary's to check, the vocabulary the view context's to refuse.
fn label_selectors(projection: &Value) -> Result<Option<Vec<LabelSelectorDto>>, ToolError> {
    let Some(labels) = projection.get("labels") else {
        return Ok(None);
    };
    let Some(items) = labels.as_array() else {
        return Err(ToolError::invalid_argument(
            "projection.labels is an array of `{ key, op, values }` selectors",
        ));
    };
    items
        .iter()
        .map(|item| {
            let key = item.get("key").and_then(Value::as_str).map(str::trim);
            let op = item.get("op").and_then(Value::as_str).map(str::trim);
            let (Some(key), Some(op)) = (key, op) else {
                return Err(ToolError::invalid_argument(
                    "every projection.labels selector needs `key` and `op`",
                ));
            };
            let values = item
                .get("values")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            Ok(LabelSelectorDto {
                key: key.to_string(),
                op: op.to_string(),
                values,
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

pub(crate) fn projection_names(arguments: &Value) -> ProjectionNames {
    let values = |key: &str| {
        arguments
            .pointer(&format!("/projection/{key}"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    };
    ProjectionNames {
        dimensions: values("dimensions"),
        overlays: values("overlays"),
        labels: arguments
            .pointer("/projection")
            .map(label_selectors)
            .and_then(Result::ok)
            .flatten()
            .unwrap_or_default(),
    }
}

pub(crate) fn about_for_intent(arguments: &Value) -> Option<String> {
    target_about(arguments).or_else(|| retained_about(arguments))
}

/// The about this intent asks the loom to weave, if it asks for one at all.
fn target_about(arguments: &Value) -> Option<String> {
    arguments
        .pointer("/target/about")
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// The about the view already has, which is where the loom stays when an
/// intent names one this store does not hold.
fn retained_about(arguments: &Value) -> Option<String> {
    ViewRegistry::shared()
        .view_state(Some(&view_id_of(arguments)))
        .and_then(|state| state.about)
        .map(|about| about.as_str().to_string())
}

/// The owners the intent will really have once the refs this store does not
/// hold are dropped: the target it can reach, else the about the view already
/// has, plus the layers that exist.
///
/// Its remaining refs are checked against exactly these, because these are
/// the planes the loom will actually draw. Checking them against an owner the
/// store does not hold would report every one of them absent for the wrong
/// reason, and reading a projection scoped to one would fail the call that
/// [#443](https://github.com/underpass-ai/kmp/issues/443) asked to degrade.
pub(crate) fn honored_abouts(arguments: &Value, missing: &[String]) -> Vec<String> {
    let absent = |about: &String| missing.iter().any(|reference| reference == about);
    let mut abouts = abouts_for_intent(arguments)
        .into_iter()
        .filter(|about| !absent(about))
        .collect::<Vec<_>>();
    if target_about(arguments).as_ref().is_some_and(absent)
        && let Some(retained) = retained_about(arguments)
        && !abouts.contains(&retained)
    {
        abouts.insert(0, retained);
    }
    abouts
}

/// Primary and additional owners after this intent. A supplied projection
/// replaces the old one; a selection-only move retains its existing layers.
pub(crate) fn abouts_for_intent(arguments: &Value) -> Vec<String> {
    let mut abouts = about_for_intent(arguments).into_iter().collect::<Vec<_>>();
    let layers = if arguments.get("projection").is_some() {
        arguments
            .pointer("/projection/abouts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect::<Vec<_>>()
    } else {
        ViewRegistry::shared()
            .view_state(Some(&view_id_of(arguments)))
            .and_then(|state| state.projection.abouts)
            .map(|layers| {
                layers
                    .abouts()
                    .iter()
                    .map(|about| about.as_str().to_string())
                    .collect()
            })
            .unwrap_or_default()
    };
    for layer in layers {
        if !abouts.contains(&layer) {
            abouts.push(layer);
        }
    }
    abouts
}

fn omit_unhonored_projection(intent: &mut ViewIntentDto, unavailable: &UnhonoredProjection) {
    let Some(projection) = intent.projection.as_mut() else {
        return;
    };
    if let Some(dimensions) = projection.dimensions.as_mut() {
        dimensions.retain(|name| !unavailable.dimensions.contains(name));
        // `Some([])` is a keep-list with no lanes. If every requested name
        // was a typo, fall back to the unfiltered projection instead of
        // turning a partial intent into an empty loom.
        if dimensions.is_empty() && !unavailable.dimensions.is_empty() {
            projection.dimensions = None;
        }
    }
    if let Some(overlays) = projection.overlays.as_mut() {
        overlays.retain(|name| !unavailable.overlays.contains(name));
    }
    if let Some(labels) = projection.labels.as_mut() {
        // A selector on a key the catalogue lacks is dropped whole; an `in`
        // naming values the key does not hold keeps the ones it does.
        labels.retain_mut(|selector| {
            if unavailable.label_keys.contains(&selector.key) {
                return false;
            }
            if let Some(missing) = unavailable.label_values.get(&selector.key) {
                selector.values.retain(|value| !missing.contains(value));
                if selector.op == "in" && selector.values.is_empty() {
                    return false;
                }
            }
            true
        });
    }
}

/// Whether what is left of the intent frames a window with both ends, which
/// is what takes priority over a trace's own framing. It is asked of the
/// degraded intent, not of the arguments, so the note describes what the view
/// is actually about to do.
fn frames_an_explicit_window(intent: &ViewIntentDto) -> bool {
    intent
        .focus
        .as_ref()
        .and_then(|focus| focus.time_range.as_ref())
        .or(intent.focus_window.as_ref())
        .is_some_and(|range| range.from.is_some() && range.to.is_some())
}

/// The refs an intent names, so the caller can check they exist before the
/// view points at them.
pub(crate) fn refs_named(arguments: &Value) -> Vec<String> {
    intent_from(arguments)
        .map(|(_, refs)| refs)
        .unwrap_or_default()
}

/// The paths search an intent asks for, once the refs this store does not
/// hold are dropped: `None` when it asks for none or an end is absent.
pub(crate) fn paths_to_search(
    arguments: &Value,
    missing: &UnhonoredRefs,
) -> Option<kmp_viewer::PathsDto> {
    let (mut intent, _) = intent_from(arguments).ok()?;
    missing.omit_from(&mut intent);
    intent.paths.flatten()
}

/// Applies one intent atomically: focus, clock, filters, selection, trace —
/// under optimistic concurrency and idempotency.
///
/// Absence degrades here, it does not collapse the call. A ref this store
/// does not hold is dropped from the facet that named it and reported through
/// the same `unhonored` channel an unrenderable dimension or overlay already
/// uses; if nothing the intent named survives, the view does not move and the
/// first note says so. `kmp_view_open` deliberately answers the same absence
/// the other way — see [`open`] for why the two differ
/// ([#443](https://github.com/underpass-ai/kmp/issues/443)).
pub(crate) fn apply_intent(
    arguments: &Value,
    missing_refs: &UnhonoredRefs,
    unavailable: UnhonoredProjection,
    searched: crate::serving::view_path_search::SearchedPaths,
) -> Result<Value, ToolError> {
    let view_id = view_id_of(arguments);
    // A replay is answered before the revision is checked: the intent under
    // that key already landed, so this is success, not a conflict. The state
    // that comes back is the present one, which is how a caller still sees
    // that the person has since moved.
    let Some(idempotency_key) = arguments.get("idempotency_key").and_then(Value::as_str) else {
        return Err(ToolError::invalid_argument(
            "kmp_view_apply_intent needs `idempotency_key`: a retried intent must be the same \
             intent, not a second one",
        ));
    };
    let (mut intent, _) = intent_from(arguments)?;
    // The digest is taken before store-local names are omitted, so a retry
    // remains the same intent even if the mounted catalog changed.
    let intent_digest = logical_digest(&intent);
    let mut unhonored = missing_refs.omit_from(&mut intent);
    searched.apply_to(&mut intent, &mut unhonored);
    omit_unhonored_projection(&mut intent, &unavailable);
    let label_notes = unavailable.label_notes();
    unhonored.extend(
        unavailable
            .dimensions
            .into_iter()
            .chain(unavailable.overlays)
            .chain(label_notes),
    );
    if intent.trace.as_ref().is_some_and(Option::is_some) && frames_an_explicit_window(&intent) {
        unhonored.push("trace framing (explicit focus.time_range has priority)".to_string());
    }
    let command = ApplyIntentCommand {
        view_id: Some(view_id),
        expected_revision: arguments.get("expected_revision").and_then(Value::as_u64),
        idempotency_key: Some(idempotency_key.to_string()),
        intent_digest: Some(intent_digest.as_str().to_string()),
        intent,
        actor: arguments
            .get("actor")
            .and_then(Value::as_str)
            .unwrap_or("agent")
            .to_string(),
        explanation: arguments
            .get("explanation")
            .and_then(Value::as_str)
            .map(str::to_string),
        unhonored,
    };

    match ViewRegistry::shared().apply_intent(command) {
        Ok(applied) => Ok(state_result(
            &applied.state,
            json!({
                "applied": applied.applied,
                "unhonored": applied.unhonored,
            }),
            None,
        )),
        Err(ViewError::Conflict {
            expected,
            actual,
            current,
        }) => Err(ToolError::conflict(format!(
            "the view moved while this intent was being prepared: it expected revision \
             {expected} and the view is at {actual}. Rebase on the state in \
             kmp_view_get_state and apply again — the person at the loom has right of way. \
             Their clock is `{}`, their selection is {}.",
            current.clock.as_str(),
            current
                .selection
                .as_ref()
                .map(|reference| format!("`{}`", reference.as_str()))
                .unwrap_or_else(|| "nothing".to_string())
        ))),
        Err(ViewError::UnknownView(id)) => Err(ToolError::not_found(format!(
            "no view under `{id}` — open one with kmp_view_open first"
        ))),
        Err(error) => Err(view_error(error)),
    }
}
