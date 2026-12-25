use crate::contract::cross_field_rule::tagged;
use crate::contract::writer_memory_kinds::WRITER_MEMORY_KINDS;
use serde_json::{Value, json};

use crate::contract::schema::definition::{ToolEffect, tool_definition_with_output};
#[allow(unused_imports)]
use crate::contract::schema::primitives::*;
#[allow(unused_imports)]
use crate::contract::schema::relation_vocabulary::*;
#[allow(unused_imports)]
use crate::contract::schema::request_shape::*;
#[allow(unused_imports)]
use crate::contract::schema::response_shape::*;
#[allow(clippy::unused_unit)]
pub(crate) fn definition() -> Value {
    tool_definition_with_output(
        "kmp_write_memory",
        ToolEffect::Write {
            destructive: true,
            idempotent: true,
        },
        "Record facts with evidence and labels (`memories`), link stored memories (`relations`) or attach search renderings (`search_summaries`): the usual writer.",
        write_memory_schema(),
        write_memory_output_schema(),
    )
}

pub(crate) fn write_memory_schema() -> Value {
    let labels = json!({
        "type": "object", "minProperties": 1,
        "additionalProperties": {"type":"array","minItems":1,"uniqueItems":true,"items":{"type":"string","minLength":1}},
        "description": "Required for every record, shared here or on the record, e.g. {\"topic\":[\"write-path\"]}. Key-to-array memberships; each value is materialized. Reuse the about's keys from kmp_wake; a shared string does not prove entity identity."
    });
    let observed = json!({"type":["string","null"],"description":"When this fact became known, with its true RFC3339 UTC offset. Omit for the packet observation; if neither is supplied, KMP uses the exact ingestion time. Null resets to ingestion time. Explicit backfill is preserved; more than five minutes ahead is refused."});
    let occurred = json!({"type":["string","null"],"description":"When the event occurred, if known. Records inherit the packet value when omitted; null explicitly keeps occurrence unknown. KMP never substitutes observation or ingestion for an unknown occurrence."});
    let valid_from = string_schema(
        "Inclusive start of the recorded state's validity, only if known. Omit an unknown start; observation time is not a substitute.",
    );
    let valid_until = string_schema(
        "Exclusive end of the recorded state's validity, only if known from this source. Do not backdate knowledge from a later report.",
    );
    let rank = json!({"type":"integer","minimum":1});
    let relation = json!({
        "type":"object","additionalProperties":false,"required":["ref","rel"],
        "allOf":[link_class_rule()],
        "properties":{
            "ref":string_schema("Exact local id (with or without @) in this packet, or an existing canonical ref. No fuzzy matching. Rich links require the server neighborhood review, even with local targets or strict:false. Only same_event_as/same_entity_as may cross abouts, with the returned kmp_relate proposal."),
            "rel":{"type":"string","enum":writer_relation_names(),"description":relation_vocabulary_description("Choose the specific relation justified by the source.")},
            "class":writer_class_schema(),
            "why":string_schema("Why this specific semantic connection holds and what a later reader should understand. Required for non-structural links."),
            "evidence":string_schema("The concrete observation or source supporting the relation rationale. Required for non-structural links."),
            "confidence":{"type":"string","enum":["high","medium","low","unknown"],"default":"unknown"}
        }
    });
    let search_expansions = json!({
        "type":"array","maxItems":6,
        "description":"Optional short ways a later reader may ask for this memory, in words it does not use: questions it answers, paraphrases, keys in the other language (Spanish or English). No new facts, numbers or answers. Kept only on a store that opted in, when TypeSafe Jev reads each as belonging to the memory; searched as their own surface, never cited: a question reaching the memory only through them brings its own text back outside the answer core, marked reached_by expansion.",
        "items":{"type":"string","minLength":1,"maxLength":120}
    });
    let memories = json!({
        "type":"array","minItems":1,
        "description":"One or more source-backed records. All ids and proof links are validated before one commit in this about. Shared labels union with record labels; every record needs at least one membership (labels here or per record). A one-record packet uses the same shape. Independent facts may be unlinked; do not invent relations.",
        "items":{
            "type":"object","additionalProperties":false,
            "required":["id","kind","summary"],
            "properties":{
                "id":{"type":"string","pattern":"^[A-Za-z][A-Za-z0-9_-]*$","description":"Local name. Use this exact name or @name in connect_to.ref, including forward links. local_refs returns its canonical address."},
                "ref":string_schema("Omit for a new memory. An explicit canonical ref updates that exact entry and must be a safe descendant of this about, not its anchor or an internal evidence/dimension object."),
                "kind":{"type":"string","enum":WRITER_MEMORY_KINDS,"description":"What this memory records. No separate writer intent is needed."},
                "summary":string_schema("Literal memory text, in the language of the work. Ask cites this text byte for byte."),
                "summary_en":string_schema("Required when summary is not English; worth adding to an English one that leans on its context (a copy is dropped). Your English search rendering: a text that stands alone, with names for pronouns, the real date beside a relative one and everyday synonyms, keeping numbers, identifiers and acronyms as written. Strict mode refuses a wrong-language, thin or identifier-dropping rendering; removing it never passes. Search uses it; citations keep summary."),
                "search_expansions":search_expansions.clone(),
                "evidence":string_schema("Concrete source or observation supporting this memory. Required unless options.strict is explicitly false."),
                "labels":labels,
                "observed_at":observed,
                "occurred_at":occurred,
                "valid_from":valid_from,
                "valid_until":valid_until,
                "rank":rank,
                "connect_to":{
                    "description":"Justified links: containing memory -> rel -> target. Each declaration and its generated evidence use the containing member's effective observation (root default, member override, or exact ingestion for null). Target clocks do not date the link. Occurrence and validity remain unknown.",
                    "type":"array","items":relation
                }
            }
        }
    });
    let link = json!({
        "type":"object","additionalProperties":false,
        "required":["from","to","rel","why","evidence"],
        "allOf":[link_class_rule()],
        "properties":{
            "from":string_schema("Existing memory of this about that asserts the link. Its stored text, evidence, coordinates, labels, metadata and ingestion history are preserved; a canonical ref returned by a read, never a local id."),
            "to":string_schema("Existing target, also preserved. Only same_event_as/same_entity_as may name a ref of another about, with the returned kmp_relate proposal in read_context."),
            "rel":{"type":"string","enum":writer_relation_names(),"description":relation_vocabulary_description("Choose the specific relation justified by the source.")},
            "class":writer_class_schema(),
            "why":string_schema("Why this specific semantic connection holds and what a later reader should understand. Always required here: a relation-only write declares no structural link."),
            "evidence":string_schema("The concrete observation or source supporting the rationale. Stored as its own evidence node beside both memories; it never replaces the evidence they already carry."),
            "confidence":{"type":"string","enum":["high","medium","low","unknown"],"default":"unknown"},
            "observed_at":{"type":["string","null"],"description":"When this link was asserted, with its true RFC3339 UTC offset. Omit for the packet observation; null for the exact ingestion time. The endpoints' own clocks never date the link, so an old source linked today is linked today."}
        }
    });
    let relations = json!({
        "type":"array","minItems":1,
        "description":"Evidenced links between memories that already exist in this about, separately from memories. KMP validates the stored endpoints and commits only links and evidence, so concurrent source updates remain intact. Each link and its evidence carry their own observation. Labels, occurrence, validity and rank cannot accompany it; use memories to record a new fact and kmp_relabel to change memberships.",
        "items":link
    });
    json!({
        "type":"object", "additionalProperties":false,
        "required":["about","actor"],
        "properties":{
            "about":string_schema("Exact about receiving this one transaction. Never inferred or changed by a default."),
            "actor":string_schema("Human, agent or component producing the write. Omitted: the MCP client name from initialize, or mcp-client."),
            "observed_at":json!({"type":["string","null"],"description":"Shared observation and packet provenance. Omit or null for the exact ingestion time. Preserve an explicit source-backed RFC3339 observation; records may override it. Unknown occurrence is never inferred."}),
            "occurred_at":occurred,
            "valid_from":valid_from,
            "valid_until":valid_until,
            "rank":rank,
            "source_kind":{"type":"string","enum":["human","agent","projection","derived"],"default":"agent"},
            "labels":labels,
            "memories":memories,
            "relations":relations,
            "search_summaries":{
                "type":"array","minItems":1,
                "description":"Attach English search renderings or judged search expansions to existing memories, separately from memories. KMP reads the stored text, kind, coordinates and metadata first and preserves them. Duplicate targets or an invalid rendering reject the whole packet.",
                "items":{"type":"object","additionalProperties":false,"required":["ref"],
                    "allOf":[tagged("write.summary-content", json!({"anyOf":[{"required":["summary_en"]},{"required":["search_expansions"]}]}))],
                    "properties":{
                    "ref":string_schema("Existing memory in this about. The stored source is not replaced."),
                    "summary_en":string_schema("English search rendering of the stored source, retaining its numbers, identifiers and acronyms."),
                    "search_expansions":search_expansions
                }}
            },
            "read_context":read_context_schema(),
            "review_token":string_schema("Returned neighborhood token, bound to this exact packet and context. Prefer the returned continuation. Omit on a new or corrected proposal; stale tokens refresh context without writing."),
            "idempotency_key":string_schema("One stable key per logical packet. Exact retries keep refs; a different payload must not reuse an accepted key. Keys are global to the store, not per about. Omit to derive the key from the payload."),
            "options":{
                "type":"object","additionalProperties":false,
                "properties":{
                    "dry_run":{"type":"boolean","description":"Explicit preview against the selected store, without commit or reservation. Defaults to false: rich links still receive neighborhood review before a later commit. Requires an available backend."},
                    "strict":{"type":"boolean","default":true,"description":"Defaults to true. Requires evidence, justified supported relations, and valid search renderings; never bypasses neighborhood review; refuses resembling new labels unless confirmed."},
                    "labels_new":{"type":"array","items":{"type":"string"},"description":"Keys whose new values are intentional after consulting the catalogue. Every named key must occur in the packet; the kernel neither renames nor merges a label silently."},
                    "sequence":{"type":"integer","minimum":1,"description":"Optional first sequence, advanced per record. Omit for the next free sequence in each coordinate. Not used for search_summaries, which preserve stored coordinates."}
                }
            }
        },
        "allOf":[
            tagged("write.one-form", json!({"oneOf":[{"required":["memories"]},{"required":["search_summaries"]},{"required":["relations"]}]})),
            tagged("write.labels", json!({
                "if":{"required":["memories"]},
                "then":{"anyOf":[{"required":["labels"]},{"properties":{"memories":{"items":{"required":["labels"]}}}}]}
            })),
            tagged("write.evidence", json!({
                "if":{"required":["memories"],"not":{"required":["options"],"properties":{"options":{"required":["strict"],"properties":{"strict":{"const":false}}}}}},
                "then":{"properties":{"memories":{"items":{"required":["evidence"]}}}}
            })),
            tagged("write.summaries-form", json!({
                "if":{"required":["search_summaries"]},
                "then":{
                    "properties":{"options":{"not":{"anyOf":[{"required":["sequence"]},{"required":["labels_new"]}]}}},
                    "not":{"anyOf":[{"required":["labels"]},{"required":["occurred_at"]},{"required":["valid_from"]},{"required":["valid_until"]},{"required":["rank"]},{"required":["read_context"]},{"required":["review_token"]}]}
                }
            })),
            tagged("write.relations-form", json!({
                "if":{"required":["relations"]},
                "then":{
                    "properties":{"options":{"not":{"anyOf":[{"required":["sequence"]},{"required":["labels_new"]}]}}},
                    "not":{"anyOf":[{"required":["labels"]},{"required":["occurred_at"]},{"required":["valid_from"]},{"required":["valid_until"]},{"required":["rank"]}]}
                }
            }))
        ]
    })
}

