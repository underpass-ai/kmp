//! MaxScore against the floor (DESIGN L6, P14) is exact: over randomized
//! stores and questions, an ask answered from the index with the candidates
//! below the floor left unread gives the bytes reading the whole about gives,
//! first page and every continuation (kmp2 cursors), with and without the
//! lexical bridge, under both policies, and at a deeper depth.

use std::path::{Path, PathBuf};

use kmp_application::MemoryAnswerPolicy;
use kmp_application::memory::AskMemoryQuery;
use kmp_domain::{DimensionSelection, TemporalSelection};
use kmp_embedded::EmbeddedKernel;
use kmp_proto_mapping::v1beta1::{AskRetrievalContext, LexicalBridge, ask_response_from_result};
use serde_json::{Value, json};

use super::index_limits::IndexLimits;
use super::lexical_sidecar::LexicalSidecar;
use super::upkeep_tests::{ABOUT, call, write};
use crate::serving::lexical_index_mode::LexicalIndexMode;
use crate::{EmbeddedKernelMcpBackend, KernelMcpServer};

const AT: &str = "2026-09-01T10:00:00Z";
const LATER: &str = "2026-09-02T10:00:00Z";

/// Common words reach most memories, rare ones a few: the floor then
/// refuses memories that carry only common words.
const COMMON: [&str; 6] = ["plant", "shift", "crew", "report", "line", "check"];
const RARE: [&str; 14] = [
    "valve",
    "pump",
    "glycol",
    "seal",
    "frost",
    "boiler",
    "turbine",
    "sensor",
    "filter",
    "gasket",
    "compressor",
    "manifold",
    "bearing",
    "coolant",
];
const SPANISH: [&str; 4] = ["válvula", "bomba", "sensor", "junta"];
/// Identifiers the anchored gate reads as anchors.
const ANCHORS: [&str; 3] = ["#101", "#202", "c6.4"];

/// A deterministic generator (SplitMix64), so every run is the same store.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, words: &[&'a str]) -> &'a str {
        words[self.below(words.len())]
    }
}

fn server(path: &Path, mode: LexicalIndexMode) -> KernelMcpServer {
    KernelMcpServer::with_backend(
        EmbeddedKernelMcpBackend::open(path)
            .expect("store")
            .with_lexical_index(mode),
    )
}

fn shipped_bridge() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../distribution/lexical-bridge")
        .join("kmp-lexical-bridge.kmpb")
}

fn packet(key: &str, at: &str, memories: Value) -> Value {
    json!({"about":ABOUT,"actor":"fixture","source_kind":"human","idempotency_key":key,
        "occurred_at":at,"observed_at":at,"labels":{"component":["plant"]},
        "options":{"strict":false},"memories":memories})
}

/// One memory's sentence: common words, sometimes rare ones, repeated now
/// and then (tf above one), Spanish one time in `spanish`.
fn sentence(draw: &mut Draw, index: usize, spanish: usize) -> String {
    let mut words = Vec::new();
    for _ in 0..(2 + draw.below(4)) {
        words.push(draw.pick(&COMMON).to_string());
    }
    for _ in 0..draw.below(3) {
        let word = draw.pick(&RARE);
        words.push(word.to_string());
        if draw.below(4) == 0 {
            words.push(word.to_string());
        }
    }
    if draw.below(spanish) == 0 {
        // Where Spanish is common it comes with its article, so the
        // memory leans in Spanish and the table may translate onto it.
        if spanish <= 2 && draw.below(2) == 0 {
            words.push("de la".to_string());
        }
        words.push(draw.pick(&SPANISH).to_string());
    }
    if draw.below(4) == 0 {
        words.push(draw.pick(&ANCHORS).to_string());
    }
    format!("Entry {index}: {}.", words.join(" "))
}

/// A name of two words, one of `names`.
fn person(index: usize) -> String {
    const GIVEN: [&str; 7] = ["Ada", "Bruno", "Carla", "Dario", "Elsa", "Fabio", "Greta"];
    const FAMILY: [&str; 9] = [
        "Alba", "Bosch", "Conde", "Duarte", "Egea", "Ferrer", "Gallo", "Haro", "Ibarra",
    ];
    format!(
        "{} {}",
        GIVEN[index % GIVEN.len()],
        FAMILY[(index / GIVEN.len()) % FAMILY.len()]
    )
}

/// The sentence of a memory about one of `names` people, who met another:
/// a chain of names the question's words do not follow.
fn named(draw: &mut Draw, sentence: String, names: usize) -> String {
    if names == 0 {
        return sentence;
    }
    let (subject, other) = (person(draw.below(names)), person(draw.below(names)));
    format!("{subject} met {other}. {sentence}")
}

