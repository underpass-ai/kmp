//! Query-parameter decoding for the memory read routes: each helper turns
//! one raw parameter into the kernel's vocabulary, or into a refusal that
//! names what was wrong with it — extracted from the route handlers as the
//! 2026-08-28 conformance audit prescribed.

use kmp_domain::{DimensionSelection, LabelSelector, LabelSelectorOperator, TemporalAxis};

use crate::http::{HttpRequest, HttpResponse};

const DEFAULT_GRAPH_DEPTH: u32 = 2;
const MAX_GRAPH_DEPTH: u32 = 6;
const DEFAULT_TOKEN_BUDGET: u32 = 16_384;
const MAX_TOKEN_BUDGET: u32 = 262_144;
const DEFAULT_NODE_BATCH_EDGES: u32 = 2048;
const MAX_NODE_BATCH_EDGES: u32 = 32_768;

/// A number a caller sent, or a refusal naming what was wrong with it.
///
/// Absent means "use the default"; present and unparseable means the caller
/// believes they asked for something. Answering 200 to `depth=abc` as though
/// it read `depth=2` is the one thing every other refusal in this codebase is
/// written not to do — `scope` and `dims` next door already say so by name.
/// Out of range is still clamped: a bound is a policy, not a mistake.
pub(crate) fn numeric_param<T>(
    request: &HttpRequest,
    key: &str,
    default: T,
) -> Result<T, HttpResponse>
where
    T: std::str::FromStr,
{
    Ok(optional_numeric_param(request, key)?.unwrap_or(default))
}

/// A number without a default: absent stays absent, present must parse.
pub(crate) fn optional_numeric_param<T>(
    request: &HttpRequest,
    key: &str,
) -> Result<Option<T>, HttpResponse>
where
    T: std::str::FromStr,
{
    match request.param(key) {
        None => Ok(None),
        Some(value) => value.parse::<T>().map(Some).map_err(|_| {
            HttpResponse::error(
                400,
                &format!("parameter `{key}` is not a number: `{value}`"),
            )
        }),
    }
}

pub(crate) fn depth_param(request: &HttpRequest) -> Result<u32, HttpResponse> {
    Ok(numeric_param(request, "depth", DEFAULT_GRAPH_DEPTH)?.clamp(1, MAX_GRAPH_DEPTH))
}

pub(crate) fn budget_param(request: &HttpRequest) -> Result<u32, HttpResponse> {
    Ok(numeric_param(request, "budget", DEFAULT_TOKEN_BUDGET)?.clamp(256, MAX_TOKEN_BUDGET))
}

/// The edge budget of one node batch. Zero or absent selects the default, as
/// the gRPC contract reads it; a larger request is clamped like every other
/// bound here.
pub(crate) fn max_edges_param(request: &HttpRequest) -> Result<u32, HttpResponse> {
    Ok(
        match numeric_param(request, "max_edges", DEFAULT_NODE_BATCH_EDGES)? {
            0 => DEFAULT_NODE_BATCH_EDGES,
            edges => edges.min(MAX_NODE_BATCH_EDGES),
        },
    )
}

/// A list written as a JSON array, or `None` when the value is not one and is
/// to be read as a separated list. The array is how a name that holds the
/// separator itself travels whole.
fn json_list<T: serde::de::DeserializeOwned>(raw: &str) -> Option<Vec<T>> {
    raw.trim_start()
        .starts_with('[')
        .then(|| serde_json::from_str(raw).ok())
        .flatten()
}

/// `ids=a,b`, or `ids=["a,1","b"]` when a ref holds a comma of its own.
pub(crate) fn ref_list_param(request: &HttpRequest, key: &str) -> Option<Vec<String>> {
    let raw = request.param(key)?;
    let refs = json_list(raw).unwrap_or_else(|| raw.split(',').map(ToString::to_string).collect());
    Some(
        refs.iter()
            .map(|id| id.trim())
            .filter(|id| !id.is_empty())
            .map(ToString::to_string)
            .collect(),
    )
}

/// One label predicate as a query parameter spells it: `key op value|value`,
/// several joined by `;`. The same grammar carries a person's chips in the
/// view report and a projection read's filter, so the loom speaks one
/// selector language on the wire it does not have a JSON body for. A key or
/// a value may hold a space, a `;` or a `|`; the same predicates then travel
/// as a JSON array of `{ "key", "op", "values" }`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct LabelSelectorParam {
    pub(crate) key: String,
    pub(crate) op: String,
    #[serde(default)]
    pub(crate) values: Vec<String>,
}

