use super::*;
use crate::TaxYear;

fn rules(year: i32) -> &'static TaxRules {
    TaxRules::for_year(TaxYear::new(year).unwrap()).unwrap()
}

fn no_life_insurance() -> LifeInsurancePaid {
    LifeInsurancePaid {
        general_new: Yen::ZERO,
        general_old: Yen::ZERO,
        medical_care: Yen::ZERO,
        pension_new: Yen::ZERO,
        pension_old: Yen::ZERO,
    }
}

#[test]
fn reiwa7_basic_deduction_boundaries() {
    let rules = rules(2025);
    let cases = [
        (0, 950_000),
        (1_320_000, 950_000),
        (1_320_001, 880_000),
        (3_360_000, 880_000),
        (3_360_001, 680_000),
        (4_890_000, 680_000),
        (4_890_001, 630_000),
        (6_550_000, 630_000),
        (6_550_001, 580_000),
        (23_500_000, 580_000),
        (23_500_001, 480_000),
        (24_000_000, 480_000),
        (24_000_001, 320_000),
        (24_500_000, 320_000),
        (24_500_001, 160_000),
        (25_000_000, 160_000),
        (25_000_001, 0),
    ];
    for (income, expected) in cases {
        assert_eq!(
            rules.basic_deduction(Yen::new(income)),
            Yen::new(expected),
            "income {income}"
        );
    }
}

#[test]
fn reiwa8_basic_deduction_boundaries() {
    let rules = rules(2026);
    let cases = [
        (0, 1_040_000),
        (4_890_000, 1_040_000),
        (4_890_001, 670_000),
        (6_550_000, 670_000),
        (6_550_001, 620_000),
        (23_500_000, 620_000),
        (23_500_001, 480_000),
        (24_000_000, 480_000),
        (24_000_001, 320_000),
        (24_500_000, 320_000),
        (24_500_001, 160_000),
        (25_000_000, 160_000),
        (25_000_001, 0),
    ];
    for (income, expected) in cases {
        assert_eq!(
            rules.basic_deduction(Yen::new(income)),
            Yen::new(expected),
            "income {income}"
        );
    }
}

#[test]
fn life_insurance_new_contract_boundaries() {
    let rules = rules(2025);
    let cases = [
        (0, 0),
        (20_000, 20_000),
        (20_001, 20_001),
        (20_002, 20_001),
        (40_000, 30_000),
        (40_001, 30_001),
        (80_000, 40_000),
        (100_000, 40_000),
    ];
    for (paid, expected) in cases {
        let mut paid_struct = no_life_insurance();
        paid_struct.general_new = Yen::new(paid);
        assert_eq!(
            rules
                .life_insurance_deduction(&paid_struct, LifeInsuranceSpecial::None)
                .unwrap(),
            Yen::new(expected),
            "paid {paid}"
        );
    }
}

#[test]
fn life_insurance_old_contract_boundaries() {
    let rules = rules(2025);
    let cases = [
        (0, 0),
        (25_000, 25_000),
        (50_000, 37_500),
        (50_001, 37_501),
        (100_000, 50_000),
        (200_000, 50_000),
    ];
    for (paid, expected) in cases {
        let mut paid_struct = no_life_insurance();
        paid_struct.general_old = Yen::new(paid);
        assert_eq!(
            rules
                .life_insurance_deduction(&paid_struct, LifeInsuranceSpecial::None)
                .unwrap(),
            Yen::new(expected),
            "paid {paid}"
        );
    }
}

#[test]
fn life_insurance_chooses_larger_of_combined_and_old_only() {
    let rules = rules(2025);
    // 新 80,000 -> 40,000、旧 100,000 -> 50,000。合算上限 40,000 より旧のみ 50,000 が大きい。
    let mut paid = no_life_insurance();
    paid.general_new = Yen::new(80_000);
    paid.general_old = Yen::new(100_000);
    assert_eq!(
        rules
            .life_insurance_deduction(&paid, LifeInsuranceSpecial::None)
            .unwrap(),
        Yen::new(50_000)
    );
    // 新 40,000 -> 30,000、旧 50,000 -> 37,500。合算 67,500 は上限 40,000。
    paid.general_new = Yen::new(40_000);
    paid.general_old = Yen::new(50_000);
    assert_eq!(
        rules
            .life_insurance_deduction(&paid, LifeInsuranceSpecial::None)
            .unwrap(),
        Yen::new(40_000)
    );
}

