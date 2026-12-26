"""Disposable exact-content vector cache partitioned by encoder revision, read once and kept in memory."""
import sqlite3
import numpy as np


class VectorCache:
    def __init__(self, path, revision):
        self.revision = revision
        self.db = sqlite3.connect(path, check_same_thread=False)
        self.db.execute('CREATE TABLE IF NOT EXISTS vectors (revision TEXT, hash TEXT, dimensions INTEGER, vector BLOB, PRIMARY KEY(revision, hash))')
        self.held = {}

    def get(self, fingerprint):
        vector = self.held.get(fingerprint)
        if vector is not None:
            return vector
        row = self.db.execute('SELECT dimensions, vector FROM vectors WHERE revision=? AND hash=?',
                              (self.revision, fingerprint)).fetchone()
        if row is None:
            return None
        vector = np.frombuffer(row[1], dtype='<f4')
        if len(vector) != row[0] or not np.isfinite(vector).all() or np.linalg.norm(vector) == 0:
            raise ValueError('invalid cached vector')
        self.held[fingerprint] = vector
        return vector

    def put_many(self, pairs):
        with self.db:
            for fingerprint, vector in pairs:
                vector = np.asarray(vector, dtype='<f4')
                self.db.execute('INSERT OR REPLACE INTO vectors VALUES (?, ?, ?, ?)',
                    (self.revision, fingerprint, len(vector), vector.tobytes()))
                self.held[fingerprint] = vector
