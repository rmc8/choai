//! `choai-store` の API キー永続化テスト。

#![allow(clippy::panic_in_result_fn, reason = "テストでは assert で失敗を表す")]

use choai_store::{Db, StoreError};

fn hash(seed: &str) -> String {
    // 実ハッシュは API 層で計算する。ストアは与えられた 64 文字 hex を保存するだけ。
    format!("{seed:0>64}").chars().take(64).collect()
}

#[test]
fn api_key_lifecycle() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    assert_eq!(db.list_api_keys()?, vec![]);

    let first = db.create_api_key("MCPクライアント", "choai_abcdef", &hash("a1"))?;
    assert_eq!(first.id, 1);
    assert_eq!(first.name, "MCPクライアント");
    assert_eq!(first.key_prefix, "choai_abcdef");
    assert_eq!(first.key_hash, hash("a1"));
    assert!(first.last_used_at.is_none());
    assert!(first.revoked_at.is_none());
    assert_eq!(first.created_at.len(), 24);

    let second = db.create_api_key("予備", "choai_123456", &hash("b2"))?;
    let keys = db.list_api_keys()?;
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0].id, second.id);
    assert_eq!(keys[1].id, first.id);

    let found = db.find_active_api_key(&hash("a1"))?;
    assert_eq!(found, Some(first.clone()));
    assert!(db.find_active_api_key(&hash("c3"))?.is_none());

    db.touch_api_key_used(first.id)?;
    let touched = db.get_api_key(first.id)?.expect("key");
    assert_eq!(touched.last_used_at.as_deref().map(str::len), Some(24));

    assert!(db.revoke_api_key(first.id)?);
    assert!(db.revoke_api_key(first.id)?);
    assert!(!db.revoke_api_key(999)?);
    assert!(db.find_active_api_key(&hash("a1"))?.is_none());
    let revoked = db.get_api_key(first.id)?.expect("key");
    assert!(revoked.revoked_at.is_some());
    assert_eq!(db.list_api_keys()?.len(), 2);
    Ok(())
}

#[test]
fn api_key_constraints() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    db.create_api_key("one", "choai_abcdef", &hash("a1"))?;
    let duplicate = db.create_api_key("two", "choai_123456", &hash("a1"));
    assert!(matches!(duplicate, Err(StoreError::Sqlite(_))));

    let short_hash = db.create_api_key("bad", "choai_abcdef", "abc");
    assert!(matches!(short_hash, Err(StoreError::Sqlite(_))));

    let empty_name = db.create_api_key("", "choai_abcdef", &hash("d4"));
    assert!(matches!(empty_name, Err(StoreError::Sqlite(_))));

    let long_name = db.create_api_key(&"x".repeat(121), "choai_abcdef", &hash("e5"));
    assert!(matches!(long_name, Err(StoreError::Sqlite(_))));
    Ok(())
}
