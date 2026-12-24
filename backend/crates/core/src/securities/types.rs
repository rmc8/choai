use serde::{Deserialize, Serialize};

use crate::Currency;

use super::SecuritiesError;

/// 口座名の最大文字数。
pub(crate) const MAX_ACCOUNT_NAME: usize = 64;
/// 証券会社名の最大文字数。
pub(crate) const MAX_BROKER: usize = 64;
/// 銘柄コードの最大文字数。
pub(crate) const MAX_SYMBOL: usize = 32;
/// 銘柄名の最大文字数。
pub(crate) const MAX_INSTRUMENT_NAME: usize = 128;
/// メモの最大文字数。
pub(crate) const MAX_MEMO: usize = 256;

/// 前後の空白を除いて空でなく、文字数が上限以内か。
pub(crate) fn valid_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max
}

/// 証券口座の区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AccountKind {
    /// 一般口座。
    General,
    /// 特定口座（源泉徴収あり）。
    SpecifiedWithholding,
    /// 特定口座（源泉徴収なし）。
    SpecifiedNoWithholding,
    /// NISA 口座（成長投資枠・つみたて投資枠の別は持たない）。
    Nisa,
}

impl AccountKind {
    /// `JSON` / `DB` 用の `snake_case` 表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::SpecifiedWithholding => "specified_withholding",
            Self::SpecifiedNoWithholding => "specified_no_withholding",
            Self::Nisa => "nisa",
        }
    }

    /// `snake_case` 表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "general" => Some(Self::General),
            "specified_withholding" => Some(Self::SpecifiedWithholding),
            "specified_no_withholding" => Some(Self::SpecifiedNoWithholding),
            "nisa" => Some(Self::Nisa),
            _ => None,
        }
    }

    /// NISA（非課税）の口座か。
    #[must_use]
    pub const fn is_tax_exempt(self) -> bool {
        matches!(self, Self::Nisa)
    }

    /// 売却時に源泉徴収を行う口座か（特定口座・源泉徴収ありのみ）。
    #[must_use]
    pub const fn withholds_on_sale(self) -> bool {
        matches!(self, Self::SpecifiedWithholding)
    }
}

/// 銘柄の区分。ETF・J-REIT は上場株式等として `ListedStock` / `ForeignListedStock` に含める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum InstrumentKind {
    /// 国内の上場株式等（上場株式・ETF・J-REIT）。
    ListedStock,
    /// 外国の上場株式等（米国株・海外 ETF、RSU の対象株を含む）。
    ForeignListedStock,
    /// 公募株式投資信託（国内。普通分配金・元本払戻金がある）。
    MutualFund,
    /// 公社債投資信託（MMF / MRF 等）。分配金は利子所得。
    Mmf,
}

impl InstrumentKind {
    /// `JSON` / `DB` 用の `snake_case` 表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ListedStock => "listed_stock",
            Self::ForeignListedStock => "foreign_listed_stock",
            Self::MutualFund => "mutual_fund",
            Self::Mmf => "mmf",
        }
    }

    /// `snake_case` 表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "listed_stock" => Some(Self::ListedStock),
            "foreign_listed_stock" => Some(Self::ForeignListedStock),
            "mutual_fund" => Some(Self::MutualFund),
            "mmf" => Some(Self::Mmf),
            _ => None,
        }
    }

    /// 外国源泉税の対象になり得る銘柄か（外国上場株式等のみ）。
    #[must_use]
    pub const fn is_foreign(self) -> bool {
        matches!(self, Self::ForeignListedStock)
    }

    /// 銘柄区分と収益区分の組合せが許されるか。
    #[must_use]
    pub const fn allows_income(self, income: IncomeKind) -> bool {
        matches!(
            (self, income),
            (
                Self::ListedStock | Self::ForeignListedStock,
                IncomeKind::Dividend
            ) | (
                Self::MutualFund,
                IncomeKind::FundDistribution | IncomeKind::SpecialReturn
            ) | (Self::Mmf, IncomeKind::Interest)
        )
    }

    /// RSU の対象にできる銘柄か（上場株式等のみ）。
    #[must_use]
    pub const fn allows_rsu(self) -> bool {
        matches!(self, Self::ListedStock | Self::ForeignListedStock)
    }

    /// V1 で許す通貨か。
    #[must_use]
    pub const fn allows_currency(self, currency: Currency) -> bool {
        match self {
            Self::ListedStock | Self::MutualFund => matches!(currency, Currency::Jpy),
            Self::ForeignListedStock => matches!(currency, Currency::Usd),
            Self::Mmf => matches!(currency, Currency::Jpy | Currency::Usd),
        }
    }
}

