CREATE TABLE api_keys (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  name         TEXT    NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
  key_prefix   TEXT    NOT NULL CHECK (length(key_prefix) BETWEEN 1 AND 32),
  key_hash     TEXT    NOT NULL UNIQUE CHECK (length(key_hash) = 64),
  last_used_at TEXT    CHECK (last_used_at IS NULL OR length(last_used_at) = 24),
  revoked_at   TEXT    CHECK (revoked_at IS NULL OR length(revoked_at) = 24),
  created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX idx_api_keys_created_at
  ON api_keys (created_at DESC, id DESC);
