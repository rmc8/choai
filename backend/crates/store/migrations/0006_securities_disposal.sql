-- 0006: 譲渡所得等（第 2a ゲート）— 取引の約定日・レート種別の拡張、RSU 受給の取得費レート。
--
-- 注記:
-- - securities_transactions の fx_kind は TTM / TTS / TTB を許す。記録種別ごとの縛り
--   （買付 = TTS、売却・償還 = TTB）は choai-core の検証と verify が担う。
-- - USD の旧記録（第 1 ゲートで TTM・約定日なしで登録したもの）は移行のため残す。
--   移行後に verify が rate kind / 約定日なしとして検出し、削除→再登録で訂正する。
-- - rsu_vests の cost_fx_* は USD の旧記録では NULL のまま移行する（verify が
--   securities_rsu_cost_rate_missing で検出）。yen_cost_amount は旧行では yen_amount を複写する。

CREATE TABLE securities_transactions_new (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id INTEGER NOT NULL REFERENCES securities_accounts(id) ON DELETE RESTRICT,
  instrument_id INTEGER NOT NULL REFERENCES securities_instruments(id) ON DELETE RESTRICT,
  kind TEXT NOT NULL CHECK (kind IN ('buy', 'sell', 'redemption')),
  trade_date TEXT NOT NULL CHECK (trade_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  contract_date TEXT CHECK (contract_date IS NULL OR contract_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  quantity INTEGER NOT NULL CHECK (quantity > 0),
  price_minor INTEGER CHECK (price_minor IS NULL OR price_minor >= 0),
  gross_minor INTEGER NOT NULL CHECK (gross_minor > 0),
  fee_minor INTEGER NOT NULL DEFAULT 0 CHECK (fee_minor >= 0),
  currency TEXT NOT NULL CHECK (currency IN ('JPY', 'USD')),
  fx_rate_date TEXT,
  fx_kind TEXT CHECK (fx_kind IS NULL OR fx_kind IN ('ttm', 'tts', 'ttb')),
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
    OR (currency = 'USD' AND fx_rate_date IS NOT NULL AND fx_kind IN ('ttm', 'tts', 'ttb')
      AND fx_source IS NOT NULL AND fx_numerator > 0 AND fx_denominator > 0
      AND fx_rounding IS NOT NULL)
  ),
  CHECK (fx_rate_date IS NULL OR fx_rate_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  CHECK (fx_source IS NULL OR length(fx_source) BETWEEN 1 AND 32)
);

INSERT INTO securities_transactions_new
  (id, account_id, instrument_id, kind, trade_date, contract_date, quantity, price_minor,
   gross_minor, fee_minor, currency, fx_rate_date, fx_kind, fx_source, fx_numerator,
   fx_denominator, fx_rounding, yen_gross_amount, yen_fee, withholding_tax, memo, created_at)
SELECT id, account_id, instrument_id, kind, trade_date, NULL, quantity, price_minor,
       gross_minor, fee_minor, currency, fx_rate_date, fx_kind, fx_source, fx_numerator,
       fx_denominator, fx_rounding, yen_gross_amount, yen_fee, withholding_tax, memo, created_at
FROM securities_transactions;

DROP TABLE securities_transactions;
ALTER TABLE securities_transactions_new RENAME TO securities_transactions;

CREATE INDEX idx_securities_transactions_account
  ON securities_transactions (account_id, trade_date);
CREATE INDEX idx_securities_transactions_instrument
  ON securities_transactions (instrument_id, trade_date);

CREATE TABLE rsu_vests_new (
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
  cost_fx_rate_date TEXT,
  cost_fx_kind TEXT CHECK (cost_fx_kind IS NULL OR cost_fx_kind = 'tts'),
  cost_fx_source TEXT,
  cost_fx_numerator INTEGER,
  cost_fx_denominator INTEGER,
  cost_fx_rounding TEXT CHECK (cost_fx_rounding IS NULL OR cost_fx_rounding IN ('floor', 'ceil')),
  yen_amount INTEGER NOT NULL CHECK (yen_amount >= 0),
  yen_cost_amount INTEGER NOT NULL DEFAULT 0 CHECK (yen_cost_amount >= 0),
  memo TEXT CHECK (memo IS NULL OR length(memo) <= 256),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK (
    (currency = 'JPY' AND fx_rate_date IS NULL AND fx_kind IS NULL AND fx_source IS NULL
      AND fx_numerator IS NULL AND fx_denominator IS NULL AND fx_rounding IS NULL
      AND cost_fx_rate_date IS NULL AND cost_fx_kind IS NULL AND cost_fx_source IS NULL
      AND cost_fx_numerator IS NULL AND cost_fx_denominator IS NULL AND cost_fx_rounding IS NULL)
    OR (currency = 'USD' AND fx_rate_date IS NOT NULL AND fx_kind = 'ttm'
      AND fx_source IS NOT NULL AND fx_numerator > 0 AND fx_denominator > 0
      AND fx_rounding IS NOT NULL)
  ),
  CHECK (
    (cost_fx_rate_date IS NULL AND cost_fx_kind IS NULL AND cost_fx_source IS NULL
      AND cost_fx_numerator IS NULL AND cost_fx_denominator IS NULL AND cost_fx_rounding IS NULL)
    OR (cost_fx_rate_date IS NOT NULL AND cost_fx_kind = 'tts' AND cost_fx_source IS NOT NULL
      AND cost_fx_numerator > 0 AND cost_fx_denominator > 0 AND cost_fx_rounding IS NOT NULL)
  ),
  CHECK (fx_rate_date IS NULL OR fx_rate_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  CHECK (fx_source IS NULL OR length(fx_source) BETWEEN 1 AND 32),
  CHECK (cost_fx_rate_date IS NULL OR cost_fx_rate_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  CHECK (cost_fx_source IS NULL OR length(cost_fx_source) BETWEEN 1 AND 32)
);

INSERT INTO rsu_vests_new
  (id, account_id, instrument_id, vested_on, shares, fair_value_minor, gross_minor, currency,
   fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator, fx_rounding,
   yen_amount, yen_cost_amount, memo, created_at)
SELECT id, account_id, instrument_id, vested_on, shares, fair_value_minor, gross_minor, currency,
       fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator, fx_rounding,
       yen_amount, yen_amount, memo, created_at
FROM rsu_vests;

DROP TABLE rsu_vests;
ALTER TABLE rsu_vests_new RENAME TO rsu_vests;

CREATE INDEX idx_rsu_vests_account ON rsu_vests (account_id, vested_on);
