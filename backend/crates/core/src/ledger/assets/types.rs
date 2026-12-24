use crate::IsoDate;

/// 減価償却資産の区分。率表ではなく、償却方法の可否と表示に使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AssetClass {
    /// 建物。
    Building,
    /// 建物附属設備。
    BuildingEquipment,
    /// 構築物。
    Structure,
    /// 機械及び装置。
    Machinery,
    /// 工具・器具・備品。
    ToolsFixtures,
    /// 車両運搬具。
    Vehicles,
    /// 無形固定資産（ソフトウェア・特許権等）。
    Intangible,
    /// その他。
    Other,
}

impl AssetClass {
    /// `JSON` / `DB` 用の `snake_case` 表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Building => "building",
            Self::BuildingEquipment => "building_equipment",
            Self::Structure => "structure",
            Self::Machinery => "machinery",
            Self::ToolsFixtures => "tools_fixtures",
            Self::Vehicles => "vehicles",
            Self::Intangible => "intangible",
            Self::Other => "other",
        }
    }

    /// `snake_case` 表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "building" => Some(Self::Building),
            "building_equipment" => Some(Self::BuildingEquipment),
            "structure" => Some(Self::Structure),
            "machinery" => Some(Self::Machinery),
            "tools_fixtures" => Some(Self::ToolsFixtures),
            "vehicles" => Some(Self::Vehicles),
            "intangible" => Some(Self::Intangible),
            "other" => Some(Self::Other),
            _ => None,
        }
    }

    /// 資産区分と取得日から定率法を選べるか。
    ///
    /// 建物・無形固定資産は不可。建物附属設備・構築物は 2016-04-01 以後取得は不可。
    /// 平成24年4月1日以後取得かの判定は [`crate::ledger::assets::validate_asset`] が行う。
    #[must_use]
    pub fn allows_declining_balance(self, acquired_on: &IsoDate) -> bool {
        match self {
            Self::Building | Self::Intangible => false,
            Self::BuildingEquipment | Self::Structure => acquired_on.as_str() < "2016-04-01",
            Self::Machinery | Self::ToolsFixtures | Self::Vehicles | Self::Other => true,
        }
    }
}

/// 減価償却の方法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DepreciationMethod {
    /// 定額法。
    StraightLine,
    /// 200% 定率法（平成24年4月1日以後取得）。
    DecliningBalance,
}

impl DepreciationMethod {
    /// `JSON` / `DB` 用の `snake_case` 表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StraightLine => "straight_line",
            Self::DecliningBalance => "declining_balance",
        }
    }

    /// `snake_case` 表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "straight_line" => Some(Self::StraightLine),
            "declining_balance" => Some(Self::DecliningBalance),
            _ => None,
        }
    }
}

/// 取得価額の扱い。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExpensePolicy {
    /// 通常の減価償却（定額法・定率法）。
    Depreciable,
    /// 少額な減価償却資産（取得価額10万円未満または使用可能期間1年未満）。
    ImmediateExpense,
    /// 少額減価償却資産の特例（青色申告者・年300万円上限）。
    SmallBusinessSpecial,
}

impl ExpensePolicy {
    /// `JSON` / `DB` 用の `snake_case` 表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Depreciable => "depreciable",
            Self::ImmediateExpense => "immediate_expense",
            Self::SmallBusinessSpecial => "small_business_special",
        }
    }

    /// `snake_case` 表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "depreciable" => Some(Self::Depreciable),
            "immediate_expense" => Some(Self::ImmediateExpense),
            "small_business_special" => Some(Self::SmallBusinessSpecial),
            _ => None,
        }
    }
}

/// 固定資産の登録・更新の入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFixedAsset {
    /// 資産名（1〜128 文字）。
    pub name: String,
    /// 資産区分。
    pub class: AssetClass,
    /// 取得日。
    pub acquisition_date: IsoDate,
    /// 業務の用に供した日。
    pub service_start_date: IsoDate,
    /// 取得価額（円、正）。
    pub acquisition_cost: crate::Yen,
    /// 耐用年数（`Depreciable` のとき必須、2..=50）。
    pub useful_life_years: Option<u16>,
    /// 償却方法（`Depreciable` のとき必須）。
    pub method: Option<DepreciationMethod>,
    /// 取得価額の扱い。
    pub policy: ExpensePolicy,
    /// 使用可能期間が 1 年未満か。
    pub is_short_life: bool,
    /// 貸付けの用に供する資産か。
    pub is_for_leasing: bool,
    /// 資産勘定の科目コード。
    pub asset_account_code: String,
    /// 減価償却累計額の科目コード（間接法のとき Some）。
    pub accumulated_depreciation_account_code: Option<String>,
    /// 減価償却費の科目コード。
    pub depreciation_expense_account_code: String,
}

