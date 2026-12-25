//! 消費税・地方消費税の計算（令和7年分・令和8年分）。
//!
//! 2割特例（インボイス制度の小規模事業者負担軽減措置）、簡易課税制度（第1〜6種）、
//! 本則課税（割戻し計算）を純粋関数として計算する。
//!
//! - 課税標準額: 税率ごとに 1,000 円未満切捨て（国税通則法第119条）
//! - 国税消費税額: 標準 7.8% / 軽減 6.24%、納付税額は 100 円未満切捨て（還付は負値のまま）
//! - 地方消費税額: 国税消費税額 × 22 / 78、納付税額は 100 円未満切捨て（還付は負値のまま）

use serde::{Deserialize, Serialize};

use crate::tax::{TaxError, ensure_non_negative};
use crate::{SourceRef, TaxYear, Yen, floor_to, mul_div_floor};

const CHECKED_DATE: &str = "2026-12-25";

const DISCLAIMER: &str = "本計算は概算であり、税務判断を代替しません。確定申告前に最新の法令・公表資料と照合してください。";

const SOURCES: &[SourceRef] = &[
    SourceRef {
        law: "国税庁 No.6351「納付税額の計算のしかた」",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shohi/6351.htm",
        checked: CHECKED_DATE,
    },
    SourceRef {
        law: "国税庁 No.6505「簡易課税制度」",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shohi/6505.htm",
        checked: CHECKED_DATE,
    },
    SourceRef {
        law: "国税庁 No.6509「簡易課税制度の事業区分」",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shohi/6509.htm",
        checked: CHECKED_DATE,
    },
    SourceRef {
        law: "国税庁「インボイス制度 2割特例」",
        url: "https://www.nta.go.jp/publication/pamph/shohi/kaisei/202304/01.htm",
        checked: CHECKED_DATE,
    },
    SourceRef {
        law: "国税通則法 第119条（課税標準額・税額の端数計算）",
        url: "https://laws.e-gov.go.jp/law/337AC0000000066",
        checked: CHECKED_DATE,
    },
];

/// 消費税の計算方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ConsumptionMethod {
    /// 2割特例（インボイス制度の小規模事業者負担軽減措置）。
    TwoWariSpecial,
    /// 簡易課税制度（みなし仕入率）。
    Simplified,
    /// 本則課税（割戻し計算）。
    Standard,
}

impl ConsumptionMethod {
    /// `snake_case` 表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TwoWariSpecial => "two_wari_special",
            Self::Simplified => "simplified",
            Self::Standard => "standard",
        }
    }

    /// `snake_case` 表現から引く。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "two_wari_special" => Some(Self::TwoWariSpecial),
            "simplified" => Some(Self::Simplified),
            "standard" => Some(Self::Standard),
            _ => None,
        }
    }
}

/// 簡易課税制度の事業区分（国税庁 No.6509）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SimplifiedBusinessClass {
    /// 第1種事業（卸売業）: みなし仕入率 90%。
    Class1,
    /// 第2種事業（小売業等）: みなし仕入率 80%。
    Class2,
    /// 第3種事業（製造業・建設業等）: みなし仕入率 70%。
    Class3,
    /// 第4種事業（飲食店業・その他）: みなし仕入率 60%。
    Class4,
    /// 第5種事業（サービス業・情報通信業等）: みなし仕入率 50%。
    Class5,
    /// 第6種事業（不動産業）: みなし仕入率 40%。
    Class6,
}

impl SimplifiedBusinessClass {
    /// みなし仕入率（百分率）。
    #[must_use]
    pub const fn deemed_rate_percent(self) -> i64 {
        match self {
            Self::Class1 => 90,
            Self::Class2 => 80,
            Self::Class3 => 70,
            Self::Class4 => 60,
            Self::Class5 => 50,
            Self::Class6 => 40,
        }
    }
}

/// 簡易課税における事業区分別の課税売上（税込）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimplifiedSaleInput {
    /// 事業区分（第1〜6種）。
    pub class: SimplifiedBusinessClass,
    /// 標準税率 10% 対象の税込売上。
    pub standard_sales_tax_included: Yen,
    /// 軽減税率 8% 対象の税込売上。
    pub reduced_sales_tax_included: Yen,
}

