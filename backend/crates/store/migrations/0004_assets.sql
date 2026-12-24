-- 0004: 固定資産台帳と記帳済み減価償却費。
CREATE TABLE fixed_assets (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 128),
  asset_class TEXT NOT NULL CHECK (asset_class IN (
    'building', 'building_equipment', 'structure', 'machinery',
    'tools_fixtures', 'vehicles', 'intangible', 'other'
  )),
  acquisition_date TEXT NOT NULL CHECK (acquisition_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  service_start_date TEXT NOT NULL CHECK (service_start_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  acquisition_cost INTEGER NOT NULL CHECK (acquisition_cost > 0),
  useful_life_years INTEGER CHECK (useful_life_years BETWEEN 2 AND 50),
  depreciation_method TEXT CHECK (depreciation_method IN ('straight_line', 'declining_balance')),
  expense_policy TEXT NOT NULL CHECK (expense_policy IN (
    'depreciable', 'immediate_expense', 'small_business_special'
  )),
  is_short_life INTEGER NOT NULL DEFAULT 0 CHECK (is_short_life IN (0, 1)),
  is_for_leasing INTEGER NOT NULL DEFAULT 0 CHECK (is_for_leasing IN (0, 1)),
  asset_account_code TEXT NOT NULL REFERENCES accounts(code) ON DELETE RESTRICT,
  accumulated_depreciation_account_code TEXT REFERENCES accounts(code) ON DELETE RESTRICT,
  depreciation_expense_account_code TEXT NOT NULL REFERENCES accounts(code) ON DELETE RESTRICT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  CHECK (service_start_date >= acquisition_date),
  CHECK (expense_policy != 'depreciable' OR (useful_life_years IS NOT NULL AND depreciation_method IS NOT NULL)),
  CHECK (expense_policy = 'depreciable' OR (useful_life_years IS NULL AND depreciation_method IS NULL)),
  CHECK (is_short_life = 0 OR expense_policy = 'immediate_expense'),
  CHECK (accumulated_depreciation_account_code IS NULL OR accumulated_depreciation_account_code != asset_account_code)
);

CREATE INDEX idx_fixed_assets_service_start ON fixed_assets (service_start_date);

CREATE TABLE depreciation_entries (
  asset_id INTEGER NOT NULL REFERENCES fixed_assets(id) ON DELETE RESTRICT,
  fiscal_year INTEGER NOT NULL REFERENCES fiscal_years(year) ON DELETE RESTRICT,
  opening_book_value INTEGER NOT NULL CHECK (opening_book_value >= 0),
  depreciation INTEGER NOT NULL CHECK (depreciation > 0),
  closing_book_value INTEGER NOT NULL CHECK (closing_book_value >= 0),
  months_used INTEGER NOT NULL CHECK (months_used BETWEEN 1 AND 12),
  method_applied TEXT CHECK (method_applied IN ('straight_line', 'declining_balance')),
  switched_to_revised INTEGER NOT NULL DEFAULT 0 CHECK (switched_to_revised IN (0, 1)),
  policy TEXT NOT NULL CHECK (policy IN ('depreciable', 'immediate_expense', 'small_business_special')),
  journal_id INTEGER UNIQUE REFERENCES journals(id) ON DELETE SET NULL,
  posted_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (asset_id, fiscal_year),
  CHECK (closing_book_value = opening_book_value - depreciation),
  CHECK (policy = 'depreciable' OR method_applied IS NULL)
);

CREATE INDEX idx_depreciation_entries_year ON depreciation_entries (fiscal_year);