/// A randomized about: memories, supports between them, a replacement and
/// an expiry, written in two batches; one memory in `spanish` says a word
/// in Spanish.
async fn seed(
    server: &KernelMcpServer,
    draw: &mut Draw,
    memories: usize,
    spanish: usize,
    names: usize,
) {
    let first = (0..memories)
        .map(|index| {
            let said = sentence(draw, index, spanish);
            let said = named(draw, said, names);
            let mut memory = json!({"id":format!("m{index}"),"kind":"observation",
                "summary":said,
                "evidence":format!("Log {index}: {}", sentence(draw, index + memories, spanish))});
            if draw.below(15) == 0 {
                memory["valid_from"] = json!(AT);
                memory["valid_until"] = json!("2026-09-01T11:00:00Z");
            }
            memory
        })
        .collect::<Vec<_>>();
    // Written run by run, each under its own label: a stretch the ranker
    // reads a memory among, but for the longest, which are none.
    let mut refs = serde_json::Map::new();
    let mut rest = first.as_slice();
    while !rest.is_empty() {
        let (run, after) = rest.split_at(rest.len().min(1 + draw.below(80)));
        rest = after;
        let name = format!("seed:run-{}", rest.len());
        let mut packet = packet(&name, AT, json!(run));
        packet["labels"]["agentic_process"] = json!([name]);
        let written = write(server, packet).await;
        refs.extend(
            written["local_refs"]
                .as_object()
                .expect("the refs of a run")
                .clone(),
        );
    }
    let later = (0..memories / 10)
        .map(|index| {
            let target = draw.below(memories);
            // A causal `depends_on` hop sorts ahead of the evidence in a
            // page, so its rendering must not move with the depth read.
            let (rel, class) = match draw.below(3) {
                0 => ("supersedes", "evidential"),
                1 => ("depends_on", "causal"),
                _ => ("supports", "evidential"),
            };
            let said = sentence(draw, index + 2 * memories, spanish);
            let said = named(draw, said, names);
            // A relation's words count toward a strict focus (P14's reach):
            // they name words the questions ask for.
            json!({"id":format!("later{index}"),"kind":"decision",
                "summary":said,
                "evidence":format!("Order {index} follows up."),
                "connect_to":[{"ref":refs[&format!("m{target}")],"rel":rel,"class":class,
                    "why":format!("Follow-up {index} of entry {target}: the {} {}.",
                        draw.pick(&COMMON), draw.pick(&RARE)),
                    "evidence":format!("The order names the {}.", draw.pick(&RARE)),
                    "confidence":"high"}]})
        })
        .collect::<Vec<_>>();
    write(server, packet("seed:later", LATER, json!(later))).await;
}

fn question(draw: &mut Draw) -> String {
    let mut words = vec![draw.pick(&COMMON), draw.pick(&RARE)];
    for _ in 0..draw.below(3) {
        words.push(if draw.below(2) == 0 {
            draw.pick(&RARE)
        } else {
            draw.pick(&COMMON)
        });
    }
    if draw.below(5) == 0 {
        words.push(draw.pick(&SPANISH));
    }
    format!("what about the {}?", words.join(" "))
}

fn query(question: &str, policy: MemoryAnswerPolicy, depth: u32) -> AskMemoryQuery {
    AskMemoryQuery {
        about: ABOUT.to_string(),
        question: question.to_string(),
        asked_as: None,
        answer_policy: policy,
        dimensions: DimensionSelection::default(),
        token_budget: 2400,
        depth,
        max_tier: None,
        max_entries: None,
        temporal: TemporalSelection::Frontier,
    }
}