/// 消費税計算の入力。金額はすべて年額・円・0 以上。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsumptionTaxInput {
    /// 対象年分（2025 / 2026 のみ対応）。
    pub tax_year: TaxYear,
    /// 計算方式。
    pub method: ConsumptionMethod,
    /// 標準税率 10% 対象の税込課税売上（`TwoWariSpecial` / `Standard` で使用）。
    pub standard_sales_tax_included: Yen,
    /// 軽減税率 8% 対象の税込課税売上（`TwoWariSpecial` / `Standard` で使用）。
    pub reduced_sales_tax_included: Yen,
    /// 標準税率 10% 対象の税込課税仕入（`Standard` で使用）。
    pub standard_purchases_tax_included: Yen,
    /// 軽減税率 8% 対象の税込課税仕入（`Standard` で使用）。
    pub reduced_purchases_tax_included: Yen,
    /// 簡易課税の事業区分別売上（`Simplified` で使用）。
    pub simplified_sales: Vec<SimplifiedSaleInput>,
    /// 既納付の中間納付税額（国税分）。
    pub interim_national_tax: Yen,
    /// 既納付の中間納付税額（地方消費税分）。
    pub interim_local_tax: Yen,
}

/// 消費税・地方消費税の計算結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConsumptionTaxResult {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// 適用した計算方式。
    pub method: ConsumptionMethod,
    /// 標準税率 10% の課税標準額（1,000 円未満切捨て）。
    pub standard_taxable_base: Yen,
    /// 軽減税率 8% の課税標準額（1,000 円未満切捨て）。
    pub reduced_taxable_base: Yen,
    /// 売上に係る国税消費税額（7.8% / 6.24%）。
    pub output_national_tax: Yen,
    /// 控除対象仕入税額（国税分）。
    pub input_credit_national_tax: Yen,
    /// 差引国税消費税額（正は 100 円未満切捨て、負は還付）。
    pub national_tax_due: Yen,
    /// 地方消費税額（国税 × 22 / 78、正は 100 円未満切捨て、負は還付）。
    pub local_tax_due: Yen,
    /// 中間納付税額（国税分）。
    pub interim_national_tax: Yen,
    /// 中間納付税額（地方消費税分）。
    pub interim_local_tax: Yen,
    /// 中間納付差引後の納付/還付額（国税分、正は 100 円未満切捨て）。
    pub filing_national_tax: Yen,
    /// 中間納付差引後の納付/還付額（地方消費税分、正は 100 円未満切捨て）。
    pub filing_local_tax: Yen,
    /// 国税と地方消費税の合計納付/還付額（正 = 納付、負 = 還付）。
    pub total_filing_tax: Yen,
    /// 根拠出典。
    pub sources: Vec<SourceRef>,
    /// 計算前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: &'static str,
}

fn ensure_supported_year(year: TaxYear) -> Result<(), TaxError> {
    match year.year() {
        2025 | 2026 => Ok(()),
        other => Err(TaxError::UnsupportedTaxYear(other)),
    }
}

fn taxable_base_1000(tax_included: Yen, divisor: i64) -> Result<Yen, TaxError> {
    let excluded = mul_div_floor(tax_included, 100, divisor)?;
    Ok(floor_to(excluded, 1_000)?)
}

fn output_tax_for_bases(standard_base: Yen, reduced_base: Yen) -> Result<Yen, TaxError> {
    let standard = mul_div_floor(standard_base, 78, 1_000)?;
    let reduced = mul_div_floor(reduced_base, 624, 10_000)?;
    Ok(standard.checked_add(reduced)?)
}

fn round_due_tax(raw: Yen) -> Result<Yen, TaxError> {
    if raw > Yen::ZERO {
        Ok(floor_to(raw, 100)?)
    } else {
        Ok(raw)
    }
}

fn local_tax_from_national(national_due: Yen) -> Result<Yen, TaxError> {
    if national_due >= Yen::ZERO {
        let raw = mul_div_floor(national_due, 22, 78)?;
        round_due_tax(raw)
    } else {
        let abs = Yen::ZERO.checked_sub(national_due)?;
        let raw = mul_div_floor(abs, 22, 78)?;
        Ok(Yen::ZERO.checked_sub(raw)?)
    }
}

fn validate_input(input: &ConsumptionTaxInput) -> Result<(), TaxError> {
    ensure_supported_year(input.tax_year)?;
    ensure_non_negative(
        "standard_sales_tax_included",
        input.standard_sales_tax_included,
    )?;
    ensure_non_negative(
        "reduced_sales_tax_included",
        input.reduced_sales_tax_included,
    )?;
    ensure_non_negative(
        "standard_purchases_tax_included",
        input.standard_purchases_tax_included,
    )?;
    ensure_non_negative(
        "reduced_purchases_tax_included",
        input.reduced_purchases_tax_included,
    )?;
    ensure_non_negative("interim_national_tax", input.interim_national_tax)?;
    ensure_non_negative("interim_local_tax", input.interim_local_tax)?;
    for row in &input.simplified_sales {
        ensure_non_negative(
            "simplified_sales.standard_sales_tax_included",
            row.standard_sales_tax_included,
        )?;
        ensure_non_negative(
            "simplified_sales.reduced_sales_tax_included",
            row.reduced_sales_tax_included,
        )?;
    }
    Ok(())
}

