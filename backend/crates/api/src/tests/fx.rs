//! 為替レート API の統合テスト。

use choai_core::{
    Currency, FxAmount, FxRate, FxRounding, IsoDate, NewFxRate, RateKind, RateOrigin,
    convert_to_jpy,
};
use serde_json::{Value, json};

use super::{authed, call};

fn rate_body(rate_date: &str, kind: &str, source: &str, numerator: i64) -> Value {
    json!({
        "rate_date": rate_date,
        "base": "USD",
        "quote": "JPY",
        "kind": kind,
        "numerator": numerator,
        "denominator": 1,
        "source": source,
        "origin": "manual",
        "acquired_on": rate_date
    })
}

fn iso(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn core_rate(numerator: i64) -> FxRate {
    FxRate::new(NewFxRate {
        rate_date: iso("2025-05-30"),
        base: Currency::Usd,
        quote: Currency::Jpy,
        kind: RateKind::Ttm,
        numerator,
        denominator: 1,
        source: "manual".to_owned(),
        origin: RateOrigin::Manual,
        acquired_on: iso("2025-05-30"),
        verified_on: None,
    })
    .unwrap()
}

#[tokio::test]
async fn filing_fx_backup_endpoints_require_auth() {
    let app = super::setup();
    for (method, uri, body) in [
        ("POST", "/v1/filing/mapping", Some(json!({}))),
        ("GET", "/v1/fx/rates", None),
        ("POST", "/v1/fx/rates", Some(json!({}))),
        (
            "GET",
            "/v1/fx/rates/lookup?date=2025-06-02&kind=ttm&source=manual",
            None,
        ),
        ("POST", "/v1/fx/convert", Some(json!({}))),
        ("POST", "/v1/backup", Some(json!({}))),
        ("GET", "/v1/export/json", None),
        ("GET", "/v1/export/csv?table=accounts", None),
    ] {
        let (status, _, response) = call(&app.app, method, uri, None, body).await;
        assert_eq!(status, 401, "{method} {uri}");
        assert_eq!(response["error"]["code"], json!("unauthorized"));
    }
}

#[tokio::test]
async fn fx_rate_register_list_lookup_convert() {
    let app = super::setup();
    let body = rate_body("2025-05-30", "ttm", "manual", 150);

    let (status, _, created) = authed(&app.app, "POST", "/v1/fx/rates", Some(body.clone())).await;
    assert_eq!(status, 201, "body: {created}");
    assert_eq!(created["numerator"], json!(150));
    assert_eq!(created["kind"], json!("ttm"));
    assert_eq!(created["base"], json!("USD"));

    // 同一内容は 200。
    let (status, _, unchanged) = authed(&app.app, "POST", "/v1/fx/rates", Some(body.clone())).await;
    assert_eq!(status, 200);
    assert_eq!(unchanged, created);

    // 同一キーで内容が異なれば 409。
    let (status, _, conflict) = authed(
        &app.app,
        "POST",
        "/v1/fx/rates",
        Some(rate_body("2025-05-30", "ttm", "manual", 151)),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(conflict["error"]["code"], json!("conflict"));

    let (status, _, list) = authed(&app.app, "GET", "/v1/fx/rates", None).await;
    assert_eq!(status, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["numerator"], json!(150));

    // 要求日以前へフォールバック。
    let (status, _, lookup) = authed(
        &app.app,
        "GET",
        "/v1/fx/rates/lookup?date=2025-06-02&kind=ttm&source=manual",
        None,
    )
    .await;
    assert_eq!(status, 200, "body: {lookup}");
    assert_eq!(lookup["requested_date"], json!("2025-06-02"));
    assert_eq!(lookup["used_date"], json!("2025-05-30"));
    assert_eq!(lookup["shifted"], json!(true));
    assert_eq!(lookup["rate"]["numerator"], json!(150));

    // 円換算（floor / ceil）。
    let rate = core_rate(150);
    for (rounding, expected) in [("floor", FxRounding::Floor), ("ceil", FxRounding::Ceil)] {
        let expected_yen = convert_to_jpy(&rate, FxAmount::new(Currency::Usd, 101), expected)
            .unwrap()
            .as_i64();
        let (status, _, converted) = authed(
            &app.app,
            "POST",
            "/v1/fx/convert",
            Some(json!({
                "amount_minor": 101,
                "currency": "USD",
                "date": "2025-06-02",
                "kind": "ttm",
                "source": "manual",
                "rounding": rounding
            })),
        )
        .await;
        assert_eq!(status, 200, "body: {converted}");
        assert_eq!(converted["yen"], json!(expected_yen));
        assert_eq!(converted["lookup"]["used_date"], json!("2025-05-30"));
    }
    assert_eq!(
        convert_to_jpy(&rate, FxAmount::new(Currency::Usd, 101), FxRounding::Floor)
            .unwrap()
            .as_i64(),
        151
    );
    assert_eq!(
        convert_to_jpy(&rate, FxAmount::new(Currency::Usd, 101), FxRounding::Ceil)
            .unwrap()
            .as_i64(),
        152
    );
}

#[tokio::test]
async fn fx_validation_errors() {
    let app = super::setup();
    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/fx/rates",
        Some(rate_body("2025-05-30", "ttm", "manual", 150)),
    )
    .await;
    assert_eq!(status, 201);

    // 該当レートなし → 422。
    let (status, _, body) = authed(
        &app.app,
        "GET",
        "/v1/fx/rates/lookup?date=2025-05-01&kind=ttm&source=manual",
        None,
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["code"], json!("validation_error"));

    // 欠落・不正クエリ → 400。
    for uri in [
        "/v1/fx/rates/lookup?kind=ttm&source=manual",
        "/v1/fx/rates/lookup?date=2025-06-02&kind=wat&source=manual",
        "/v1/fx/rates/lookup?date=2025-13-40&kind=ttm&source=manual",
        "/v1/fx/rates/lookup?date=2025-06-02&kind=ttm&source=",
    ] {
        let (status, _, body) = authed(&app.app, "GET", uri, None).await;
        assert_eq!(status, 400, "{uri}: {body}");
        assert_eq!(body["error"]["code"], json!("invalid_request"));
    }

    // 変換の入力検証 → 400。
    for body in [
        json!({
            "amount_minor": 100, "currency": "JPY", "date": "2025-06-02",
            "kind": "ttm", "source": "manual", "rounding": "floor"
        }),
        json!({
            "amount_minor": 100, "currency": "USD", "date": "2025-06-02",
            "kind": "ttm", "source": "manual", "rounding": "wat"
        }),
    ] {
        let (status, _, response) = authed(&app.app, "POST", "/v1/fx/convert", Some(body)).await;
        assert_eq!(status, 400);
        assert_eq!(response["error"]["code"], json!("invalid_request"));
    }

    // 登録の検証: 通貨コード不正は 400、分子 0 は 422。
    let mut bad_currency = rate_body("2025-05-31", "ttm", "manual", 150);
    bad_currency["base"] = json!("EUR");
    let (status, _, body) = authed(&app.app, "POST", "/v1/fx/rates", Some(bad_currency)).await;
    assert_eq!(status, 400);
    assert_eq!(body["error"]["code"], json!("invalid_request"));
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/fx/rates",
        Some(rate_body("2025-05-31", "ttm", "manual", 0)),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["code"], json!("validation_error"));
}

