//! 固定資産台帳・減価償却 API の統合テスト。

use axum::http::StatusCode;
use choai_core::{Account, AccountCategory, FiscalYearStatus, TaxYear};
use serde_json::{Value, json};

use super::{TestApp, authed, call};

fn setup_assets() -> TestApp {
    let app = super::setup();
    for year in [2026, 2027] {
        app.db
            .create_fiscal_year(TaxYear::new(year).unwrap())
            .unwrap();
    }
    for (code, name, category) in [
        ("1211", "工具器具備品", AccountCategory::Asset),
        ("1212", "減価償却累計額", AccountCategory::Asset),
        ("5212", "減価償却費", AccountCategory::Expense),
    ] {
        app.db
            .insert_account(&Account::new(code, name, category).unwrap())
            .unwrap();
    }
    app
}

fn asset_body(name: &str, cost: i64, service_start_date: &str) -> Value {
    json!({
        "name": name,
        "class": "tools_fixtures",
        "acquisition_date": service_start_date,
        "service_start_date": service_start_date,
        "acquisition_cost": cost,
        "useful_life_years": 4,
        "method": "straight_line",
        "policy": "depreciable",
        "asset_account_code": "1211",
        "accumulated_depreciation_account_code": "1212",
        "depreciation_expense_account_code": "5212"
    })
}

fn small_special_body(name: &str, cost: i64) -> Value {
    json!({
        "name": name,
        "class": "tools_fixtures",
        "acquisition_date": "2025-02-01",
        "service_start_date": "2025-02-01",
        "acquisition_cost": cost,
        "policy": "small_business_special",
        "asset_account_code": "1211",
        "depreciation_expense_account_code": "5212"
    })
}

