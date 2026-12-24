-- 0001: 仕訳の監査ログ（追記のみ）。
-- journals への外部キーは持たない（仕訳削除後も履歴を保持するため）。
CREATE TABLE journal_audit_log (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  journal_id  INTEGER NOT NULL,
  action      TEXT NOT NULL CHECK (action IN ('update', 'delete')),
  before_json TEXT NOT NULL CHECK (json_valid(before_json)),
  after_json  TEXT NOT NULL CHECK (json_valid(after_json)),
  reason      TEXT,
  occurred_at TEXT NOT NULL
);

CREATE INDEX idx_journal_audit_log_journal
  ON journal_audit_log (journal_id, id);

CREATE TRIGGER trg_journal_audit_log_no_update
BEFORE UPDATE ON journal_audit_log
BEGIN
  SELECT RAISE(ABORT, 'journal_audit_log is append-only');
END;

CREATE TRIGGER trg_journal_audit_log_no_delete
BEFORE DELETE ON journal_audit_log
BEGIN
  SELECT RAISE(ABORT, 'journal_audit_log is append-only');
END;
