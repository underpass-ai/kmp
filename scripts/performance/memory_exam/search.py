"""Step 1: KMP finds. Nothing but KMP runs here, and no model writes a memory.

Each question is asked once with `best_effort`, and its pages are followed until the
memories read fill the token budget. The passages keep KMP's order; `evidence` rows
hold the passages the benchmark marks as the answer, which is the ceiling: what the
same reader scores when nothing is missing.
"""
from concurrent.futures import ProcessPoolExecutor, as_completed
import json
from pathlib import Path
import tempfile

from .exams import GROUPS
from .kmp import Kmp

PAGES = 12
FAULTS = ('semantic retrieval unavailable', 'semantic retrieval disabled')
TRIES = 8


def rendered(memory):
    return f'[{memory["at"][:16]}] {memory["text"]}'


def counter():
    import tiktoken  # tiktoken==0.14.0; only this step needs it
    encoding = tiktoken.get_encoding('cl100k_base')
    return lambda text: len(encoding.encode(text, disallowed_special=()))


def collect(kmp, group, question, budget, size):
    """(refs in KMP's order, tokens, whether the encoder failed)."""
    asked = {'about': group.about, 'question': question, 'answer_policy': 'best_effort',
             'budget': {'detail': 'full', 'max_bytes': 60000}}
    refs, used, failed = [], 0, False
    answer = kmp.tool('kmp_ask', asked)
    for page in range(PAGES):
        failed |= any(fault in str(warning) for warning in answer.get('warnings') or ()
                      for fault in FAULTS)
        for item in (answer.get('proof') or {}).get('evidence') or ():
            ref = (item.get('supports') or [item['id']])[0]
            if ref in group.turns and ref not in refs:
                tokens = size(rendered(group.turns[ref]))
                if used + tokens <= budget:
                    refs.append(ref)
                    used += tokens
        cursor = ((answer.get('projection') or {}).get('page') or {}).get('next_cursor')
        if not room_left(cursor, used, budget) or page == PAGES - 1:
            break
        answer = kmp.tool('kmp_ask', {**asked, 'page': {'cursor': cursor}})
    return refs, used, failed


def room_left(cursor, used, budget):
    return bool(cursor) and used < budget * .98


def rows_of(group, question, refs, tokens):
    base = {key: value for key, value in question.items() if key != 'evidence'}
    evidence = question['evidence']
    found = [group.turns[ref] for ref in refs]
    yield {**base, 'arm': 'kmp', 'memories': found, 'tokens': tokens,
           'complete': set(evidence) <= set(refs) if evidence else None}
    yield {**base, 'arm': 'evidence', 'memories': [group.turns[ref] for ref in evidence],
           'tokens': None, 'complete': True if evidence else None}


def search_group(group, binary, bridge, semantic, budget, scratch):
    size, rows = counter(), []
    with tempfile.TemporaryDirectory(dir=scratch, prefix='kmp-exam-') as root:
        if semantic:
            data = Path(root) / 'memory'
            data.mkdir()
            (data / 'semantic-retrieval.json').write_text(json.dumps(semantic), encoding='utf-8')
        kmp = Kmp(binary, root, bridge)
        try:
            for arguments in group.calls:
                kmp.tool('kmp_ingest', arguments)
            for question in group.questions:
                for _ in range(TRIES):
                    refs, tokens, failed = collect(kmp, group, question['question'], budget, size)
                    if not failed:
                        break
                    kmp.__exit__()  # the encoder did not answer in time: same store, new process
                    kmp = Kmp(binary, root, bridge)
                else:
                    raise RuntimeError(f'{question["id"]}: the encoder does not answer')
                rows += rows_of(group, question, refs, tokens)
        finally:
            kmp.__exit__()
    return rows


def search(exam, dataset, target, *, binary, bridge, semantic, budget, processes, limit=None, scratch=None):
    """Append the rows of every group not yet in `target`; a stopped run goes on where it was."""
    target = Path(target)
    done = {row['id'] for row in read(target)}
    groups = [group for group in GROUPS[exam](dataset)
              if not all(question['id'] in done for question in group.questions)]
    if limit:
        groups = groups[:limit]
    with ProcessPoolExecutor(processes) as pool, open(target, 'a', encoding='utf-8') as out:
        running = [pool.submit(search_group, group, binary, bridge, semantic, budget, scratch)
                   for group in groups]
        for number, future in enumerate(as_completed(running), 1):
            out.write(''.join(json.dumps(row) + '\n' for row in future.result() if row['id'] not in done))
            out.flush()
            if number % 25 == 0 or number == len(running):
                print(f'search {number}/{len(running)}', flush=True)


def read(path):
    path = Path(path)
    if not path.is_file():
        return []
    with open(path, encoding='utf-8') as handle:
        return [json.loads(line) for line in handle]
