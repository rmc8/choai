-- 0007: 上場株式等に係る譲渡損失の繰越残高（第 2b ゲート）。
-- 1 年分 1 行。未控除残高（円、正）を保持し、翌年以降の繰越控除の入力にする。
CREATE TABLE securities_loss_carryovers (
  tax_year INTEGER PRIMARY KEY CHECK (tax_year BETWEEN 1 AND 9999),
  amount INTEGER NOT NULL CHECK (amount > 0),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