#[tokio::test]
async fn fx_rates_csv_import_and_errors() {
    let app = super::setup();

    // 未認証は 401
    let (status, _, _) = call(
        &app.app,
        "POST",
        "/v1/fx/rates/import",
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 401);

    let csv = "date,base,quote,kind,numerator,denominator\n\
               2025-05-01,USD,JPY,ttm,15000,100\n\
               2025-05-02,USD,JPY,ttm,15100,100\n";
    let body = json!({
        "csv": csv,
        "source": "mufg-csv",
        "acquired_on": "2025-05-03"
    });
    let (status, _, result) =
        authed(&app.app, "POST", "/v1/fx/rates/import", Some(body.clone())).await;
    assert_eq!(status, 200);
    assert_eq!(result["inserted"], 2);
    assert_eq!(result["unchanged"], 0);

    // 再取込は unchanged
    let (status, _, again) = authed(&app.app, "POST", "/v1/fx/rates/import", Some(body)).await;
    assert_eq!(status, 200);
    assert_eq!(again["inserted"], 0);
    assert_eq!(again["unchanged"], 2);

    // 同一キー・異レートは 409
    let (status, _, conflict) = authed(
        &app.app,
        "POST",
        "/v1/fx/rates/import",
        Some(json!({
            "csv": "date,base,quote,kind,numerator,denominator\n2025-05-01,USD,JPY,ttm,15999,100\n",
            "source": "mufg-csv",
            "acquired_on": "2025-05-03"
        })),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(conflict["error"]["code"], "conflict");

    // CSV 形式不正は 422
    let (status, _, invalid) = authed(
        &app.app,
        "POST",
        "/v1/fx/rates/import",
        Some(json!({
            "csv": "bad,header\n",
            "source": "mufg-csv",
            "acquired_on": "2025-05-03"
        })),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(invalid["error"]["code"], "validation_error");

    // 日付不正は 400
    let (status, _, bad_date) = authed(
        &app.app,
        "POST",
        "/v1/fx/rates/import",
        Some(json!({
            "csv": csv,
            "source": "mufg-csv",
            "acquired_on": "not-a-date"
        })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(bad_date["error"]["code"], "invalid_request");
}
