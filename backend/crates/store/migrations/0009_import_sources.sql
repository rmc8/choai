CREATE TABLE import_sources (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  source         TEXT    NOT NULL CHECK (length(source) BETWEEN 1 AND 32),
  kind           TEXT    NOT NULL CHECK (kind IN ('bank_csv', 'card_csv')),
  file_name      TEXT    CHECK (file_name IS NULL OR length(file_name) BETWEEN 1 AND 256),
  file_sha256    TEXT    NOT NULL UNIQUE CHECK (length(file_sha256) = 64),
  imported_at    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  rows_total     INTEGER NOT NULL CHECK (rows_total >= 0),
  rows_imported  INTEGER NOT NULL CHECK (rows_imported >= 0),
  rows_duplicate INTEGER NOT NULL CHECK (rows_duplicate >= 0),
  CHECK (rows_imported + rows_duplicate <= rows_total)
);

CREATE INDEX idx_import_sources_imported_at
  ON import_sources (imported_at, id);
