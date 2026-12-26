"""No network, no model and no kmp-mcp: a stand-in server answers over loopback and stdio."""
import contextlib
import io
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sys
import tempfile
import threading
import unittest
from unittest import mock

from scripts.performance.memory_exam import cli, exams, grade, prompts, score, search
from scripts.performance.memory_exam.kmp import Kmp, KmpError
from scripts.performance.memory_exam.model import Model, ModelError

READER = "T = 'I will give you several history chats {} {} {} step by step'\n" \
         "U = 'I will give you several history chats and user facts {} step by step'\n"
JUDGE = 'import openai\ndef get_anscheck_prompt(task, question, answer, response, abstention=False):\n' \
        "    return f'{task}|{question}|{answer}|{response}|{abstention}'\n"
MEM0 = "JUDGE_SYSTEM_PROMPT = 'judge'\n" \
       'def get_answer_generation_prompt(question, search_results, reference_date=None):\n' \
       "    return '\\n'.join(m['created_at'] + m['memory'] for m in search_results) + question + reference_date\n" \
       "def preprocess_answer(category, answer): return answer.split(';')[0] if category == 3 else answer\n" \
       "def get_judge_prompt(category, question, answer, response): return f'{question}|{answer}|{response}'\n"

KMP_STAND_IN = '''#!%s
import json, sys
for line in sys.stdin:
    message = json.loads(line)
    if 'id' not in message: continue
    if message['method'] == 'initialize': result = {}
    else:
        name, a = message['params']['name'], message['params']['arguments']
        if name == 'boom': result = {'isError': True}
        elif name == 'kmp_ingest':
            refs = [e['id'] for e in a['memory']['entries']]; result = {'structuredContent': {}}
        else:
            second = 'page' in a
            result = {'structuredContent': {'warnings': [], 'proof': {'evidence': [{'id': refs[-1 if second else 0]}]},
                      'projection': {'page': {'next_cursor': None if second else 'c'}}}}
    print(json.dumps({'jsonrpc': '2.0', 'id': message['id'], 'result': result}), flush=True)
''' % sys.executable


def lme_item(identifier='q1', kind='multi-session'):
    return {'question_id': identifier, 'question': 'where?', 'answer': 'Paris', 'question_date': '2023/05/30',
            'question_type': kind, 'haystack_session_ids': ['noise_1', 'answer_9'],
            'haystack_dates': ['2023/05/21 (Sun) 10:00', '2023/05/20 (Sat) 02:21'],
            'answer_session_ids': ['answer_9'],
            'haystack_sessions': [[{'role': 'user', 'content': 'hello'}],
                                  [{'role': 'user', 'content': 'I moved to Paris', 'has_answer': True}]]}


def locomo_item():
    return {'sample_id': 'conv-1', 'conversation': {
        'session_1_date_time': '1:56 pm on 8 May, 2023', 'session_2_date_time': '1:14 pm on 25 May, 2023',
        'session_1': [{'speaker': 'Ann', 'dia_id': 'D1:1', 'text': 'I run'}],
        'session_2': [{'speaker': 'Bob', 'dia_id': 'D2:1', 'text': 'I swim'}]},
        'qa': [{'question': 'a?', 'answer': 'run', 'category': 4, 'evidence': ['D1:1']},
               {'question': 'b?', 'answer': 'x; y', 'category': 3, 'evidence': []},
               {'question': 'c?', 'answer': 'no', 'category': 5, 'evidence': ['D2:1']}]}