#[test]
fn life_insurance_total_cap_is_120000() {
    let rules = rules(2025);
    let mut paid = no_life_insurance();
    paid.general_old = Yen::new(100_000);
    paid.medical_care = Yen::new(80_000);
    paid.pension_old = Yen::new(100_000);
    assert_eq!(
        rules
            .life_insurance_deduction(&paid, LifeInsuranceSpecial::None)
            .unwrap(),
        Yen::new(120_000)
    );
}

#[test]
fn reiwa8_childcare_special_expands_general_new() {
    let rules = rules(2026);
    let cases = [
        (30_000, 30_000),
        (60_000, 45_000),
        (120_000, 60_000),
        (120_001, 60_000),
    ];
    for (paid, expected) in cases {
        let mut paid_struct = no_life_insurance();
        paid_struct.general_new = Yen::new(paid);
        assert_eq!(
            rules
                .life_insurance_deduction(&paid_struct, LifeInsuranceSpecial::DependentUnder23)
                .unwrap(),
            Yen::new(expected),
            "paid {paid}"
        );
    }
}

#[test]
fn reiwa8_childcare_special_combines_new_and_old() {
    let rules = rules(2026);
    // 新 120,000 -> 60,000（特例）、旧 70,000 -> 35,000。合算は 60,000 で頭打ち。
    let mut paid = no_life_insurance();
    paid.general_new = Yen::new(120_000);
    paid.general_old = Yen::new(70_000);
    assert_eq!(
        rules
            .life_insurance_deduction(&paid, LifeInsuranceSpecial::DependentUnder23)
            .unwrap(),
        Yen::new(60_000)
    );
}

#[test]
fn reiwa8_childcare_special_does_not_apply_to_old_only() {
    let rules = rules(2026);
    let mut paid = no_life_insurance();
    paid.general_old = Yen::new(100_000);
    assert_eq!(
        rules
            .life_insurance_deduction(&paid, LifeInsuranceSpecial::DependentUnder23)
            .unwrap(),
        Yen::new(50_000)
    );
}

#[test]
fn reiwa7_ignores_childcare_special() {
    let rules = rules(2025);
    let mut paid = no_life_insurance();
    paid.general_new = Yen::new(120_000);
    assert_eq!(
        rules
            .life_insurance_deduction(&paid, LifeInsuranceSpecial::DependentUnder23)
            .unwrap(),
        Yen::new(40_000)
    );
}

#[test]
fn life_insurance_rejects_negative_paid() {
    let rules = rules(2025);
    let mut paid = no_life_insurance();
    paid.general_new = Yen::new(-1);
    assert_eq!(
        rules
            .life_insurance_deduction(&paid, LifeInsuranceSpecial::None)
            .unwrap_err(),
        TaxError::NegativeAmount {
            field: "life_insurance.general_new",
            value: Yen::new(-1)
        }
    );
}

#[test]
fn earthquake_boundaries() {
    let cases = [
        (0, 0, 0),
        (50_000, 0, 50_000),
        (60_000, 0, 50_000),
        (0, 10_000, 10_000),
        (0, 10_001, 10_001),
        (0, 20_000, 15_000),
        (0, 20_001, 15_000),
        (40_000, 10_000, 50_000),
        (40_000, 20_000, 50_000),
        (60_000, 100_000, 50_000),
    ];
    for (earthquake, old, expected) in cases {
        assert_eq!(
            earthquake_deduction(Yen::new(earthquake), Yen::new(old)).unwrap(),
            Yen::new(expected),
            "earthquake {earthquake} old {old}"
        );
    }
}

fn medical(
    expenses: i64,
    reimbursed: i64,
    self_expenses: i64,
    method: MedicalMethod,
) -> MedicalExpenseInput {
    MedicalExpenseInput {
        expenses: Yen::new(expenses),
        reimbursed: Yen::new(reimbursed),
        self_medication_expenses: Yen::new(self_expenses),
        self_medication_eligible: false,
        method,
    }
}

