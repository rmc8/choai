-- 0002: 為替レート（V1 は USD/JPY、TTM/TTS/TTB）。
CREATE TABLE fx_rates (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  rate_date    TEXT    NOT NULL CHECK (rate_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  base         TEXT    NOT NULL CHECK (base IN ('USD', 'JPY')),
  quote        TEXT    NOT NULL CHECK (quote IN ('USD', 'JPY')),
  kind         TEXT    NOT NULL CHECK (kind IN ('ttm', 'tts', 'ttb')),
  numerator    INTEGER NOT NULL CHECK (numerator > 0),
  denominator  INTEGER NOT NULL CHECK (denominator > 0),
  source       TEXT    NOT NULL CHECK (length(source) BETWEEN 1 AND 32),
  origin       TEXT    NOT NULL CHECK (origin IN ('bank_public', 'official', 'manual', 'csv')),
  acquired_on  TEXT    NOT NULL CHECK (acquired_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  verified_on  TEXT             CHECK (verified_on IS NULL OR verified_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  CHECK (base = 'USD' AND quote = 'JPY'),
  UNIQUE (rate_date, base, quote, kind, source)
);

CREATE INDEX idx_fx_rates_lookup
  ON fx_rates (base, quote, kind, source, rate_date DESC);
