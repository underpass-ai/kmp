"""Encode what was just written, in the background and in small steps, so an ask never waits for all of it."""
import hashlib
import queue
import threading


class Warmer:
    STEP = 8

    def __init__(self, encoder, cache, lock):
        self.encoder, self.cache, self.lock = encoder, cache, lock
        self.waiting = queue.Queue()
        threading.Thread(target=self.run, daemon=True).start()

    def add(self, texts):
        if not isinstance(texts, list) or not all(isinstance(text, str) and text for text in texts):
            raise ValueError('invalid texts')
        for start in range(0, len(texts), self.STEP):
            self.waiting.put(texts[start:start + self.STEP])

    def run(self):
        while True:
            texts = self.waiting.get()
            try:
                self.warm(texts)
            except Exception as error:  # the ask encodes what is missing
                print(f'warm failed: {type(error).__name__}', flush=True)
            finally:
                self.waiting.task_done()

    def warm(self, texts):
        with self.lock:
            missing = {}
            for text in texts:
                fingerprint = hashlib.sha256(text.encode()).hexdigest()
                if self.cache.get(fingerprint) is None:
                    missing[fingerprint] = text
            if missing:
                self.cache.put_many(list(zip(missing, self.encoder.encode(list(missing.values())))))
