import hashlib
from pathlib import Path
import tempfile
import threading
import unittest

import numpy as np

from vector_cache import VectorCache
from warmer import Warmer


class CountingEncoder:
    def __init__(self):
        self.seen = []

    def encode(self, texts):
        self.seen += texts
        return np.ones((len(texts), 4), dtype=np.float32) / 2


class WarmerTests(unittest.TestCase):
    def test_a_written_text_is_encoded_once_and_survives_a_restart(self):
        with tempfile.TemporaryDirectory() as folder:
            path, encoder = Path(folder) / 'v.sqlite', CountingEncoder()
            warmer = Warmer(encoder, VectorCache(path, 'm@r'), threading.Lock())
            warmer.add(['a', 'b'] * 10)
            warmer.add(['a'])
            warmer.waiting.join()
            self.assertEqual(sorted(encoder.seen), ['a', 'b'])
            again = VectorCache(path, 'm@r')
            self.assertIsNotNone(again.get(hashlib.sha256(b'a').hexdigest()))
            self.assertIsNone(VectorCache(path, 'other').get(hashlib.sha256(b'a').hexdigest()))

    def test_malformed_texts_are_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            warmer = Warmer(CountingEncoder(), VectorCache(Path(folder) / 'v', 'm'), threading.Lock())
            for texts in ('a', [''], [1]):
                with self.assertRaises(ValueError):
                    warmer.add(texts)


if __name__ == '__main__':
    unittest.main()