/// A link whose relation admits more than one class names its class.
fn link_class_rule() -> Value {
    tagged(
        "write.link-class",
        json!({
            "if":{"required":["rel"],"properties":{"rel":{"enum":writer_relations_requiring_class()}}},
            "then":{"required":["class"]}
        }),
    )
}

pub(crate) fn read_context_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "description": "Caller-supplied audit of which stored refs were read before choosing a relation. Neighborhood review is enforced separately; KMP cannot prove that a caller actually read them, so prior_context_observed is an asserted audit fact rather than a server observation.",
        "properties": {
            "inspected_refs": {
                "type": "array",
                "items": string_schema("Memory ref inspected with kmp_inspect before writing.")
            },
            "temporal_refs": {
                "type": "array",
                "items": string_schema("Memory ref observed through kmp_time before writing.")
            },
            "wake_refs": {
                "type": "array",
                "items": string_schema("Memory ref observed in a kmp_wake packet before writing.")
            },
            "ask_refs": {
                "type": "array",
                "items": string_schema("Memory ref observed in deterministic kmp_ask proof/evidence before writing.")
            },
            "trace_paths": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["from", "to"],
                    "properties": {
                        "from": string_schema("Trace source ref observed before writing."),
                        "to": string_schema("Trace target ref observed before writing."),
                        "refs": {
                            "type": "array",
                            "items": string_schema("Optional intermediate ref observed in the trace path.")
                        }
                    }
                }
            },
            "relate_proposals": {
                "type": "array",
                "description": "Proposals kmp_relate returned, handed back as they came: the proof a writer carries when it declares an equivalence to a ref of another about.",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["from", "to", "proposed_by"],
                    "properties": {
                        "from": string_schema("The proposal's `from`, as kmp_relate returned it."),
                        "to": string_schema("The proposal's `to`, as kmp_relate returned it."),
                        "proposed_by": {
                            "type": "array",
                            "minItems": 1,
                            "items": {
                                "type": "string",
                                "enum": ["identifier", "summary", "entity"]
                            }
                        }
                    }
                }
            }
        }
    })
}