/// 保存済みの固定資産。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FixedAsset {
    /// 資産 ID。
    pub id: i64,
    /// 資産名。
    pub name: String,
    /// 資産区分。
    pub class: AssetClass,
    /// 取得日。
    pub acquisition_date: IsoDate,
    /// 業務の用に供した日。
    pub service_start_date: IsoDate,
    /// 取得価額。
    pub acquisition_cost: crate::Yen,
    /// 耐用年数。
    pub useful_life_years: Option<u16>,
    /// 償却方法。
    pub method: Option<DepreciationMethod>,
    /// 取得価額の扱い。
    pub policy: ExpensePolicy,
    /// 使用可能期間が 1 年未満か。
    pub is_short_life: bool,
    /// 貸付けの用に供する資産か。
    pub is_for_leasing: bool,
    /// 資産勘定の科目コード。
    pub asset_account_code: String,
    /// 減価償却累計額の科目コード。
    pub accumulated_depreciation_account_code: Option<String>,
    /// 減価償却費の科目コード。
    pub depreciation_expense_account_code: String,
}

impl FixedAsset {
    /// 検証用の入力へ変換する。
    #[must_use]
    pub fn to_new(&self) -> NewFixedAsset {
        NewFixedAsset {
            name: self.name.clone(),
            class: self.class,
            acquisition_date: self.acquisition_date.clone(),
            service_start_date: self.service_start_date.clone(),
            acquisition_cost: self.acquisition_cost,
            useful_life_years: self.useful_life_years,
            method: self.method,
            policy: self.policy,
            is_short_life: self.is_short_life,
            is_for_leasing: self.is_for_leasing,
            asset_account_code: self.asset_account_code.clone(),
            accumulated_depreciation_account_code: self
                .accumulated_depreciation_account_code
                .clone(),
            depreciation_expense_account_code: self.depreciation_expense_account_code.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_roundtrips() {
        for class in [
            AssetClass::Building,
            AssetClass::BuildingEquipment,
            AssetClass::Structure,
            AssetClass::Machinery,
            AssetClass::ToolsFixtures,
            AssetClass::Vehicles,
            AssetClass::Intangible,
            AssetClass::Other,
        ] {
            assert_eq!(AssetClass::parse(class.as_str()), Some(class));
        }
        assert_eq!(AssetClass::parse("unknown"), None);
    }

    #[test]
    fn method_and_policy_roundtrip() {
        for method in [
            DepreciationMethod::StraightLine,
            DepreciationMethod::DecliningBalance,
        ] {
            assert_eq!(DepreciationMethod::parse(method.as_str()), Some(method));
        }
        assert_eq!(DepreciationMethod::parse("unknown"), None);
        for policy in [
            ExpensePolicy::Depreciable,
            ExpensePolicy::ImmediateExpense,
            ExpensePolicy::SmallBusinessSpecial,
        ] {
            assert_eq!(ExpensePolicy::parse(policy.as_str()), Some(policy));
        }
        assert_eq!(ExpensePolicy::parse("unknown"), None);
    }

    #[test]
    fn declining_balance_allowed_by_class_and_date() {
        let before_2016 = IsoDate::new("2016-03-31").unwrap();
        let on_2016 = IsoDate::new("2016-04-01").unwrap();
        assert!(!AssetClass::Building.allows_declining_balance(&before_2016));
        assert!(!AssetClass::Intangible.allows_declining_balance(&before_2016));
        assert!(AssetClass::BuildingEquipment.allows_declining_balance(&before_2016));
        assert!(!AssetClass::BuildingEquipment.allows_declining_balance(&on_2016));
        assert!(AssetClass::Structure.allows_declining_balance(&before_2016));
        assert!(!AssetClass::Structure.allows_declining_balance(&on_2016));
        assert!(AssetClass::Machinery.allows_declining_balance(&on_2016));
        assert!(AssetClass::ToolsFixtures.allows_declining_balance(&on_2016));
        assert!(AssetClass::Vehicles.allows_declining_balance(&on_2016));
        assert!(AssetClass::Other.allows_declining_balance(&on_2016));
    }
}
