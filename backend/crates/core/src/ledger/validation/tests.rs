use super::*;
use crate::IsoDate;
use crate::ledger::AccountCategory;
use crate::ledger::TaxCategory;

fn accounts() -> Vec<Account> {
    vec![
        Account::new("1001", "現金", AccountCategory::Asset).unwrap(),
        Account::new("4001", "売上", AccountCategory::Revenue).unwrap(),
    ]
}

fn input() -> NewJournal {
    NewJournal {
        date: IsoDate::new("2025-03-15").unwrap(),
        description: "売上入金".to_owned(),
        counterparty: Some("株式会社A".to_owned()),
        source: "manual".to_owned(),
        lines: vec![
            JournalLine {
                side: Side::Debit,
                account_code: "1001".to_owned(),
                amount: Yen::new(110_000),
                tax_category: TaxCategory::OutOfScope,
            },
            JournalLine {
                side: Side::Credit,
                account_code: "4001".to_owned(),
                amount: Yen::new(110_000),
                tax_category: TaxCategory::TaxableSale10,
            },
        ],
    }
}

#[test]
fn accepts_valid_journal() {
    let validated = validate_journal(&input(), &accounts()).unwrap();
    assert_eq!(validated.fiscal_year.year(), 2025);
    assert_eq!(validated.content_hash.len(), 64);
}

#[test]
fn rejects_unbalanced() {
    let mut bad = input();
    bad.lines[0].amount = Yen::new(100_000);
    assert!(matches!(
        validate_journal(&bad, &accounts()),
        Err(LedgerError::Unbalanced { .. })
    ));
}

#[test]
fn rejects_too_few_lines() {
    let mut bad = input();
    bad.lines.truncate(1);
    assert!(matches!(
        validate_journal(&bad, &accounts()),
        Err(LedgerError::TooFewLines(1))
    ));
}

#[test]
fn rejects_non_positive_and_unknown_account() {
    let mut zero = input();
    zero.lines[0].amount = Yen::ZERO;
    assert!(matches!(
        validate_journal(&zero, &accounts()),
        Err(LedgerError::NonPositiveAmount(_))
    ));

    let mut unknown = input();
    unknown.lines[0].account_code = "9999".to_owned();
    assert!(matches!(
        validate_journal(&unknown, &accounts()),
        Err(LedgerError::AccountNotFound(_))
    ));
}

#[test]
fn rejects_invalid_fields() {
    let mut empty_description = input();
    empty_description.description = "   ".to_owned();
    assert!(matches!(
        validate_journal(&empty_description, &accounts()),
        Err(LedgerError::InvalidDescription)
    ));

    let mut empty_counterparty = input();
    empty_counterparty.counterparty = Some(String::new());
    assert!(matches!(
        validate_journal(&empty_counterparty, &accounts()),
        Err(LedgerError::InvalidCounterparty)
    ));

    let mut empty_source = input();
    empty_source.source = String::new();
    assert!(matches!(
        validate_journal(&empty_source, &accounts()),
        Err(LedgerError::InvalidSource)
    ));
}

#[test]
fn hash_is_order_independent_for_lines() {
    let original = input();
    let mut swapped = input();
    swapped.lines.reverse();
    assert_eq!(
        compute_content_hash(&original),
        compute_content_hash(&swapped)
    );
}

#[test]
fn hash_ignores_source_and_changes_with_content() {
    let original = input();
    let mut changed_source = input();
    changed_source.source = "import:csv".to_owned();
    assert_eq!(
        compute_content_hash(&original),
        compute_content_hash(&changed_source)
    );

    let mut changed_amount = input();
    changed_amount.lines[0].amount = Yen::new(110_001);
    changed_amount.lines[1].amount = Yen::new(110_001);
    assert_ne!(
        compute_content_hash(&original),
        compute_content_hash(&changed_amount)
    );

    let mut changed_desc = input();
    changed_desc.description = "売上入金2".to_owned();
    assert_ne!(
        compute_content_hash(&original),
        compute_content_hash(&changed_desc)
    );

    let mut changed_tax = input();
    changed_tax.lines[1].tax_category = TaxCategory::TaxableSale8;
    assert_ne!(
        compute_content_hash(&original),
        compute_content_hash(&changed_tax)
    );
}

#[test]
fn hash_is_64_hex_chars() {
    let hash = compute_content_hash(&input());
    assert_eq!(hash.len(), 64);
    assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(hash.bytes().all(|b| !b.is_ascii_uppercase()));
}