/// Every randomized question answered from the index, with MaxScore and
/// top-k, gives the response reading the whole about gives at the same
/// depth, field for field; the floor left candidates unread, and top-k read
/// fewer than the floor left.
async fn assert_pruned_asks_equal_the_about(
    seed_value: u64,
    memories: usize,
    spanish: usize,
    names: usize,
    bridge: LexicalBridge,
) -> (usize, usize, usize, usize) {
    let mut draw = Draw(seed_value);
    let directory = tempfile::tempdir().expect("store");
    seed(
        &server(directory.path(), LexicalIndexMode::Off),
        &mut draw,
        memories,
        spanish,
        names,
    )
    .await;
    let kernel = EmbeddedKernel::open(directory.path()).expect("kernel");
    let limits = IndexLimits {
        max_candidate_share_percent: 100,
        ..IndexLimits::DEFAULT.every_about()
    };
    let sidecar =
        LexicalSidecar::open(directory.path(), LexicalIndexMode::On, limits).with_maxscore(true);
    let service = kernel.service();
    let (mut asks, mut pruned, mut lazy, mut led, mut walked) = (0, 0, 0, 0, 0);
    for round in 0..10 {
        // The last two ask of words no memory holds together: nothing
        // answers, and the nearest stand in.
        let question = if round < 8 {
            question(&mut draw)
        } else {
            format!("what about the {}?", RARE.join(" "))
        };
        // Every other question names an anchor the gate requires, and one
        // in four leans in no language (no function word: the table then
        // vouches for no focus concept).
        let question = if round % 4 == 2 {
            question
                .trim_start_matches("what about the ")
                .trim_end_matches('?')
                .to_string()
        } else {
            question
        };
        let question = if round % 2 == 1 {
            format!(
                "{} in {}?",
                question.trim_end_matches('?'),
                draw.pick(&ANCHORS)
            )
        } else {
            question
        };
        let question = if names > 0 {
            format!(
                "{} for {}?",
                question.trim_end_matches('?'),
                person(draw.below(names))
            )
        } else {
            question
        };
        for (policy, depth, tail) in [
            (MemoryAnswerPolicy::EvidenceOrUnknown, 2, 0),
            (MemoryAnswerPolicy::BestEffort, 2, 0),
            (MemoryAnswerPolicy::BestEffort, 2, 70),
            (MemoryAnswerPolicy::EvidenceOrUnknown, 3, 5),
        ] {
            let query = query(&question, policy, depth);
            let answer = |read: &super::indexed_read::IndexedRead| {
                ask_response_from_result(
                    &question,
                    None,
                    policy,
                    None,
                    AskRetrievalContext::from(read.result.clone())
                        .with_default_gate()
                        .with_rank_depth(tail)
                        .with_indexed(read.indexed.clone()),
                    &bridge,
                    &TemporalSelection::Frontier,
                )
                .map_err(|status| status.message().to_string())
            };
            let gated = policy != MemoryAnswerPolicy::BestEffort;
            let followed = sidecar.catch_up(kernel.store(), Some(ABOUT)).await;
            let Ok((read, indexed)) = sidecar
                .indexed_read(
                    kernel.store(),
                    &service,
                    &query,
                    followed.as_ref(),
                    &bridge,
                    depth > 2,
                    Some((policy, gated)),
                    tail,
                    &answer,
                )
                .await
                .expect("the index reads")
            else {
                continue;
            };
            asks += 1;
            pruned += usize::from(read.planned < read.reached);
            lazy += usize::from(read.candidates < read.planned);
            led += usize::from(indexed.proof.iter().flat_map(|proof| &proof.evidence).any(
                |item| item.metadata.get("reached_by").map(String::as_str) == Some("nearest"),
            ));
            let whole = service
                .ask_on_demand(query, kmp_application::RenderDemand::Skip)
                .await
                .expect("ask");
            let about = ask_response_from_result(
                &question,
                None,
                policy,
                None,
                AskRetrievalContext::from(whole)
                    .with_default_gate()
                    .with_rank_depth(tail),
                &bridge,
                &TemporalSelection::Frontier,
            )
            .expect("about answer");
            let by_name = |key: &str| {
                about.proof.as_ref().is_some_and(|proof| {
                    proof
                        .evidence
                        .iter()
                        .any(|item| item.metadata.get(key).map(String::as_str) == Some("name"))
                })
            };
            walked += usize::from(by_name("reached_by") || by_name("raised_by"));
            assert_eq!(
                indexed, about,
                "{question} ({policy:?}, depth {depth}, tail {tail})"
            );
        }
    }
    assert!(asks >= 16, "{asks} asks answered from the index");
    (pruned, lazy, led, walked)
}

/// Names lead an ask past the candidates its postings reached; the index
/// then reads them too and answers as the whole about does.
#[tokio::test]
async fn an_ask_that_follows_names_answers_as_the_whole_about() {
    for (seed, memories, names) in [(23, 90, 30), (29, 260, 60)] {
        let (_, _, _, walked) =
            assert_pruned_asks_equal_the_about(seed, memories, 6, names, LexicalBridge::none())
                .await;
        assert!(walked > 0, "no ask followed a name (seed {seed})");
    }
}

