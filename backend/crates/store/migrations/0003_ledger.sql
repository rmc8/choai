CREATE TABLE fiscal_years (
  year   INTEGER PRIMARY KEY CHECK (year BETWEEN 1 AND 9999),
  status TEXT    NOT NULL CHECK (status IN ('open', 'closed'))
);

CREATE TABLE accounts (
  code     TEXT PRIMARY KEY CHECK (code GLOB '[1-5][0-9][0-9][0-9]'),
  name     TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
  category TEXT NOT NULL CHECK (category IN ('asset', 'liability', 'equity', 'revenue', 'expense'))
);

CREATE TABLE opening_balances (
  fiscal_year  INTEGER NOT NULL REFERENCES fiscal_years(year) ON DELETE RESTRICT,
  account_code TEXT    NOT NULL REFERENCES accounts(code) ON DELETE RESTRICT,
  side         TEXT    NOT NULL CHECK (side IN ('debit', 'credit')),
  amount       INTEGER NOT NULL CHECK (amount > 0),
  PRIMARY KEY (fiscal_year, account_code)
);

CREATE TABLE journals (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  fiscal_year  INTEGER NOT NULL REFERENCES fiscal_years(year) ON DELETE RESTRICT,
  journal_date TEXT    NOT NULL CHECK (journal_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  description  TEXT    NOT NULL,
  counterparty TEXT,
  source       TEXT    NOT NULL CHECK (length(source) BETWEEN 1 AND 64),
  content_hash TEXT    NOT NULL UNIQUE CHECK (length(content_hash) = 64),
  created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK (CAST(substr(journal_date, 1, 4) AS INTEGER) = fiscal_year)
);

CREATE INDEX idx_journals_fiscal_year_date
  ON journals (fiscal_year, journal_date, id);

CREATE TABLE journal_lines (
  journal_id   INTEGER NOT NULL REFERENCES journals(id) ON DELETE CASCADE,
  line_no      INTEGER NOT NULL CHECK (line_no >= 1),
  side         TEXT    NOT NULL CHECK (side IN ('debit', 'credit')),
  account_code TEXT    NOT NULL REFERENCES accounts(code) ON DELETE RESTRICT,
  amount       INTEGER NOT NULL CHECK (amount > 0),
  tax_category TEXT    NOT NULL CHECK (tax_category IN (
    'out_of_scope', 'exempt', 'taxable_sale_10', 'taxable_sale_8',
    'taxable_purchase_10', 'taxable_purchase_8'
  )),
  PRIMARY KEY (journal_id, line_no)
);

CREATE INDEX idx_journal_lines_account ON journal_lines (account_code);
