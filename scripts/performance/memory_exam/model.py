"""Any server that speaks the OpenAI chat protocol: vLLM, llama.cpp, Ollama, SGLang."""
from dataclasses import dataclass, field
import itertools
import json
import threading
import time
import urllib.error
import urllib.request

TRIES = 6


class ModelError(Exception):
    """The server refuses the call or never answers."""


@dataclass
class Model:
    """One model behind one or more copies of the same server, asked in turn."""
    name: str
    urls: tuple
    key: str = field(default='', repr=False)
    max_tokens: int = 12000
    extra: dict = field(default_factory=dict)  # merged into every request, e.g. a reasoning effort
    timeout: float = 1800

    def __post_init__(self):
        self._turn, self._lock = itertools.cycle(self.urls), threading.Lock()

    def ask(self, messages, pause=time.sleep):
        """(text, usage). Each call is a new conversation, at temperature 0."""
        body = json.dumps({'model': self.name, 'messages': messages, 'temperature': 0,
                           'max_tokens': self.max_tokens, **self.extra}).encode()
        for attempt in range(TRIES):
            with self._lock:
                url = next(self._turn).rstrip('/')
            headers = {'Content-Type': 'application/json'}
            if self.key:
                headers['Authorization'] = 'Bearer ' + self.key
            try:
                request = urllib.request.Request(url + '/chat/completions', body, headers)
                with urllib.request.urlopen(request, timeout=self.timeout) as response:
                    reply = json.load(response)
                choice, usage = reply['choices'][0], reply.get('usage') or {}
                return choice['message'].get('content') or '', {
                    'finish': choice.get('finish_reason'), 'input': usage.get('prompt_tokens'),
                    'output': usage.get('completion_tokens')}
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code not in (408, 429):
                    raise ModelError(f'{self.name}: {error.code} {error.read()[:300]!r}') from error
                failure = error
            except (OSError, ValueError, KeyError) as error:  # no answer at all: asked again
                failure = error
            pause(min(60, 5 * 2 ** attempt))
        raise ModelError(f'{self.name} does not answer: {failure}')
