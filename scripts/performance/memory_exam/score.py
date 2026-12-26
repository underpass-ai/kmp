"""Step 4: the score, by question type and by whether KMP had found everything."""
import random

QUESTIONS = {'longmemeval': 500, 'locomo': 1540}
DRAWS = 2000


def rate(rows):
    right = sum(row['right'] for row in rows)
    return {'right': right, 'of': len(rows), 'percent': round(100 * right / len(rows), 1)}


def interval(rows):
    """95% bootstrap interval over questions, in percent."""
    marks, draw = [row['right'] for row in rows], random.Random(1)
    rates = sorted(sum(draw.choices(marks, k=len(marks))) / len(marks) for _ in range(DRAWS))
    return [round(100 * rates[int(DRAWS * .025)], 1), round(100 * rates[int(DRAWS * .975) - 1], 1)]


def score(exam, rows):
    """{arm: total, interval, groups, and everything that would make the total wrong}."""
    report = {}
    for arm in sorted({row['arm'] for row in rows}, reverse=True):
        mine = [row for row in rows if row['arm'] == arm]
        groups = {}
        for row in mine:
            groups.setdefault(row['type'], []).append(row)
            state = 'unanswerable' if row['abstention'] else {
                True: 'all evidence found', False: 'evidence missing', None: 'no evidence label'}[row['complete']]
            groups.setdefault(state, []).append(row)
        tokens = [row['tokens'] for row in mine if row['tokens'] is not None]
        report[arm] = {**rate(mine), 'interval95': interval(mine),
                       'complete_run': len(mine) == QUESTIONS[exam],
                       'tokens_mean': round(sum(tokens) / len(tokens)) if tokens else None,
                       'answers_cut_off': sum(row['answer_usage']['finish'] == 'length' for row in mine),
                       'empty_answers': sum(not row['answer'] for row in mine),
                       'groups': {name: rate(members) for name, members in sorted(groups.items())}}
    return report


def table(exam, report, reader, judge, rubric):
    lines = [f'# {exam}: read by {reader}, judged by {judge} ({rubric})', '',
             '| | ' + ' | '.join(report) + ' |', '|---|' + '---|' * len(report)]
    cell = lambda part: f'{part["percent"]} ({part["right"]}/{part["of"]})' if part else ''
    lines.append('| **total** | ' + ' | '.join(f'**{cell(arm)}**' for arm in report.values()) + ' |')
    for label, field in (('95% interval', 'interval95'), ('tokens a question', 'tokens_mean'),
                         ('answers cut off', 'answers_cut_off'), ('empty answers', 'empty_answers')):
        lines.append(f'| {label} | ' + ' | '.join(str(arm[field]) for arm in report.values()) + ' |')
    for name in sorted({name for arm in report.values() for name in arm['groups']}):
        lines.append(f'| {name} | ' + ' | '.join(cell(arm['groups'].get(name)) for arm in report.values()) + ' |')
    if not all(arm['complete_run'] for arm in report.values()):
        lines += ['', f'INCOMPLETE: the published scores count {QUESTIONS[exam]} questions.']
    return '\n'.join(lines) + '\n'