/// 取引の区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TransactionKind {
    /// 購入。
    Buy,
    /// 売却。
    Sell,
    /// 償還（解約を含む）。
    Redemption,
}

impl TransactionKind {
    /// `JSON` / `DB` 用の `snake_case` 表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
            Self::Redemption => "redemption",
        }
    }

    /// `snake_case` 表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "buy" => Some(Self::Buy),
            "sell" => Some(Self::Sell),
            "redemption" => Some(Self::Redemption),
            _ => None,
        }
    }
}

/// 収益の区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum IncomeKind {
    /// 配当金（上場株式等の配当等）。
    Dividend,
    /// 公募株式投資信託の普通分配金（配当所得）。
    FundDistribution,
    /// 元本払戻金（特別分配金、非課税・個別元本の減額）。
    SpecialReturn,
    /// 公社債投資信託（MMF）の分配金（利子所得）。
    Interest,
}

impl IncomeKind {
    /// `JSON` / `DB` 用の `snake_case` 表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dividend => "dividend",
            Self::FundDistribution => "fund_distribution",
            Self::SpecialReturn => "special_return",
            Self::Interest => "interest",
        }
    }

    /// `snake_case` 表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "dividend" => Some(Self::Dividend),
            "fund_distribution" => Some(Self::FundDistribution),
            "special_return" => Some(Self::SpecialReturn),
            "interest" => Some(Self::Interest),
            _ => None,
        }
    }
}

/// 口座の登録・更新の入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSecuritiesAccount {
    /// 口座名（1..=64 文字）。
    pub name: String,
    /// 証券会社名（1..=64 文字）。
    pub broker: String,
    /// 口座区分。
    pub kind: AccountKind,
}

/// 保存済みの口座。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecuritiesAccount {
    /// 口座 ID。
    pub id: i64,
    /// 口座名。
    pub name: String,
    /// 証券会社名。
    pub broker: String,
    /// 口座区分。
    pub kind: AccountKind,
}

/// 銘柄の登録・更新の入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSecuritiesInstrument {
    /// 銘柄コード（1..=32 文字、空白を含まない）。
    pub symbol: String,
    /// 銘柄名（1..=128 文字）。
    pub name: String,
    /// 銘柄区分。
    pub kind: InstrumentKind,
    /// 通貨（V1 は銘柄区分ごとに JPY / USD を 1 つまたは 2 つ許可）。
    pub currency: Currency,
}

/// 保存済みの銘柄。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecuritiesInstrument {
    /// 銘柄 ID。
    pub id: i64,
    /// 銘柄コード。
    pub symbol: String,
    /// 銘柄名。
    pub name: String,
    /// 銘柄区分。
    pub kind: InstrumentKind,
    /// 通貨。
    pub currency: Currency,
}

/// 口座の入力を検証する。
///
/// # Errors
///
/// `name` / `broker` が空（空白のみ）または 64 文字を超えるとき
/// [`SecuritiesError::InvalidAccountName`] / [`SecuritiesError::InvalidBroker`]。
pub fn validate_account(input: &NewSecuritiesAccount) -> Result<(), SecuritiesError> {
    if !valid_text(&input.name, MAX_ACCOUNT_NAME) {
        return Err(SecuritiesError::InvalidAccountName(input.name.clone()));
    }
    if !valid_text(&input.broker, MAX_BROKER) {
        return Err(SecuritiesError::InvalidBroker(input.broker.clone()));
    }
    Ok(())
}

