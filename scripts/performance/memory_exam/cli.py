"""LongMemEval-S and LoCoMo with your own model. Run from the repository root:

  E='uv run --no-project --with tiktoken==0.14.0 python -m scripts.performance.memory_exam'

  $E fetch  --exam longmemeval --out DIR
  $E run    --exam longmemeval --out DIR --kmp target/release/kmp-mcp \\
            --reader MODEL --reader-url http://127.0.0.1:8000/v1 \\
            --judge MODEL --judge-url http://127.0.0.1:8001/v1

`run` is `search`, `answer`, `judge` and `score` one after the other; each also runs
alone. Every step keeps its rows as they arrive, so the same command goes on where a
stopped run was. LoCoMo is CC BY-NC: DIR must be outside this repository.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from ..memory_bench.corpora import fetch as datasets
from ..memory_bench.domain.jsonl import REPO_ROOT, guard_private_path
from . import grade, prompts, score, search
from .model import Model

DATASETS = {'longmemeval': 'longmemeval-s', 'locomo': 'locomo'}
PROMPTS = {'longmemeval': prompts.LongMemEvalPrompts, 'locomo': prompts.LoCoMoPrompts}
BRIDGE = REPO_ROOT / 'distribution/lexical-bridge/kmp-lexical-bridge.kmpb'
STEPS = ('fetch', 'search', 'answer', 'judge', 'score', 'run')


def parser():
    top = argparse.ArgumentParser(prog='memory_exam', description=__doc__,
                                  formatter_class=argparse.RawDescriptionHelpFormatter)
    top.add_argument('step', choices=STEPS)
    top.add_argument('--exam', choices=sorted(DATASETS), required=True)
    top.add_argument('--out', type=Path, required=True, help='where questions, answers and scores go')
    top.add_argument('--kmp', type=Path, default=REPO_ROOT / 'target/release/kmp-mcp')
    top.add_argument('--lexical-bridge', type=Path, default=BRIDGE, help='the table `kmp-mcp setup` installs')
    top.add_argument('--semantic-endpoint', help='the optional local encoder, scripts/semantic/server.py')
    top.add_argument('--semantic-revision', help='the --model-revision that encoder was started with')
    top.add_argument('--budget', type=int, default=7000, help='tokens of memories a question')
    top.add_argument('--processes', type=int, default=min(6, os.cpu_count() or 1))
    top.add_argument('--scratch', help='where the disposable stores go; a memory disk is faster')
    top.add_argument('--limit', type=int, help='only the first N stores, to try it out')
    top.add_argument('--no-ceiling', action='store_true', help='skip the reader with the right passages in hand')
    for role in ('reader', 'judge'):
        top.add_argument(f'--{role}', help='model name, as the server knows it')
        top.add_argument(f'--{role}-url', help='OpenAI-compatible base URL; several copies, comma-separated')
        top.add_argument(f'--{role}-key-env', help='environment variable that holds its key, if it has one')
        top.add_argument(f'--{role}-extra', type=json.loads, default={}, help='JSON added to every request')
    top.add_argument('--max-tokens', type=int, default=12000, help='reasoning included')
    top.add_argument('--workers', type=int, default=8, help='questions in flight')
    return top


def model(options, role):
    name, url = getattr(options, role), getattr(options, f'{role}_url')
    if not name or not url:
        raise SystemExit(f'--{role} and --{role}-url are needed for this step')
    variable = getattr(options, f'{role}_key_env')
    if variable and variable not in os.environ:
        raise SystemExit(f'--{role}-key-env: {variable} is not set')
    return Model(name, tuple(url.split(',')), os.environ[variable] if variable else '',
                 options.max_tokens, getattr(options, f'{role}_extra'))


def file_name(name):
    return re.sub(r'[^A-Za-z0-9._-]+', '-', name)


def semantic(options):
    if bool(options.semantic_endpoint) != bool(options.semantic_revision):
        raise SystemExit('--semantic-endpoint and --semantic-revision go together')
    return {'endpoint': options.semantic_endpoint,
            'model_revision': options.semantic_revision} if options.semantic_endpoint else None


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def pin_search(options, path):
    """What the search ran with. A second search into the same rows must be the same search."""
    commit = subprocess.run(['git', '-C', str(REPO_ROOT), 'rev-parse', 'HEAD'],
                            capture_output=True, text=True).stdout.strip()
    said = {'exam': options.exam, 'kmp_sha256': sha256(options.kmp), 'budget': options.budget,
            'lexical_bridge_sha256': sha256(options.lexical_bridge),
            'encoder': options.semantic_revision}
    if path.is_file():
        before = json.loads(path.read_text(encoding='utf-8'))
        changed = [name for name, value in said.items() if before.get(name) != value]
        if changed:
            raise SystemExit(f'{path.parent} holds a search with another {", ".join(changed)}: use another --out')
        return
    path.write_text(json.dumps({**said, 'commit': commit}, indent=1) + '\n', encoding='utf-8')


def main(argv=None):
    options = parser().parse_args(argv)
    if options.exam == 'locomo':
        guard_private_path(options.out.expanduser())
    out = options.out.expanduser().resolve() / options.exam
    out.mkdir(parents=True, exist_ok=True)
    steps = STEPS[:-1] if options.step == 'run' else (options.step,)
    entry = datasets.load_lock()[DATASETS[options.exam]]
    data, found = out / 'dataset', out / 'found.jsonl'
    if 'fetch' in steps:
        datasets.fetch(entry, data)
        prompts.fetch(out / 'prompts')
    if 'search' in steps:
        datasets.fetch(entry, data, download=False)
        options.kmp = options.kmp.resolve()
        pin_search(options, out / 'search.json')
        search.search(options.exam, data / entry.files[0].name, found, binary=options.kmp,
                      bridge=options.lexical_bridge.resolve(), semantic=semantic(options),
                      budget=options.budget, processes=options.processes, limit=options.limit,
                      scratch=options.scratch)
    if not {'answer', 'judge', 'score'} & set(steps):
        return 0
    wording = PROMPTS[options.exam](out / 'prompts')
    reader = file_name(options.reader or '') or sys.exit('--reader is needed for this step')
    answers = out / f'answers.{reader}.jsonl'
    if 'answer' in steps:
        arms = ('kmp',) if options.no_ceiling else ('kmp', 'evidence')
        grade.answer(found, answers, wording, model(options, 'reader'), options.workers, arms)
    if not {'judge', 'score'} & set(steps):
        return 0
    judge_name = file_name(options.judge or '') or sys.exit('--judge is needed for this step')
    for rubric in wording.rubrics:
        judged = out / f'judged.{reader}.{judge_name}.{rubric}.jsonl'
        if 'judge' in steps:
            grade.judge(answers, judged, wording, model(options, 'judge'), options.workers, rubric)
        if 'score' in steps:
            rows = search.read(judged)
            if not rows:
                raise SystemExit(f'{judged} has no judged answers')
            report = score.score(options.exam, rows)
            text = score.table(options.exam, report, options.reader, options.judge, rubric)
            stem = out / f'score.{reader}.{judge_name}.{rubric}'
            Path(f'{stem}.json').write_text(json.dumps(report, indent=1) + '\n', encoding='utf-8')
            Path(f'{stem}.md').write_text(text, encoding='utf-8')
            print(text)
    return 0