/// `labels=task in launch|other;incident notexists` — every predicate the
/// caller sent, its shape checked here and its vocabulary by whoever builds
/// the selector. An empty parameter is no predicate.
pub(crate) fn label_selector_params(
    request: &HttpRequest,
) -> Result<Vec<LabelSelectorParam>, HttpResponse> {
    let Some(raw) = request.param("labels") else {
        return Ok(Vec::new());
    };
    if let Some(predicates) = json_list(raw) {
        return Ok(predicates);
    }
    raw.split(';')
        .map(str::trim)
        .filter(|clause| !clause.is_empty())
        .map(|clause| {
            let mut words = clause.split_whitespace();
            let (Some(key), Some(op)) = (words.next(), words.next()) else {
                return Err(HttpResponse::error(
                    400,
                    &format!(
                        "label selector `{clause}` needs a key and an operator: `key in a|b`, `key notin a`, `key exists`, `key notexists`"
                    ),
                ));
            };
            let values = words
                .flat_map(|word| word.split('|'))
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string)
                .collect();
            Ok(LabelSelectorParam {
                key: key.to_string(),
                op: op.to_string(),
                values,
            })
        })
        .collect()
}

/// `scope=all` widens recall to every about the kernel indexes — the global
/// graph. `dims=a,b` restricts to those dimension kinds. `scope_ids=a,b`
/// keeps only those values, coordinate by coordinate. `labels=…` filters by
/// the entry's whole label map with the kernel's four operators. Defaults
/// mirror `kmp_wake`: the current about, all dimensions, no predicate. The
/// whole of `DimensionSelection` is reachable here, because the kernel
/// already fills it and a viewer that asked with a smaller spoon drew fewer
/// labels than the store held.
pub(crate) fn dimension_selection(
    request: &HttpRequest,
) -> Result<DimensionSelection, HttpResponse> {
    let selectors = label_selector_params(request)?
        .into_iter()
        .map(|param| {
            let operator = match param.op.as_str() {
                "in" => LabelSelectorOperator::In,
                "notin" => LabelSelectorOperator::NotIn,
                "exists" => LabelSelectorOperator::Exists,
                "notexists" => LabelSelectorOperator::NotExists,
                other => {
                    return Err(HttpResponse::error(
                        400,
                        &format!(
                            "unknown label operator `{other}`; expected `in`, `notin`, `exists` or `notexists`"
                        ),
                    ));
                }
            };
            LabelSelector::new(param.key, operator, param.values)
                .map_err(|error| HttpResponse::error(400, &error.to_string()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let scope_ids = ref_list_param(request, "scope_ids").unwrap_or_default();
    let selection = match request.param("dims") {
        Some(dims) => {
            let kinds: Vec<String> = dims
                .split(',')
                .map(str::trim)
                .filter(|kind| !kind.is_empty())
                .map(ToString::to_string)
                .collect();
            if kinds.is_empty() {
                return Err(HttpResponse::error(400, "parameter `dims` holds no kinds"));
            }
            DimensionSelection::only(kinds)
        }
        None => DimensionSelection::all(),
    }
    .with_scope_ids(scope_ids)
    .with_selectors(selectors);
    Ok(match request.param("scope") {
        Some("all") => selection.with_all_about_scope(),
        Some("current") | None => selection,
        Some(other) => {
            return Err(HttpResponse::error(
                400,
                &format!("unknown scope `{other}`; expected `current` or `all`"),
            ));
        }
    })
}

pub(crate) fn axis_param(request: &HttpRequest) -> Result<TemporalAxis, HttpResponse> {
    match request.param("axis").or_else(|| request.param("clock")) {
        None => Ok(TemporalAxis::Default),
        Some("occurred") => Ok(TemporalAxis::Occurred),
        Some("observed") => Ok(TemporalAxis::Observed),
        Some("ingested") => Ok(TemporalAxis::Ingested),
        Some("validity") => Ok(TemporalAxis::Validity),
        Some(other) => Err(HttpResponse::error(
            400,
            &format!(
                "unknown temporal axis `{other}`; expected `occurred`, `observed`, `ingested` or `validity`"
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(query: &[(&str, &str)]) -> HttpRequest {
        HttpRequest {
            method: "GET".to_string(),
            path: "/api/projection".to_string(),
            query: query
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
            host: None,
            cookie: None,
            accept_encoding: None,
            origin: None,
            fetch_site: None,
        }
    }

    #[test]
    fn absent_means_default_and_out_of_range_is_clamped_policy() {
        assert_eq!(depth_param(&request(&[])).expect("default"), 2);
        assert_eq!(
            depth_param(&request(&[("depth", "99")])).expect("clamped"),
            6
        );
        assert_eq!(
            budget_param(&request(&[("budget", "1")])).expect("clamped"),
            256
        );
        assert!(depth_param(&request(&[("depth", "abc")])).is_err());
        assert_eq!(
            optional_numeric_param::<usize>(&request(&[]), "entries").expect("absent"),
            None
        );
        assert_eq!(
            optional_numeric_param::<usize>(&request(&[("entries", "3")]), "entries")
                .expect("a number"),
            Some(3)
        );
        assert!(
            optional_numeric_param::<usize>(&request(&[("entries", "abc")]), "entries").is_err()
        );
    }

    #[test]
    fn dimension_selection_speaks_the_wake_defaults() {
        assert!(dimension_selection(&request(&[])).is_ok());
        assert!(dimension_selection(&request(&[("dims", "a,b")])).is_ok());
        assert!(dimension_selection(&request(&[("dims", " , ")])).is_err());
        assert!(dimension_selection(&request(&[("scope", "all")])).is_ok());
        assert!(dimension_selection(&request(&[("scope", "galaxy")])).is_err());
    }

    /// The whole selection the kernel takes is reachable from the query
    /// string: values by `scope_ids`, predicates by `labels`, in one
    /// grammar the view report shares.
    #[test]
    fn scope_ids_and_label_selectors_reach_the_kernel_selection() {
        let selection = dimension_selection(&request(&[
            ("scope_ids", "task:launch, task:other"),
            (
                "labels",
                "task in launch|other; incident notexists ;env notin prod",
            ),
        ]))
        .expect("a full selection");
        assert_eq!(selection.scope_ids().len(), 2);
        let selectors = selection.selectors();
        assert_eq!(selectors.len(), 3);
        let by_key = |key: &str| selectors.iter().find(|s| s.key() == key).expect(key);
        assert_eq!(by_key("task").operator(), LabelSelectorOperator::In);
        assert_eq!(by_key("task").values().len(), 2);
        assert_eq!(
            by_key("incident").operator(),
            LabelSelectorOperator::NotExists
        );
        assert_eq!(by_key("env").operator(), LabelSelectorOperator::NotIn);
        assert!(
            !dimension_selection(&request(&[]))
                .expect("default")
                .has_selectors()
        );

        for broken in ["task", "task like launch", "task in", "task exists launch"] {
            assert!(
                dimension_selection(&request(&[("labels", broken)])).is_err(),
                "`{broken}` is refused, not guessed"
            );
        }
    }

    /// A label key or value, and a ref, may hold the very characters the
    /// separated forms split on. Written as JSON they arrive whole; the
    /// separated forms go on meaning what they meant.
    #[test]
    fn names_that_hold_a_separator_travel_as_json() {
        let selection = dimension_selection(&request(&[(
            "labels",
            r#"[{"key":"release train","op":"in","values":["a|b","c;d"]},{"key":"env","op":"exists"}]"#,
        )]))
        .expect("a JSON filter");
        let selectors = selection.selectors();
        assert_eq!(selectors.len(), 2);
        let train = selectors
            .iter()
            .find(|selector| selector.key() == "release train")
            .expect("the key with a space");
        assert_eq!(train.values().len(), 2);

        let refs = |raw: &str| ref_list_param(&request(&[("ids", raw)]), "ids").expect("refs");
        assert_eq!(refs(r#"["a:1,2","b"]"#), ["a:1,2", "b"]);
        assert_eq!(refs("a, b,,"), ["a", "b"]);
        assert_eq!(
            refs("[draft],b"),
            ["[draft]", "b"],
            "not JSON, so a plain list"
        );
        assert!(ref_list_param(&request(&[]), "ids").is_none());
    }

    #[test]
    fn axes_refuse_names_outside_their_vocabulary() {
        for axis in ["occurred", "observed", "ingested", "validity"] {
            assert!(axis_param(&request(&[("axis", axis)])).is_ok());
        }
        // `clock` is an accepted spelling of the same parameter.
        assert!(axis_param(&request(&[("clock", "observed")])).is_ok());
        assert!(axis_param(&request(&[("axis", "vibes")])).is_err());
    }
}
