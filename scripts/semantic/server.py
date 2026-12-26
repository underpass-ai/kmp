"""Optional local retrieval sidecar. Model weights must already be on disk."""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import threading
import time

from encoder import Encoder
from retriever import Retriever
from vector_cache import VectorCache
from warmer import Warmer
from lexical_ranking import POLICY, SEPARATE_POLICY


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def send_json(self, status, body):
        encoded = json.dumps(body).encode()
        self.send_response(status)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(encoded)))
        self.end_headers()
        self.wfile.write(encoded)

    def do_GET(self):
        self.send_json(200 if self.path == '/health' else 404,
                       {'model_revision': self.server.retriever.revision})

    def do_POST(self):
        start = time.monotonic()
        if self.path not in ('/rank', '/warm'):
            self.send_json(404, {'error': 'unknown endpoint'})
            return
        try:
            size = int(self.headers.get('Content-Length', '0'))
            if not 0 < size <= 16 * 1024 * 1024:
                raise ValueError('invalid request size')
            request = json.loads(self.rfile.read(size))
            if self.path == '/warm':
                if request['model_revision'] != self.server.retriever.revision:
                    raise ValueError('encoder revision mismatch')
                self.server.warmer.add(request['texts'])
                self.send_json(202, {'queued': len(request['texts'])})
                return
            with self.server.turn:
                result, metrics = self.server.retriever.rank(request)
            self.send_json(200, result)
            print(json.dumps({**metrics, 'elapsed_seconds': time.monotonic()-start}), flush=True)
        except (ValueError, KeyError, TypeError):
            self.send_json(400, {'error': 'invalid retrieval request'})
        except Exception:
            self.send_json(503, {'error': 'local encoder unavailable'})


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--model', required=True)
    parser.add_argument('--model-revision', required=True)
    parser.add_argument('--cache', type=Path, required=True)
    parser.add_argument('--host', default='127.0.0.1')
    parser.add_argument('--port', type=int, default=8001)
    parser.add_argument('--device', choices=['auto', 'cuda', 'cpu'], default='auto')
    parser.add_argument('--max-tokens', type=int, help='read only the first N tokens of a text; the revision must say so')
    parser.add_argument('--ranking-policy', choices=['dense', POLICY, SEPARATE_POLICY], default='dense')
    args = parser.parse_args()
    args.cache.parent.mkdir(parents=True, exist_ok=True)
    if args.max_tokens and not args.model_revision.endswith(f'/first-{args.max_tokens}'):
        parser.error(f'--model-revision must end in /first-{args.max_tokens}')
    server = ThreadingHTTPServer((args.host, args.port), Handler)
    encoder, cache = Encoder(args.model, args.device, args.max_tokens), VectorCache(args.cache, args.model_revision)
    encoder.query('ready')  # the first call prepares the device; no ask should pay for it
    server.turn = threading.Lock()
    server.retriever = Retriever(encoder, cache, args.model_revision, args.ranking_policy)
    server.warmer = Warmer(encoder, cache, server.turn)
    print(json.dumps({'status': 'ready', 'model_revision': server.retriever.revision,
                      'encoder_revision': args.model_revision, 'device': encoder.device, 'ranking_policy': args.ranking_policy}), flush=True)
    server.serve_forever()
