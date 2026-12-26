"""The two exams as KMP meets them: memories to store and questions to ask.

The stores are the ones `memory_bench` builds (its adapters load text, order and time,
never the gold). What this adds is every question the published scores count: all 500
of LongMemEval-S and the 1,540 of LoCoMo's categories 1-4, the four LoCoMo questions
with no evidence label included. LongMemEval names the sessions that hold the answer
`answer_...` and its unanswerable questions `..._abs`; both names are masked before
anything reaches KMP.
"""
from dataclasses import dataclass
import hashlib
import json

from ..memory_bench.corpora import locomo, longmemeval
from ..memory_bench.corpora.public_corpus import PublicCorpus, ingest_calls


class ExamError(Exception):
    """The dataset is not the one the published scores use."""


@dataclass(frozen=True)
class Group:
    """One disposable store: what is written to it and the questions asked of it."""
    calls: tuple  # kmp_ingest arguments
    about: str  # the name the store knows
    turns: dict  # ref -> {'at', 'text', 'order'}
    questions: tuple  # rows: id, question, gold, date, type, abstention, evidence refs


def mask(name):
    return 'x' + hashlib.sha256(('kmp-exam:' + name).encode()).hexdigest()[:12]


def longmemeval_groups(path):
    items = longmemeval.load_items(path)
    if len(items) != 500:
        raise ExamError(f'LongMemEval-S has 500 questions, {path} has {len(items)}')
    return [longmemeval_group(item) for item in items]


def longmemeval_group(item):
    hidden = {**item, 'question_id': mask(item['question_id']),
              'haystack_session_ids': [mask(name) for name in item['haystack_session_ids']]}
    about, evidence = longmemeval.item_about(hidden)
    turns = {entry.ref: {'at': entry.occurred_at, 'order': index,
                         'text': f'{entry.metadata["role"]}: {entry.text}'}
             for index, entry in enumerate(about.entries)}
    corpus = PublicCorpus('exam', longmemeval.DATASET, longmemeval.ADAPTER_VERSION,
                          {'question': hidden['question_id']}, (about,), ())
    calls = tuple(arguments for _, arguments in ingest_calls(corpus))
    abstention = longmemeval.is_abstention(item)
    row = {'id': item['question_id'], 'question': item['question'], 'gold': str(item['answer']),
           'date': item['question_date'], 'type': item['question_type'], 'abstention': abstention,
           'evidence': [] if abstention else evidence}
    stored = json.dumps(calls)
    for hint in (item['question_id'], 'has_answer', *item.get('answer_session_ids', ())):
        if hint in stored:
            raise ExamError(f'{item["question_id"]}: the store would hold the hint {hint!r}')
    return Group(calls, about.about, turns, (row,))


def locomo_groups(path, share=40):
    """One store per conversation, repeated for each `share` of its questions so they run in parallel."""
    groups = [group for sample in locomo.load_samples(path) for group in locomo_sample(sample, share)]
    asked = sum(len(group.questions) for group in groups)
    if asked != 1540:
        raise ExamError(f'LoCoMo categories 1-4 have 1540 questions, {path} has {asked}')
    return groups


def locomo_sample(sample, share=40):
    about = locomo.sample_about(sample)
    turns = {entry.ref: {'at': entry.occurred_at, 'order': index, 'text': entry.text}
             for index, entry in enumerate(about.entries)}
    corpus = PublicCorpus('exam', locomo.DATASET, locomo.ADAPTER_VERSION,
                          {'sample': sample['sample_id']}, (about,), ())
    calls = tuple(arguments for _, arguments in ingest_calls(corpus))
    last = locomo.sessions(sample['conversation'])[-1][0]
    rows = []
    for index, qa in enumerate(sample['qa']):
        if qa['category'] == 5:  # left out of every published score
            continue
        evidence, _ = locomo.evidence_refs(about.about, qa.get('evidence'), turns)
        rows.append({'id': f'{sample["sample_id"]}#{index}', 'question': qa['question'],
                     'gold': str(qa['answer']), 'category': qa['category'],
                     'date': sample['conversation'][f'session_{last}_date_time'],
                     'type': locomo.CATEGORIES[qa['category']], 'abstention': False,
                     'evidence': evidence})
    return [Group(calls, about.about, turns, tuple(rows[start:start + share]))
            for start in range(0, len(rows), share)]


GROUPS = {'longmemeval': longmemeval_groups, 'locomo': locomo_groups}
