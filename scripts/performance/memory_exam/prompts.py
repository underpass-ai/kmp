"""The wording of the reader and the judge, taken from the benchmarks' own files.

LongMemEval publishes both (reader: the "step by step" prompt of `run_generation.py`;
judge: `get_anscheck_prompt` of `evaluate_qa.py`). LoCoMo publishes no judge, so its
score uses the prompts memory vendors compare themselves with, Mem0's
`memory-benchmarks`. That judge is lenient by design (one right item of a list is
enough, dates may be 14 days off), so `strict` judges the same answers a second time
with LongMemEval's wording, which wants the whole answer.
"""
import ast
import hashlib
import json
from pathlib import Path
import re
import urllib.request

LOCK = Path(__file__).with_name('prompts.lock.json')
VERDICT = re.compile(r'"label"\s*:\s*"\s*(CORRECT|WRONG)\s*"', re.IGNORECASE)


class PromptError(Exception):
    """A prompt file is missing or is not the pinned one."""


def locked():
    return json.loads(LOCK.read_text(encoding='utf-8'))['files']


def fetch(directory, opener=urllib.request.urlopen):
    """Download what is missing into `directory`; every file must match the lock."""
    directory = Path(directory)
    directory.mkdir(parents=True, exist_ok=True)
    for name, entry in locked().items():
        path = directory / f'{name}.py.txt'
        if not path.is_file():
            with opener(entry['url'], timeout=60) as response:
                path.write_bytes(response.read())
        source(directory, name)


def source(directory, name):
    path = Path(directory) / f'{name}.py.txt'
    if not path.is_file():
        raise PromptError(f'{path} is missing: run `fetch` first')
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != locked()[name]['sha256']:
        raise PromptError(f'{path} is not the pinned file: delete it and run `fetch` again')
    return data.decode('utf-8')


def longmemeval_reader(text):
    """The one template that asks for reasoning over raw history, without extracted facts."""
    found = {node.value for node in ast.walk(ast.parse(text))
             if isinstance(node, ast.Constant) and isinstance(node.value, str)
             and node.value.startswith('I will give you several history chats')
             and 'step by step' in node.value and 'user facts' not in node.value}
    if len(found) != 1:
        raise PromptError(f'expected one reader template, found {len(found)}')
    return found.pop()


def longmemeval_judge(text):
    """Only the prompt function is run: the file itself imports a paid client."""
    wanted = [node for node in ast.parse(text).body
              if isinstance(node, ast.FunctionDef) and node.name == 'get_anscheck_prompt']
    if len(wanted) != 1:
        raise PromptError('get_anscheck_prompt not found')
    scope = {}
    exec(compile(ast.Module(wanted, []), 'evaluate_qa', 'exec'), scope)
    return scope['get_anscheck_prompt']


class LongMemEvalPrompts:
    """Reader and judge exactly as LongMemEval words them."""
    rubrics = ('official',)

    def __init__(self, directory):
        self.reader = longmemeval_reader(source(directory, 'longmemeval-reader'))
        self.judge = longmemeval_judge(source(directory, 'longmemeval-judge'))

    def ask(self, row):
        history = '\n'.join(f'[{m["at"][:16]}] {m["text"]}' for m in by_time(row['memories']))
        return [user(self.reader.format(history, row['date'], row['question']))]

    @staticmethod
    def final(text):
        return text.strip()

    def grade(self, row, answer, rubric='official'):
        return [user(self.judge(row['type'], row['question'], row['gold'], answer,
                                abstention=row['abstention']))]

    @staticmethod
    def right(text, rubric='official'):
        return 'yes' in text.lower()  # evaluate_qa.py reads the verdict this way


class LoCoMoPrompts:
    """Mem0's reader and judge, plus LongMemEval's wording as the strict second opinion."""
    rubrics = ('mem0', 'strict')

    def __init__(self, directory):
        self.mem0 = {}
        exec(compile(source(directory, 'locomo-mem0'), 'locomo_prompts', 'exec'), self.mem0)
        self.strict = longmemeval_judge(source(directory, 'longmemeval-judge'))

    def ask(self, row):
        found = [{'memory': m['text'], 'created_at': m['at']} for m in row['memories']]
        return [user(self.mem0['get_answer_generation_prompt'](
            row['question'], found, reference_date=row['date']))]

    @staticmethod
    def final(text):
        return text.rsplit('ANSWER:', 1)[-1].strip()  # as benchmarks/locomo/run.py does

    def grade(self, row, answer, rubric='mem0'):
        if rubric == 'strict':
            kind = 'temporal-reasoning' if row['type'] == 'temporal' else 'multi-session'
            return [user(self.strict(kind, row['question'], row['gold'], answer))]
        gold = self.mem0['preprocess_answer'](row['category'], row['gold'])
        return [{'role': 'system', 'content': self.mem0['JUDGE_SYSTEM_PROMPT']},
                user(self.mem0['get_judge_prompt'](row['category'], row['question'], gold, answer))]

    @staticmethod
    def right(text, rubric='mem0'):
        if rubric == 'strict':
            return 'yes' in text.lower()
        labels = VERDICT.findall(text)
        return bool(labels) and labels[-1].upper() == 'CORRECT'


def user(content):
    return {'role': 'user', 'content': content}


def by_time(memories):
    return sorted(memories, key=lambda memory: memory['order'])
