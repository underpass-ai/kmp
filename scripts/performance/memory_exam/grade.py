"""Steps 2 and 3: a model answers from what KMP found, and a model judges the answers.

One question per call. The judge never learns which arm or which memory system an
answer came from: the arms are shuffled together. Rows are kept as they arrive.
"""
from concurrent.futures import ThreadPoolExecutor, as_completed
import json
import random

from .search import read


def each(todo, target, ask, workers, name):
    """Run `ask(row)` over `todo` in parallel and append the rows it returns."""
    with open(target, 'a', encoding='utf-8') as out, ThreadPoolExecutor(workers) as pool:
        running = [pool.submit(ask, row) for row in todo]
        try:
            for number, future in enumerate(as_completed(running), 1):
                out.write(json.dumps(future.result()) + '\n')
                out.flush()
                if number % 100 == 0 or number == len(running):
                    print(f'{name} {number}/{len(running)}', flush=True)
        except BaseException:
            pool.shutdown(cancel_futures=True)
            raise


def key(row):
    return row['id'], row['arm']


def answer(found, target, prompts, model, workers, arms=('kmp', 'evidence')):
    done = {key(row) for row in read(target)}

    def ask(row):
        text, usage = model.ask(prompts.ask(row))
        kept = {name: value for name, value in row.items() if name != 'memories'}
        return {**kept, 'reader': model.name, 'answer': prompts.final(text), 'answer_usage': usage}

    each([row for row in read(found) if row['arm'] in arms and key(row) not in done],
         target, ask, workers, 'answer')


def judge(answers, target, prompts, model, workers, rubric):
    done = {key(row) for row in read(target)}
    todo = [row for row in read(answers) if key(row) not in done]
    random.Random(11).shuffle(todo)

    def ask(row):
        text, usage = model.ask(prompts.grade(row, row['answer'], rubric))
        return {**row, 'judge': model.name, 'rubric': rubric, 'verdict': text,
                'right': prompts.right(text, rubric), 'verdict_usage': usage}

    each(todo, target, ask, workers, f'judge ({rubric})')