#[tokio::test]
async fn maxscore_and_top_k_answer_as_the_whole_about_on_randomized_stores() {
    let (mut pruned, mut lazy, mut led) = (0, 0, 0);
    for (seed, memories) in [(7, 90), (11, 260)] {
        let (p, l, near, _) =
            assert_pruned_asks_equal_the_about(seed, memories, 6, 0, LexicalBridge::none()).await;
        pruned += p;
        lazy += l;
        led += near;
    }
    let bytes = std::fs::read(shipped_bridge()).expect("the shipped table is committed");
    let bridge = LexicalBridge::from_owned_bytes(bytes).expect("table");
    let (p, l, near, _) = assert_pruned_asks_equal_the_about(13, 90, 6, 0, bridge.clone()).await;
    // Many carriers of a bridged word, more than top-k reads at first for
    // the bridged rescue: half the memories say a word in Spanish, some of
    // them replaced or expired, with ties in their scores.
    let (bp, bl, bnear, _) = assert_pruned_asks_equal_the_about(19, 260, 2, 0, bridge).await;
    assert!(pruned + p + bp > 0, "the floor left nothing unread");
    assert!(led + near + bnear > 0, "no question was left to its leads");
    assert!(lazy + l > 0, "top-k never read fewer than the floor left");
    assert!(
        bl > 0,
        "with many bridged carriers top-k read every candidate"
    );
}

/// The MCP bytes after the continuation handle, which names a read.
fn settled(value: &Value) -> String {
    let text = value.to_string();
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("read_") {
        out.push_str(&rest[..at + 5]);
        rest = &rest[at + 5..];
        let hex = rest.chars().take_while(char::is_ascii_hexdigit).count();
        if hex == 32 {
            out.push('X');
            rest = &rest[hex..];
        }
    }
    out.push_str(rest);
    out
}

/// The evidence ids of a page, in order.
fn evidence_ids(page: &Value) -> Vec<String> {
    page.pointer("/proof/evidence")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item["id"].as_str().map(str::to_string))
        .collect()
}

/// Lazy kmp2 pages (P14): each page is the whole about's page byte for byte,
/// and the pages of one ask, concatenated, are the exhaustive ranking in
/// order (a reading that carries it whole, as the entries cap does).
#[tokio::test]
async fn lazy_pages_concatenate_to_the_exhaustive_ranking() {
    let mut draw = Draw(17);
    let directory = tempfile::tempdir().expect("store");
    std::fs::write(
        directory.path().join("lexical-index.json"),
        r#"{"min_about_entries":0,"max_candidate_share_percent":100}"#,
    )
    .expect("index limits");
    let off = server(directory.path(), LexicalIndexMode::Off);
    seed(&off, &mut draw, 260, 6, 0).await;
    let on = server(directory.path(), LexicalIndexMode::On);
    let (mut pages, mut deep) = (0, 0);
    for _ in 0..4 {
        let question = question(&mut draw);
        let base = json!({"about":ABOUT,"question":question,
            "answer_policy":"best_effort","budget":{"max_bytes":24_000,"detail":"full"}});
        let whole = call(
            &off,
            "kmp_ask",
            json!({"about":ABOUT,"question":question,"answer_policy":"best_effort",
                "budget":{"max_bytes":50_000_000,"detail":"full","max_entries":100_000}}),
        )
        .await;
        let mut arguments = base.clone();
        let mut concatenated = Vec::new();
        for _ in 0..200 {
            let with_index = call(&on, "kmp_ask", arguments.clone()).await;
            let without = call(&off, "kmp_ask", arguments.clone()).await;
            assert_eq!(settled(&with_index), settled(&without), "{arguments}");
            concatenated.extend(evidence_ids(&with_index));
            pages += 1;
            let Some(cursor) = with_index
                .pointer("/projection/page/next_cursor")
                .and_then(Value::as_str)
            else {
                break;
            };
            assert!(cursor.starts_with("kmp2:"), "{cursor}");
            assert_ne!(
                with_index["projection"]["page"]["returned"], 0,
                "a page advances"
            );
            deep += usize::from(concatenated.len() > 64);
            arguments = base.clone();
            arguments["page"] = json!({"cursor": cursor});
        }
        let expected = evidence_ids(&whole);
        let first = concatenated
            .iter()
            .zip(&expected)
            .position(|(left, right)| left != right);
        assert_eq!(
            concatenated,
            expected,
            "{question}: {} paged, {} whole, first difference at {first:?}",
            concatenated.len(),
            expected.len()
        );
    }
    assert!(pages > 4, "the asks paged ({pages} pages)");
    assert!(deep > 0, "no ask paged past its head");
}
