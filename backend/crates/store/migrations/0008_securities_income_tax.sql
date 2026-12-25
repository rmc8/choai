-- 0008: 外国税額控除の繰越残高と RSU の外国源泉税（第 2c ゲート）。
-- 繰越残高は 1 年分 1 行。控除限度超過額と控除余裕額（所得税・道府県・市町村）を保持する。
ALTER TABLE rsu_vests ADD COLUMN foreign_tax_minor INTEGER NOT NULL DEFAULT 0
  CHECK (foreign_tax_minor >= 0);
ALTER TABLE rsu_vests ADD COLUMN yen_foreign_tax INTEGER NOT NULL DEFAULT 0
  CHECK (yen_foreign_tax >= 0);

CREATE TABLE foreign_tax_carryovers (
  tax_year INTEGER PRIMARY KEY CHECK (tax_year BETWEEN 1 AND 9999),
  excess INTEGER NOT NULL DEFAULT 0 CHECK (excess >= 0),
  income_margin INTEGER NOT NULL DEFAULT 0 CHECK (income_margin >= 0),
  prefectural_margin INTEGER NOT NULL DEFAULT 0 CHECK (prefectural_margin >= 0),
  municipal_margin INTEGER NOT NULL DEFAULT 0 CHECK (municipal_margin >= 0),
  CHECK (excess > 0 OR income_margin > 0 OR prefectural_margin > 0 OR municipal_margin > 0)
);