/// 消費税・地方消費税の納付/還付額を計算する。
///
/// 課税標準額は 1,000 円未満切捨て、納付税額は 100 円未満切捨て（還付は負値のまま）。
///
/// # Errors
///
/// 未対応年分（2025 / 2026 以外）、負の入力、オーバーフロー。
pub fn calculate_consumption_tax(
    input: &ConsumptionTaxInput,
) -> Result<ConsumptionTaxResult, TaxError> {
    validate_input(input)?;

    let (standard_sales, reduced_sales) = match input.method {
        ConsumptionMethod::Simplified => {
            let std_sum = Yen::checked_sum(
                input
                    .simplified_sales
                    .iter()
                    .map(|row| row.standard_sales_tax_included),
            )?;
            let red_sum = Yen::checked_sum(
                input
                    .simplified_sales
                    .iter()
                    .map(|row| row.reduced_sales_tax_included),
            )?;
            (std_sum, red_sum)
        }
        ConsumptionMethod::TwoWariSpecial | ConsumptionMethod::Standard => (
            input.standard_sales_tax_included,
            input.reduced_sales_tax_included,
        ),
    };

    let standard_taxable_base = taxable_base_1000(standard_sales, 110)?;
    let reduced_taxable_base = taxable_base_1000(reduced_sales, 108)?;
    let output_national_tax = output_tax_for_bases(standard_taxable_base, reduced_taxable_base)?;

    let mut assumptions = vec![
        format!("対象年分: {} 年分", input.tax_year.year()),
        "課税標準額は税率別に 1,000 円未満切捨て、納付税額は 100 円未満切捨て（還付は負値のまま）"
            .to_owned(),
        "地方消費税額は国税消費税額 × 22 / 78 で算出（納付は 100 円未満切捨て）".to_owned(),
    ];

    let input_credit_national_tax = match input.method {
        ConsumptionMethod::TwoWariSpecial => {
            assumptions.push(
                "2割特例を適用（売上に係る国税消費税額の 80% を仕入税額控除として控除）".to_owned(),
            );
            mul_div_floor(output_national_tax, 80, 100)?
        }
        ConsumptionMethod::Simplified => {
            assumptions.push(
                "簡易課税制度を適用（事業区分別売上税額にみなし仕入率を乗じて算出。75%ルール等の特例は対象外）"
                    .to_owned(),
            );
            let mut credit = Yen::ZERO;
            for row in &input.simplified_sales {
                let row_std_base = taxable_base_1000(row.standard_sales_tax_included, 110)?;
                let row_red_base = taxable_base_1000(row.reduced_sales_tax_included, 108)?;
                let row_output = output_tax_for_bases(row_std_base, row_red_base)?;
                let row_credit = mul_div_floor(row_output, row.class.deemed_rate_percent(), 100)?;
                credit = credit.checked_add(row_credit)?;
            }
            credit
        }
        ConsumptionMethod::Standard => {
            assumptions.push(
                "本則課税（割戻し計算・全額控除前提）を適用。インボイス積上げ計算・課税売上割合按分は対象外"
                    .to_owned(),
            );
            let std_credit = mul_div_floor(input.standard_purchases_tax_included, 78, 1_100)?;
            let red_credit = mul_div_floor(input.reduced_purchases_tax_included, 624, 10_800)?;
            std_credit.checked_add(red_credit)?
        }
    };

    let raw_national = output_national_tax.checked_sub(input_credit_national_tax)?;
    let national_tax_due = round_due_tax(raw_national)?;
    let local_tax_due = local_tax_from_national(national_tax_due)?;

    let filing_national_tax =
        round_due_tax(national_tax_due.checked_sub(input.interim_national_tax)?)?;
    let filing_local_tax = round_due_tax(local_tax_due.checked_sub(input.interim_local_tax)?)?;
    let total_filing_tax = filing_national_tax.checked_add(filing_local_tax)?;

    Ok(ConsumptionTaxResult {
        tax_year: input.tax_year,
        method: input.method,
        standard_taxable_base,
        reduced_taxable_base,
        output_national_tax,
        input_credit_national_tax,
        national_tax_due,
        local_tax_due,
        interim_national_tax: input.interim_national_tax,
        interim_local_tax: input.interim_local_tax,
        filing_national_tax,
        filing_local_tax,
        total_filing_tax,
        sources: SOURCES.to_vec(),
        assumptions,
        disclaimer: DISCLAIMER,
    })
}

#[cfg(test)]
mod tests;