/// 銘柄の入力を検証する。
///
/// # Errors
///
/// `symbol` が空（空白のみ）・空白を含む・32 文字超のとき [`SecuritiesError::InvalidSymbol`]、
/// `name` が空（空白のみ）・128 文字超のとき [`SecuritiesError::InvalidInstrumentName`]、
/// 銘柄区分と通貨の組合せが V1 で扱えないとき
/// [`SecuritiesError::UnsupportedInstrumentCurrency`]。
pub fn validate_instrument(input: &NewSecuritiesInstrument) -> Result<(), SecuritiesError> {
    if !valid_text(&input.symbol, MAX_SYMBOL) || input.symbol.chars().any(char::is_whitespace) {
        return Err(SecuritiesError::InvalidSymbol(input.symbol.clone()));
    }
    if !valid_text(&input.name, MAX_INSTRUMENT_NAME) {
        return Err(SecuritiesError::InvalidInstrumentName(input.name.clone()));
    }
    if !input.kind.allows_currency(input.currency) {
        return Err(SecuritiesError::UnsupportedInstrumentCurrency {
            kind: input.kind.as_str(),
            currency: input.currency,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_kind_roundtrips_strings() {
        for kind in [
            AccountKind::General,
            AccountKind::SpecifiedWithholding,
            AccountKind::SpecifiedNoWithholding,
            AccountKind::Nisa,
        ] {
            assert_eq!(AccountKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(
            AccountKind::parse("specified_withholding"),
            Some(AccountKind::SpecifiedWithholding)
        );
        assert_eq!(AccountKind::parse("unknown"), None);
    }

    #[test]
    fn account_kind_capabilities() {
        assert!(AccountKind::Nisa.is_tax_exempt());
        assert!(!AccountKind::General.is_tax_exempt());
        assert!(AccountKind::SpecifiedWithholding.withholds_on_sale());
        assert!(!AccountKind::SpecifiedNoWithholding.withholds_on_sale());
        assert!(!AccountKind::General.withholds_on_sale());
        assert!(!AccountKind::Nisa.withholds_on_sale());
    }

    #[test]
    fn instrument_kind_roundtrips_strings() {
        for kind in [
            InstrumentKind::ListedStock,
            InstrumentKind::ForeignListedStock,
            InstrumentKind::MutualFund,
            InstrumentKind::Mmf,
        ] {
            assert_eq!(InstrumentKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(InstrumentKind::parse("unknown"), None);
    }

    #[test]
    fn instrument_kind_foreign_and_rsu() {
        assert!(InstrumentKind::ForeignListedStock.is_foreign());
        assert!(!InstrumentKind::ListedStock.is_foreign());
        assert!(!InstrumentKind::MutualFund.is_foreign());
        assert!(!InstrumentKind::Mmf.is_foreign());
        assert!(InstrumentKind::ListedStock.allows_rsu());
        assert!(InstrumentKind::ForeignListedStock.allows_rsu());
        assert!(!InstrumentKind::MutualFund.allows_rsu());
        assert!(!InstrumentKind::Mmf.allows_rsu());
    }

    #[test]
    fn instrument_kind_income_matrix() {
        let kinds = [
            InstrumentKind::ListedStock,
            InstrumentKind::ForeignListedStock,
            InstrumentKind::MutualFund,
            InstrumentKind::Mmf,
        ];
        let incomes = [
            IncomeKind::Dividend,
            IncomeKind::FundDistribution,
            IncomeKind::SpecialReturn,
            IncomeKind::Interest,
        ];
        for kind in kinds {
            for income in incomes {
                let expected = matches!(
                    (kind, income),
                    (
                        InstrumentKind::ListedStock | InstrumentKind::ForeignListedStock,
                        IncomeKind::Dividend
                    ) | (
                        InstrumentKind::MutualFund,
                        IncomeKind::FundDistribution | IncomeKind::SpecialReturn
                    ) | (InstrumentKind::Mmf, IncomeKind::Interest)
                );
                assert_eq!(
                    kind.allows_income(income),
                    expected,
                    "kind={} income={}",
                    kind.as_str(),
                    income.as_str()
                );
            }
        }
    }

    #[test]
    fn instrument_kind_currency_matrix() {
        assert!(InstrumentKind::ListedStock.allows_currency(Currency::Jpy));
        assert!(!InstrumentKind::ListedStock.allows_currency(Currency::Usd));
        assert!(InstrumentKind::ForeignListedStock.allows_currency(Currency::Usd));
        assert!(!InstrumentKind::ForeignListedStock.allows_currency(Currency::Jpy));
        assert!(InstrumentKind::MutualFund.allows_currency(Currency::Jpy));
        assert!(!InstrumentKind::MutualFund.allows_currency(Currency::Usd));
        assert!(InstrumentKind::Mmf.allows_currency(Currency::Jpy));
        assert!(InstrumentKind::Mmf.allows_currency(Currency::Usd));
    }

    #[test]
    fn transaction_kind_and_income_kind_roundtrip() {
        for kind in [
            TransactionKind::Buy,
            TransactionKind::Sell,
            TransactionKind::Redemption,
        ] {
            assert_eq!(TransactionKind::parse(kind.as_str()), Some(kind));
        }
        for kind in [
            IncomeKind::Dividend,
            IncomeKind::FundDistribution,
            IncomeKind::SpecialReturn,
            IncomeKind::Interest,
        ] {
            assert_eq!(IncomeKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(TransactionKind::parse("x"), None);
        assert_eq!(IncomeKind::parse("x"), None);
    }

    fn account(name: &str, broker: &str) -> NewSecuritiesAccount {
        NewSecuritiesAccount {
            name: name.to_owned(),
            broker: broker.to_owned(),
            kind: AccountKind::General,
        }
    }

    #[test]
    fn validate_account_accepts_and_rejects() {
        assert!(validate_account(&account("特定口座", "SBI証券")).is_ok());
        assert!(matches!(
            validate_account(&account("", "SBI証券")),
            Err(SecuritiesError::InvalidAccountName(_))
        ));
        assert!(matches!(
            validate_account(&account("   ", "SBI証券")),
            Err(SecuritiesError::InvalidAccountName(_))
        ));
        assert!(matches!(
            validate_account(&account(&"a".repeat(65), "SBI証券")),
            Err(SecuritiesError::InvalidAccountName(_))
        ));
        assert!(matches!(
            validate_account(&account("特定口座", "")),
            Err(SecuritiesError::InvalidBroker(_))
        ));
        assert!(validate_account(&account(&"a".repeat(64), &"b".repeat(64))).is_ok());
    }

    fn instrument(
        symbol: &str,
        kind: InstrumentKind,
        currency: Currency,
    ) -> NewSecuritiesInstrument {
        NewSecuritiesInstrument {
            symbol: symbol.to_owned(),
            name: "テスト銘柄".to_owned(),
            kind,
            currency,
        }
    }

    #[test]
    fn validate_instrument_accepts_and_rejects() {
        assert!(
            validate_instrument(&instrument(
                "VT",
                InstrumentKind::ForeignListedStock,
                Currency::Usd
            ))
            .is_ok()
        );
        assert!(
            validate_instrument(&instrument(
                "1234",
                InstrumentKind::ListedStock,
                Currency::Jpy
            ))
            .is_ok()
        );
        assert!(
            validate_instrument(&instrument("MUFG-MMF", InstrumentKind::Mmf, Currency::Usd))
                .is_ok()
        );
        assert!(matches!(
            validate_instrument(&instrument("", InstrumentKind::ListedStock, Currency::Jpy)),
            Err(SecuritiesError::InvalidSymbol(_))
        ));
        assert!(matches!(
            validate_instrument(&instrument(
                "VT X",
                InstrumentKind::ForeignListedStock,
                Currency::Usd
            )),
            Err(SecuritiesError::InvalidSymbol(_))
        ));
        assert!(matches!(
            validate_instrument(&instrument(
                &"X".repeat(33),
                InstrumentKind::ListedStock,
                Currency::Jpy
            )),
            Err(SecuritiesError::InvalidSymbol(_))
        ));
        assert!(matches!(
            validate_instrument(&instrument(
                "VT",
                InstrumentKind::ForeignListedStock,
                Currency::Jpy
            )),
            Err(SecuritiesError::UnsupportedInstrumentCurrency { .. })
        ));
        assert!(matches!(
            validate_instrument(&instrument(
                "7203",
                InstrumentKind::ListedStock,
                Currency::Usd
            )),
            Err(SecuritiesError::UnsupportedInstrumentCurrency { .. })
        ));
        let mut bad_name = instrument("7203", InstrumentKind::ListedStock, Currency::Jpy);
        bad_name.name = "   ".to_owned();
        assert!(matches!(
            validate_instrument(&bad_name),
            Err(SecuritiesError::InvalidInstrumentName(_))
        ));
    }
}