#[test]
fn medical_normal_boundaries() {
    let input = medical(300_000, 0, 0, MedicalMethod::Normal);
    // 所得 4,000,000 の 5% = 200,000 -> 下限 100,000。
    assert_eq!(
        medical_deduction(Yen::new(4_000_000), &input).unwrap(),
        Yen::new(200_000)
    );
    // 所得 1,000,000 の 5% = 50,000。
    assert_eq!(
        medical_deduction(Yen::new(1_000_000), &input).unwrap(),
        Yen::new(250_000)
    );
    // 所得 1,400,000・支払 90,000・補てん 10,000: 80,000 - 70,000 = 10,000。
    let low = medical(90_000, 10_000, 0, MedicalMethod::Normal);
    assert_eq!(
        medical_deduction(Yen::new(1_400_000), &low).unwrap(),
        Yen::new(10_000)
    );
    // 所得 0 は下限 0。
    assert_eq!(
        medical_deduction(Yen::ZERO, &input).unwrap(),
        Yen::new(300_000)
    );
    // 上限 2,000,000。
    let high = medical(3_000_000, 0, 0, MedicalMethod::Normal);
    assert_eq!(
        medical_deduction(Yen::ZERO, &high).unwrap(),
        Yen::new(2_000_000)
    );
    // 補てん額が支払額を超えると 0。
    let covered = medical(100_000, 200_000, 0, MedicalMethod::Normal);
    assert_eq!(
        medical_deduction(Yen::new(4_000_000), &covered).unwrap(),
        Yen::ZERO
    );
}

#[test]
fn medical_self_medication_boundaries() {
    let cases = [
        (12_000, 0),
        (50_000, 38_000),
        (100_000, 88_000),
        (200_000, 88_000),
    ];
    for (expenses, expected) in cases {
        let mut input = medical(0, 0, expenses, MedicalMethod::SelfMedication);
        input.self_medication_eligible = true;
        assert_eq!(
            medical_deduction(Yen::new(4_000_000), &input).unwrap(),
            Yen::new(expected),
            "expenses {expenses}"
        );
    }
    let ineligible = medical(0, 0, 100_000, MedicalMethod::SelfMedication);
    assert_eq!(
        medical_deduction(Yen::new(4_000_000), &ineligible).unwrap(),
        Yen::ZERO
    );
}

#[test]
fn medical_auto_chooses_larger() {
    // 通常 0、セルフ 88,000 -> 88,000。
    let mut input = medical(100_000, 0, 100_000, MedicalMethod::Auto);
    input.self_medication_eligible = true;
    assert_eq!(
        medical_deduction(Yen::new(4_000_000), &input).unwrap(),
        Yen::new(88_000)
    );
    // 通常 200,000、セルフ 0 -> 200,000。
    let mut input = medical(300_000, 0, 0, MedicalMethod::Auto);
    input.self_medication_eligible = true;
    assert_eq!(
        medical_deduction(Yen::new(4_000_000), &input).unwrap(),
        Yen::new(200_000)
    );
    // 通常を指定するとセルフは使わない。
    let mut input = medical(100_000, 0, 100_000, MedicalMethod::Normal);
    input.self_medication_eligible = true;
    assert_eq!(
        medical_deduction(Yen::new(4_000_000), &input).unwrap(),
        Yen::ZERO
    );
}

#[test]
fn donation_boundaries() {
    assert_eq!(
        donation_deduction(Yen::new(4_350_000), Yen::new(2_000)).unwrap(),
        Yen::ZERO
    );
    assert_eq!(
        donation_deduction(Yen::new(4_350_000), Yen::new(1_000)).unwrap(),
        Yen::ZERO
    );
    assert_eq!(
        donation_deduction(Yen::new(4_350_000), Yen::new(50_000)).unwrap(),
        Yen::new(48_000)
    );
    // 所得 100,000 の 40% = 40,000 が上限。
    assert_eq!(
        donation_deduction(Yen::new(100_000), Yen::new(1_000_000)).unwrap(),
        Yen::new(40_000)
    );
    assert_eq!(
        donation_deduction(Yen::ZERO, Yen::new(50_000)).unwrap(),
        Yen::ZERO
    );
}