pub(crate) fn write_memory_output_schema() -> Value {
    output_object(json!({
        "feedback": json!({
            "type": "array",
            "description": "Validation signals. Codes and paths come from validation, not message parsing. A warning can accompany acceptance; never invent missing proof.",
            "items": output_object(json!({
                "code": described("string", "Stable rule identifier."),
                "severity": described("string", "error for a refusal; warning for accepted relations whose prior context needs review."),
                "field": described("string", "Argument path, for example memories[1].evidence; empty denotes the request as a whole."),
                "reason": described("string", "What must be corrected using actual sources."),
                "allowed_values": string_array("Valid vocabulary when the refused field has one; choose using the source, never automatically substitute a kind."),
                "expected_type": described("string", "JSON type required by an INVALID_TYPE refusal, such as array or object."),
                "received_type": described("string", "Actual JSON type at the refused field; a JSON-encoded string remains string and is never coerced."),
                "action": {"anyOf": [output_object(json!({
                    "tool": described("string", "Supported reading move, not proof that the proposed relation holds."),
                    "arguments": described("object", "Complete arguments to execute that read.")
                })), {"type":"null"}]}
            }))
        }),
        "accepted": described("boolean", "True only when the canonical ingest was committed; false for a preview or pending context review."),
        "status": json!({"type":"string","enum":["committed","replayed","validated","needs_review","rejected","unconfirmed"],"description":"committed appended a command; replayed returned its earlier acceptance; validated is a preview; needs_review has applied nothing and returns context to review; rejected failed validation. unconfirmed cannot establish persistence: retain the logical key when resolving a transport failure."}),
        "neighborhood": described("object", "Bounded literal context: stored/proposed items, exact refs, clocks, reasons, omissions, token and complete stored_abouts ownership. Proximity does not prove a relation; expand partial stored context when needed."),
        "next_actions": described("array", "For needs_review, the bound write continuation. Review first; resuming rechecks context. No human approval per write is required."),
        "expand_context": described("array", "Native reads only for stored_abouts to expand omitted stored surroundings. Complete their relevant pages."),
        "clocks": crate::contract::schema::write_clocks::write_clocks_schema(),
        "clock_defaults": output_object(json!({
            "observed_at": described("string", "ingested_at: omitted/null observation is resolved by the kernel. Previews describe a plan, never a committed timestamp."),
            "entries": described("integer", "Memories needing implicit observation, counted once across labels."),
            "provenance": described("boolean", "Packet provenance also defaults to this write's ingestion time; search-summary updates preserve original fact clocks.")
        })),
        "dry_run": described("boolean", "Whether this response is a validated preview that wrote nothing."),
        "validation": output_object(json!({
            "scope": described("string", "current_store for a live embedded/gRPC preview; fixture for a simulated backend. A successful preview is not a reservation or a commit.")
        })),
        "warnings": string_array("Store notices qualifying this preview or accepted write; retain them."),
        "read_after_write_ready": described("boolean", "Whether a read now observes the accepted write."),
        "coverage": output_object(json!({
            "scope": described("string", "submitted_packet: coverage of the declaration only."),
            "complete": described("boolean", "All declared records and label memberships validated; accepted determines persistence."),
            "source_coverage": described("string", "not_assessed: KMP cannot detect facts omitted by the writer."),
            "memories": described("integer", "Declared source memories."),
            "search_summaries": described("integer", "Updated search renderings."),
            "relations": described("integer", "Declared semantic links."),
            "evidence": described("integer", "Compiled evidence objects."),
            "label_memberships": described("integer", "Declared per-memory key/value pairs after shared-label union."),
            "preserved_memberships": described("integer", "Existing memberships preserved by search_summaries. Omitted for relations, which do not enumerate or rewrite source coordinates; attachment.unchanged_sources names the untouched endpoints.")
        })),
        "receipt": output_object(json!({
            "ref": described("string", "Immutable accepted-command audit ref. Absent for previews and simulated backends."),
            "action": output_object(json!({
                "tool": described("string", "kmp_inspect; execute only when accepted detail is needed."),
                "arguments": described("object", "Complete arguments. object.text holds JSON with receipt.canonical_memory, receipt.writer diagnostics and command revision/hash. It is a historical snapshot, not current graph state.")
            }))
        })),
        "summary": described("string", "Counts and scope of the semantic write the planner prepared."),
        "generated_refs": string_array("Stable refs generated for entries whose ref the caller omitted. Their identity suffix is deterministic for an exact logical-write retry and distinct across different writes."),
        "local_refs": json!({"type": "object", "additionalProperties": {"type": "string"}, "description": "For a memories packet, local id to canonical memory ref. Preview refs are planned; accepted=true confirms persistence."}),
        "labels": output_object(json!({
            "written": described("array", "The labels this write carries, each `key` and `value`, in the order their coordinates were emitted."),
            "created": described("array", "Of those, the labels the about did not hold before this write. Present only after a committed write; vocabulary grows here, so read it."),
            "resembling": described("array", "After a committed non-strict write: the labels written that resemble one the about already held, each with `key`, `value`, `existing_key`, `existing_value`, `kind` and `why`. Under strict such a write is refused instead, naming both labels, unless `options.labels_new` insists.")
        })),
        "relations": json!({
            "type":"array",
            "description":"Compiled source -> relation -> target triples, in canonical ingest order. @id resolves through local_refs; other endpoints remain canonical refs. Review direction and scope against the source: acceptance does not prove semantic fidelity.",
            "items":{
                "type":"object","additionalProperties":false,"required":["from","rel","to"],
                "properties":{
                    "from":described("string", "Source memory, the containing record in the request."),
                    "rel":described("string", "Compiled relation type."),
                    "to":described("string", "Target memory addressed by connect_to.ref.")
                }
            }
        }),
        "attachment": output_object(json!({
            "created": output_object(json!({
                "relations": described("array", "Links this relation-only write brought into existence: from, rel, to, class, confidence, the observation the link itself carries, and the evidence node created with it. Absent observed_at means the kernel stamped its ingestion instant, never an endpoint's clock."),
                "evidence": string_array("Evidence nodes created by this write. Their ids are derived from the logical write identity and the triple, so an exact retry replays onto the same node and a later link to the same pair adds a new one instead of overwriting it.")
            })),
            "unchanged_sources": string_array("The endpoint refs this relation-only write leaves untouched. Source text, evidence, coordinates, labels, metadata and ingestion history are not rewritten.")
        })),
        "replacement": output_object(json!({
            "memories": described("array", "Memories this packet wrote at a ref the caller supplied, each with the evidence this write put on it and the observation it now carries. A supplied ref replaces whatever that entry held; use relations to add a link without replacing a source.")
        })),
        "relation_quality": described("array", "Preview per-relation validation. After commit, recover it with receipt.action."),
        "relation_quality_metrics": described("object", "Preview counts and prior-context coverage; stored in the receipt after commit."),
        "ingest_preview": described("object", "Canonical kmp_ingest arguments. Present only on dry-run."),
        "diagnostics": described("array", "Planner diagnostics that qualify the write."),
        "search_expansions": output_object(json!({
            "stored": described("object", "Memory ref to the expansions kept, each read by Jev as belonging to it at the store's bar."),
            "refused": described("array", "Each refused expansion as {ref, expansion, why}: the lint's fault or Jev's reading."),
            "judged_by": described("string", "The judge and its bar."),
            "jev": described("object", "Jev usage for the judgement."),
            "not_stored": described("string", "Why no expansion could be judged or kept: nothing is stored unjudged.")
        })),
        "proposed_relations": described("object", "Committed memories on a store with write-relations.json: relations Jev reads as missing from them, as `review_token`, `items` ({`item_id`, `from`, `to`, `rel`, `confidence`, `to_excerpt`}) and `jev`. Nothing is written: declare the ones you confirm with kmp_curate apply, in your own why and evidence."),
        "next_suggested_reads": described("array", "Optional preview reading suggestions. Accepted writes need no routine verification; receipt.action retrieves audit detail on demand."),
        "viewer": output_object(json!({
            "url": described("string", "Loopback, read-only viewer URL carrying this session's capability."),
            "tell_the_user": described("string", "One-time handoff text for the human; it is not another kernel instruction.")
        }))
    }))
}