class Loopback(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        self.server.seen.append((asked, self.headers.get('Authorization')))
        code, text = self.server.replies.pop(0) if self.server.replies else (200, 'yes')
        self.send_response(code)
        self.end_headers()
        self.wfile.write(json.dumps({'choices': [{'message': {'content': text}, 'finish_reason': 'stop'}],
                                     'usage': {'prompt_tokens': 3, 'completion_tokens': 1}}).encode())


class ExamCase(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.dir = Path(held.name)

    def serve(self, *replies):
        server = ThreadingHTTPServer(('127.0.0.1', 0), Loopback)
        server.replies, server.seen = list(replies), []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return server, f'http://127.0.0.1:{server.server_port}/v1'

    def pinned(self):
        """Prompt files of the test's own, with a lock that pins them."""
        import hashlib
        files = {'longmemeval-reader': READER, 'longmemeval-judge': JUDGE, 'locomo-mem0': MEM0}
        folder = self.dir / 'prompts'
        folder.mkdir(exist_ok=True)
        for name, text in files.items():
            (folder / f'{name}.py.txt').write_text(text, encoding='utf-8')
        lock = {name: {'url': 'none', 'sha256': hashlib.sha256(text.encode()).hexdigest()}
                for name, text in files.items()}
        patch = mock.patch.object(prompts, 'locked', lambda: lock)
        patch.start()
        self.addCleanup(patch.stop)
        return folder

    def stand_in(self):
        binary = self.dir / 'kmp-stand-in'
        binary.write_text(KMP_STAND_IN, encoding='utf-8')
        binary.chmod(0o755)
        return binary


class ExamsTest(ExamCase):
    def test_longmemeval_hides_every_hint_from_the_store(self):
        group = exams.longmemeval_group(lme_item('gpt4_7_abs'))
        stored = json.dumps(group.calls)
        for hint in ('answer_9', 'has_answer', 'gpt4_7', '_abs', 'noise_1'):
            self.assertNotIn(hint, stored)
        self.assertTrue(group.questions[0]['abstention'])
        self.assertEqual(group.questions[0]['evidence'], [])

    def test_longmemeval_keeps_the_answering_turn_as_evidence(self):
        group = exams.longmemeval_group(lme_item())
        evidence, = group.questions[0]['evidence']
        self.assertEqual(group.turns[evidence]['text'], 'user: I moved to Paris')
        self.assertEqual(group.turns[evidence]['order'], 0)  # sessions load in date order

    def test_locomo_asks_categories_1_to_4_even_without_an_evidence_label(self):
        group, = exams.locomo_sample(locomo_item())
        self.assertEqual([row['id'] for row in group.questions], ['conv-1#0', 'conv-1#1'])
        self.assertEqual(group.questions[1]['evidence'], [])
        self.assertEqual(group.questions[0]['date'], '1:14 pm on 25 May, 2023')

    def test_a_partial_dataset_is_refused(self):
        path = self.dir / 'd.json'
        for load, item in ((exams.longmemeval_groups, lme_item()), (exams.locomo_groups, locomo_item())):
            path.write_text(json.dumps([item]), encoding='utf-8')
            with self.assertRaises(exams.ExamError):
                load(path)


class PromptsTest(ExamCase):
    def test_the_lock_pins_a_commit_and_a_digest(self):
        for entry in prompts.locked().values():
            self.assertRegex(entry['url'], r'/[0-9a-f]{40}/')
            self.assertRegex(entry['sha256'], r'^[0-9a-f]{64}$')

    def test_an_altered_file_is_refused(self):
        folder = self.pinned()
        (folder / 'locomo-mem0.py.txt').write_text('x = 1', encoding='utf-8')
        with self.assertRaises(prompts.PromptError):
            prompts.LoCoMoPrompts(folder)

    def test_longmemeval_reads_memories_in_time_order(self):
        wording = prompts.LongMemEvalPrompts(self.pinned())
        row = {'question': 'q', 'date': 'd', 'memories': [
            {'at': '2023-05-02T10:00:00Z', 'text': 'late', 'order': 1},
            {'at': '2023-05-01T10:00:00Z', 'text': 'early', 'order': 0}]}
        said = wording.ask(row)[0]['content']
        self.assertLess(said.index('early'), said.index('late'))
        self.assertTrue(wording.right('Yes.'))
        self.assertFalse(wording.right('No'))

    def test_locomo_reads_the_final_answer_and_the_last_label(self):
        wording = prompts.LoCoMoPrompts(self.pinned())
        self.assertEqual(wording.final('ANSWER: draft\nANSWER: Paris '), 'Paris')
        self.assertTrue(wording.right('{"reasoning": "ok", "label": "CORRECT"}'))
        self.assertFalse(wording.right('{"label": "WRONG"}'))
        self.assertFalse(wording.right('CORRECT, I think'))
        row = {'category': 3, 'type': 'open_domain', 'question': 'q', 'gold': 'x; y'}
        self.assertEqual(wording.grade(row, 'z')[1]['content'], 'q|x|z')
        self.assertIn('x; y', wording.grade(row, 'z', 'strict')[0]['content'])


class SearchTest(ExamCase):
    def test_pages_are_followed_and_rows_carry_both_arms(self):
        group = exams.longmemeval_group(lme_item())
        with mock.patch.object(search, 'counter', lambda: len):
            found, ceiling = search.search_group(group, self.stand_in(), None, None, 7000, str(self.dir))
        self.assertEqual([m['text'] for m in found['memories']], ['user: I moved to Paris', 'user: hello'])
        self.assertTrue(found['complete'])
        self.assertEqual([m['text'] for m in ceiling['memories']], ['user: I moved to Paris'])
        self.assertNotIn('evidence', found)

    def test_the_budget_is_never_passed(self):
        group = exams.longmemeval_group(lme_item())
        with mock.patch.object(search, 'counter', lambda: len):
            found, _ = search.search_group(group, self.stand_in(), None, None, 45, str(self.dir))
        self.assertEqual((len(found['memories']), found['tokens']), (1, 41))

    def test_a_refused_call_is_an_error(self):
        with self.assertRaises(KmpError), Kmp(self.stand_in(), self.dir) as kmp:
            kmp.tool('boom', {})


class ModelTest(ExamCase):
    def test_a_failed_call_is_asked_again_and_a_refused_one_is_not(self):
        server, url = self.serve((503, ''), (200, 'hi'), (400, 'bad'))
        model = Model('m', (url,), key='k', extra={'reasoning_effort': 'high'})
        text, usage = model.ask([prompts.user('x')], pause=lambda _: None)
        self.assertEqual((text, usage['finish'], usage['output']), ('hi', 'stop', 1))
        self.assertEqual((server.seen[1][0]['reasoning_effort'], server.seen[1][1]), ('high', 'Bearer k'))
        with self.assertRaises(ModelError):
            model.ask([prompts.user('x')], pause=lambda _: None)
        self.assertNotIn("'k'", repr(model))


class GradeAndScoreTest(ExamCase):
    def test_answers_and_verdicts_resume_and_score(self):
        wording = prompts.LongMemEvalPrompts(self.pinned())
        found, answers, judged = (self.dir / name for name in ('f', 'a', 'j'))
        base = {'question': 'q', 'gold': 'g', 'date': 'd', 'type': 'multi-session', 'abstention': False,
                'memories': [], 'tokens': 10, 'complete': True}
        found.write_text(''.join(json.dumps({**base, 'id': i, 'arm': arm}) + '\n'
                                 for i in 'ab' for arm in ('kmp', 'evidence')), encoding='utf-8')
        server, url = self.serve()
        model = Model('m', (url,))
        with contextlib.redirect_stdout(io.StringIO()):
            for _ in range(2):  # the second pass has nothing left to do
                grade.answer(found, answers, wording, model, 2)
                grade.judge(answers, judged, wording, model, 2, 'official')
        self.assertEqual(len(server.seen), 8)
        rows = search.read(judged)
        rows[0]['right'] = False
        report = score.score('longmemeval', rows)
        self.assertEqual(sorted(arm['percent'] for arm in report.values()), [50.0, 100.0])
        self.assertIn('INCOMPLETE', score.table('longmemeval', report, 'm', 'm', 'official'))


class CliTest(ExamCase):
    def test_locomo_never_writes_inside_the_repository(self):
        with self.assertRaises(Exception) as refused:
            cli.main(['score', '--exam', 'locomo', '--out', str(cli.REPO_ROOT / 'tmp'), '--reader', 'r'])
        self.assertIn('inside the repository', str(refused.exception))

    def test_a_second_search_must_be_the_same_search(self):
        path, binary = self.dir / 'search.json', self.stand_in()
        options = cli.parser().parse_args(['search', '--exam', 'locomo', '--out', str(self.dir), '--kmp', str(binary)])
        cli.pin_search(options, path)
        cli.pin_search(options, path)
        options.budget = 1
        with self.assertRaisesRegex(SystemExit, 'budget'):
            cli.pin_search(options, path)


if __name__ == '__main__':
    unittest.main()
