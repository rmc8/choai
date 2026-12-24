-- 0005: 証券台帳（口座・銘柄・取引・収益・RSU 受給）。
-- 外貨の円換算スナップショット（fx_rate_date / fx_kind / fx_source / fx_numerator /
-- fx_denominator / fx_rounding）は、円建てなら全て NULL、USD 建てなら TTM のレートを必須にする。
CREATE TABLE securities_accounts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
  broker TEXT NOT NULL CHECK (length(broker) BETWEEN 1 AND 64),
  kind TEXT NOT NULL CHECK (kind IN (
    'general', 'specified_withholding', 'specified_no_withholding', 'nisa'
  )),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  UNIQUE (broker, name)
);

CREATE TABLE securities_instruments (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  symbol TEXT NOT NULL CHECK (length(symbol) BETWEEN 1 AND 32),
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 128),
  kind TEXT NOT NULL CHECK (kind IN (
    'listed_stock', 'foreign_listed_stock', 'mutual_fund', 'mmf'
  )),
  currency TEXT NOT NULL CHECK (currency IN ('JPY', 'USD')),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  UNIQUE (symbol)
);

CREATE TABLE securities_transactions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id INTEGER NOT NULL REFERENCES securities_accounts(id) ON DELETE RESTRICT,
  instrument_id INTEGER NOT NULL REFERENCES securities_instruments(id) ON DELETE RESTRICT,
  kind TEXT NOT NULL CHECK (kind IN ('buy', 'sell', 'redemption')),
  trade_date TEXT NOT NULL CHECK (trade_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  quantity INTEGER NOT NULL CHECK (quantity > 0),
  price_minor INTEGER CHECK (price_minor IS NULL OR price_minor >= 0),
  gross_minor INTEGER NOT NULL CHECK (gross_minor > 0),
  fee_minor INTEGER NOT NULL DEFAULT 0 CHECK (fee_minor >= 0),
  currency TEXT NOT NULL CHECK (currency IN ('JPY', 'USD')),
  fx_rate_date TEXT,
  fx_kind TEXT CHECK (fx_kind IS NULL OR fx_kind = 'ttm'),
  fx_source TEXT,
  fx_numerator INTEGER,
  fx_denominator INTEGER,
  fx_rounding TEXT CHECK (fx_rounding IS NULL OR fx_rounding IN ('floor', 'ceil')),
  yen_gross_amount INTEGER NOT NULL CHECK (yen_gross_amount >= 0),
  yen_fee INTEGER NOT NULL DEFAULT 0 CHECK (yen_fee >= 0),
  withholding_tax INTEGER NOT NULL DEFAULT 0 CHECK (withholding_tax >= 0),
  memo TEXT CHECK (memo IS NULL OR length(memo) <= 256),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK (
    (currency = 'JPY' AND fx_rate_date IS NULL AND fx_kind IS NULL AND fx_source IS NULL
      AND fx_numerator IS NULL AND fx_denominator IS NULL AND fx_rounding IS NULL)
    OR (currency = 'USD' AND fx_rate_date IS NOT NULL AND fx_kind = 'ttm'
      AND fx_source IS NOT NULL AND fx_numerator > 0 AND fx_denominator > 0
      AND fx_rounding IS NOT NULL)
  ),
  CHECK (fx_rate_date IS NULL OR fx_rate_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  CHECK (fx_source IS NULL OR length(fx_source) BETWEEN 1 AND 32)
);

CREATE INDEX idx_securities_transactions_account
  ON securities_transactions (account_id, trade_date);
CREATE INDEX idx_securities_transactions_instrument
  ON securities_transactions (instrument_id, trade_date);

CREATE TABLE securities_income (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id INTEGER NOT NULL REFERENCES securities_accounts(id) ON DELETE RESTRICT,
  instrument_id INTEGER NOT NULL REFERENCES securities_instruments(id) ON DELETE RESTRICT,
  kind TEXT NOT NULL CHECK (kind IN (
    'dividend', 'fund_distribution', 'special_return', 'interest'
  )),
  paid_on TEXT NOT NULL CHECK (paid_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  gross_minor INTEGER NOT NULL CHECK (gross_minor > 0),
  foreign_tax_minor INTEGER NOT NULL DEFAULT 0 CHECK (foreign_tax_minor >= 0),
  currency TEXT NOT NULL CHECK (currency IN ('JPY', 'USD')),
  fx_rate_date TEXT,
  fx_kind TEXT CHECK (fx_kind IS NULL OR fx_kind = 'ttm'),
  fx_source TEXT,
  fx_numerator INTEGER,
  fx_denominator INTEGER,
  fx_rounding TEXT CHECK (fx_rounding IS NULL OR fx_rounding IN ('floor', 'ceil')),
  yen_gross_amount INTEGER NOT NULL CHECK (yen_gross_amount >= 0),
  yen_foreign_tax INTEGER NOT NULL DEFAULT 0 CHECK (yen_foreign_tax >= 0),
  withholding_tax INTEGER NOT NULL DEFAULT 0 CHECK (withholding_tax >= 0),
  memo TEXT CHECK (memo IS NULL OR length(memo) <= 256),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK (foreign_tax_minor <= gross_minor),
  CHECK (
    (currency = 'JPY' AND fx_rate_date IS NULL AND fx_kind IS NULL AND fx_source IS NULL
      AND fx_numerator IS NULL AND fx_denominator IS NULL AND fx_rounding IS NULL)
    OR (currency = 'USD' AND fx_rate_date IS NOT NULL AND fx_kind = 'ttm'
      AND fx_source IS NOT NULL AND fx_numerator > 0 AND fx_denominator > 0
      AND fx_rounding IS NOT NULL)
  ),
  CHECK (fx_rate_date IS NULL OR fx_rate_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  CHECK (fx_source IS NULL OR length(fx_source) BETWEEN 1 AND 32)
);

CREATE INDEX idx_securities_income_account ON securities_income (account_id, paid_on);
CREATE INDEX idx_securities_income_instrument ON securities_income (instrument_id, paid_on);

CREATE TABLE rsu_vests (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id INTEGER NOT NULL REFERENCES securities_accounts(id) ON DELETE RESTRICT,
  instrument_id INTEGER NOT NULL REFERENCES securities_instruments(id) ON DELETE RESTRICT,
  vested_on TEXT NOT NULL CHECK (vested_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  shares INTEGER NOT NULL CHECK (shares > 0),
  fair_value_minor INTEGER CHECK (fair_value_minor IS NULL OR fair_value_minor >= 0),
  gross_minor INTEGER NOT NULL CHECK (gross_minor > 0),
  currency TEXT NOT NULL CHECK (currency IN ('JPY', 'USD')),
  fx_rate_date TEXT,
  fx_kind TEXT CHECK (fx_kind IS NULL OR fx_kind = 'ttm'),
  fx_source TEXT,
  fx_numerator INTEGER,
  fx_denominator INTEGER,
  fx_rounding TEXT CHECK (fx_rounding IS NULL OR fx_rounding IN ('floor', 'ceil')),
  yen_amount INTEGER NOT NULL CHECK (yen_amount >= 0),
  memo TEXT CHECK (memo IS NULL OR length(memo) <= 256),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK (
    (currency = 'JPY' AND fx_rate_date IS NULL AND fx_kind IS NULL AND fx_source IS NULL
      AND fx_numerator IS NULL AND fx_denominator IS NULL AND fx_rounding IS NULL)
    OR (currency = 'USD' AND fx_rate_date IS NOT NULL AND fx_kind = 'ttm'
      AND fx_source IS NOT NULL AND fx_numerator > 0 AND fx_denominator > 0
      AND fx_rounding IS NOT NULL)
  ),
  CHECK (fx_rate_date IS NULL OR fx_rate_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  CHECK (fx_source IS NULL OR length(fx_source) BETWEEN 1 AND 32)
);

CREATE INDEX idx_rsu_vests_account ON rsu_vests (account_id, vested_on);