#[tokio::test]
async fn asset_endpoints_require_auth() {
    let app = setup_assets();
    for (method, uri, body) in [
        ("GET", "/v1/assets", None),
        (
            "POST",
            "/v1/assets",
            Some(asset_body("PC", 200_000, "2025-01-01")),
        ),
        ("GET", "/v1/assets/1", None),
        (
            "PUT",
            "/v1/assets/1",
            Some(asset_body("PC", 200_000, "2025-01-01")),
        ),
        ("DELETE", "/v1/assets/1", None),
        ("GET", "/v1/assets/1/schedule?through_year=2025", None),
        ("GET", "/v1/depreciation/posts?fiscal_year=2025", None),
        (
            "POST",
            "/v1/depreciation/post",
            Some(json!({ "fiscal_year": 2025 })),
        ),
    ] {
        let (status, _, payload) = call(&app.app, method, uri, None, body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(payload["error"]["code"], "unauthorized");
    }
}

#[tokio::test]
async fn asset_crud_lifecycle() {
    let app = setup_assets();

    let (status, _, created) = authed(
        &app.app,
        "POST",
        "/v1/assets",
        Some(asset_body("MacBook Pro", 400_000, "2025-01-10")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();
    assert_eq!(created["name"], "MacBook Pro");
    assert_eq!(created["class"], "tools_fixtures");
    assert_eq!(created["method"], "straight_line");
    assert_eq!(created["policy"], "depreciable");
    assert_eq!(created["acquisition_cost"], 400_000);

    let (status, _, second) = authed(
        &app.app,
        "POST",
        "/v1/assets",
        Some(asset_body("モニター", 150_000, "2025-02-01")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let second_id = second["id"].as_i64().unwrap();
    assert!(second_id > id);

    // 一覧は ID 昇順
    let (status, _, list) = authed(&app.app, "GET", "/v1/assets", None).await;
    assert_eq!(status, StatusCode::OK);
    let items = list.as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], id);
    assert_eq!(items[1]["id"], second_id);

    // 取得
    let (status, _, fetched) = authed(&app.app, "GET", &format!("/v1/assets/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);

    // 更新（全項目置換）
    let (status, _, updated) = authed(
        &app.app,
        "PUT",
        &format!("/v1/assets/{id}"),
        Some(asset_body("MacBook Pro 16", 450_000, "2025-01-10")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["id"], id);
    assert_eq!(updated["name"], "MacBook Pro 16");
    assert_eq!(updated["acquisition_cost"], 450_000);

    // 削除 → 再取得 404
    let (status, _, _) = authed(&app.app, "DELETE", &format!("/v1/assets/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, payload) = authed(&app.app, "GET", &format!("/v1/assets/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(payload["error"]["code"], "not_found");
}

#[tokio::test]
async fn asset_validation_and_error_mappings() {
    let app = setup_assets();

    // 未知 enum・不正日付・ID 非正・クエリ欠落は 400
    let mut bad_class = asset_body("PC", 200_000, "2025-01-01");
    bad_class["class"] = json!("unknown_class");
    let (status, _, payload) = authed(&app.app, "POST", "/v1/assets", Some(bad_class)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(payload["error"]["code"], "invalid_request");

    let mut bad_method = asset_body("PC", 200_000, "2025-01-01");
    bad_method["method"] = json!("super_fast");
    let (status, _, _) = authed(&app.app, "POST", "/v1/assets", Some(bad_method)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let mut bad_policy = asset_body("PC", 200_000, "2025-01-01");
    bad_policy["policy"] = json!("free");
    let (status, _, _) = authed(&app.app, "POST", "/v1/assets", Some(bad_policy)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/assets",
        Some(asset_body("PC", 200_000, "2025-13-40")),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    for (method, uri, body) in [
        ("GET", "/v1/assets/0", None),
        (
            "PUT",
            "/v1/assets/0",
            Some(asset_body("PC", 200_000, "2025-01-01")),
        ),
        ("DELETE", "/v1/assets/0", None),
        ("GET", "/v1/assets/0/schedule?through_year=2025", None),
        ("GET", "/v1/assets/1/schedule", None),
        ("GET", "/v1/assets/1/schedule?through_year=0", None),
        ("GET", "/v1/depreciation/posts", None),
        ("GET", "/v1/depreciation/posts?fiscal_year=0", None),
        (
            "POST",
            "/v1/depreciation/post",
            Some(json!({ "fiscal_year": 0 })),
        ),
    ] {
        let (status, _, _) = authed(&app.app, method, uri, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{method} {uri}");
    }

    // 存在しない ID は 404
    for (method, uri, body) in [
        ("GET", "/v1/assets/999", None),
        (
            "PUT",
            "/v1/assets/999",
            Some(asset_body("PC", 200_000, "2025-01-01")),
        ),
        ("DELETE", "/v1/assets/999", None),
        ("GET", "/v1/assets/999/schedule?through_year=2025", None),
    ] {
        let (status, _, payload) = authed(&app.app, method, uri, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
        assert_eq!(payload["error"]["code"], "not_found");
    }

    // 耐用年数欠落は 422
    let mut missing_life = asset_body("PC", 200_000, "2025-01-01");
    missing_life
        .as_object_mut()
        .unwrap()
        .remove("useful_life_years");
    let (status, _, payload) = authed(&app.app, "POST", "/v1/assets", Some(missing_life)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(payload["error"]["code"], "validation_error");

    // 少額特例: 300 万円超過は 422（1 件 290,000 × 10 = 2,900,000 は可、追加 200,000 で 3,100,000 は不可）
    for index in 0..10 {
        let (status, _, _) = authed(
            &app.app,
            "POST",
            "/v1/assets",
            Some(small_special_body(&format!("機材{index}"), 290_000)),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let (status, _, payload) = authed(
        &app.app,
        "POST",
        "/v1/assets",
        Some(small_special_body("超過機材", 200_000)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(payload["error"]["code"], "validation_error");

    // 未知フィールドは 400
    let mut unknown_field = asset_body("PC", 200_000, "2025-01-01");
    unknown_field["extra"] = json!(true);
    let (status, _, _) = authed(&app.app, "POST", "/v1/assets", Some(unknown_field)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn depreciation_schedule_post_idempotency_and_conflicts() {
    let app = setup_assets();

    let (status, _, created) = authed(
        &app.app,
        "POST",
        "/v1/assets",
        Some(asset_body("ノート PC", 400_000, "2025-01-01")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();

    // スケジュールはコア計算と一致
    let (status, _, schedule) = authed(
        &app.app,
        "GET",
        &format!("/v1/assets/{id}/schedule?through_year=2027"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let expected = app
        .db
        .depreciation_schedule(id, TaxYear::new(2027).unwrap())
        .unwrap();
    let entries = schedule.as_array().unwrap();
    assert_eq!(entries.len(), expected.len());
    for (actual, exp) in entries.iter().zip(expected.iter()) {
        assert_eq!(actual["asset_id"], exp.asset_id);
        assert_eq!(actual["fiscal_year"], exp.fiscal_year.year());
        assert_eq!(
            actual["opening_book_value"],
            exp.opening_book_value.as_i64()
        );
        assert_eq!(actual["depreciation"], exp.depreciation.as_i64());
        assert_eq!(
            actual["closing_book_value"],
            exp.closing_book_value.as_i64()
        );
        assert_eq!(actual["months_used"], exp.months_used);
        assert_eq!(actual["switched_to_revised"], exp.switched_to_revised);
    }

    // 記帳（2025 年）
    let (status, _, summary) = authed(
        &app.app,
        "POST",
        "/v1/depreciation/post",
        Some(json!({ "fiscal_year": 2025 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary["skipped"], 0);
    let posted = summary["posted"].as_array().unwrap();
    assert_eq!(posted.len(), 1);
    assert_eq!(posted[0]["asset_id"], id);
    let journal_id = posted[0]["journal_id"].as_i64().unwrap();
    let depreciation = posted[0]["depreciation"].as_i64().unwrap();
    assert!(depreciation > 0);
    assert_eq!(summary["total_depreciation"], depreciation);

    // 記帳済み一覧・仕訳帳に反映される
    let (status, _, posts) = authed(
        &app.app,
        "GET",
        "/v1/depreciation/posts?fiscal_year=2025",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let post_rows = posts.as_array().unwrap();
    assert_eq!(post_rows.len(), 1);
    assert_eq!(post_rows[0]["entry"]["asset_id"], id);
    assert_eq!(post_rows[0]["entry"]["depreciation"], depreciation);
    assert_eq!(post_rows[0]["journal_id"], journal_id);

    let (status, _, journals) =
        authed(&app.app, "GET", "/v1/journals?fiscal_year=2025", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        journals
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["id"] == journal_id)
    );

    // 再実行はスキップ（冪等）
    let (status, _, rerun) = authed(
        &app.app,
        "POST",
        "/v1/depreciation/post",
        Some(json!({ "fiscal_year": 2025 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rerun["posted"], json!([]));
    assert_eq!(rerun["skipped"], 1);
    assert_eq!(rerun["total_depreciation"], 0);

    // 記帳済み資産の PUT / DELETE は 409
    let (status, _, payload) = authed(
        &app.app,
        "PUT",
        &format!("/v1/assets/{id}"),
        Some(asset_body("更新不可", 500_000, "2025-01-01")),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(payload["error"]["code"], "conflict");

    let (status, _, payload) = authed(&app.app, "DELETE", &format!("/v1/assets/{id}"), None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(payload["error"]["code"], "conflict");

    // 存在しない年度は 404
    let (status, _, payload) = authed(
        &app.app,
        "POST",
        "/v1/depreciation/post",
        Some(json!({ "fiscal_year": 2030 })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(payload["error"]["code"], "not_found");

    // closed 年度は 409
    app.db
        .set_fiscal_year_status(TaxYear::new(2026).unwrap(), FiscalYearStatus::Closed)
        .unwrap();
    let (status, _, payload) = authed(
        &app.app,
        "POST",
        "/v1/depreciation/post",
        Some(json!({ "fiscal_year": 2026 })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(payload["error"]["code"], "conflict");
}
