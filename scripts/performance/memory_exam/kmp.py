"""One `kmp-mcp` process over stdio, on a disposable store and a clean environment."""
import json
import os
from pathlib import Path
import subprocess

PROTOCOL = '2025-06-18'


class KmpError(Exception):
    """kmp-mcp refused a call or stopped."""


class Kmp:
    def __init__(self, binary, root, bridge=None):
        root = Path(root)
        (root / 'home').mkdir(exist_ok=True)
        self.data = root / 'memory'
        self.data.mkdir(exist_ok=True)
        env = {'PATH': os.environ.get('PATH', ''), 'HOME': str(root / 'home'),
               'KMP_MCP_DATA_DIR': str(self.data)}
        if bridge:
            env['KMP_LEXICAL_BRIDGE'] = str(bridge)
        self.next_id = 0
        self.process = subprocess.Popen([str(binary)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.DEVNULL, text=True, env=env)
        self.request('initialize', {'protocolVersion': PROTOCOL, 'capabilities': {},
                                    'clientInfo': {'name': 'memory-exam', 'version': '1'}})
        self.send({'jsonrpc': '2.0', 'method': 'notifications/initialized'})

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.process.stdin.close()
        self.process.wait(timeout=60)
        self.process.stdout.close()

    def send(self, message):
        self.process.stdin.write(json.dumps(message) + '\n')
        self.process.stdin.flush()

    def request(self, method, params):
        self.next_id += 1
        self.send({'jsonrpc': '2.0', 'id': self.next_id, 'method': method, 'params': params})
        for line in self.process.stdout:
            message = json.loads(line)
            if message.get('id') == self.next_id:
                if 'error' in message:
                    raise KmpError(json.dumps(message['error'])[:600])
                return message['result']
        raise KmpError(f'kmp-mcp stopped during {method}')

    def tool(self, name, arguments):
        result = self.request('tools/call', {'name': name, 'arguments': arguments})
        if result.get('isError'):
            raise KmpError(f'{name}: {json.dumps(result)[:600]}')
        return result['structuredContent']
