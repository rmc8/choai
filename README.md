<p align="center">
  <img src="frontend/static/icon.svg" width="96" height="96" alt="choai">
</p>

<h1 align="center">choai</h1>

<p align="center">日本の確定申告を支援する、手元で完結する会計アプリ</p>

<p align="center">
  <a href="https://github.com/rmc8/choai/actions/workflows/ci.yml"><img src="https://github.com/rmc8/choai/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
</p>

> [!NOTE]
> choaiは計算と転記を支援するツールであり、税務代理や申告書作成の代理は行いません。出力は概算です。提出前に最新の法令と国税庁の資料を確認してください。

## 概要

choaiは個人事業主の青色申告、会社員の副業、給与所得者の還付申告を対象にしたローカルファーストの会計アプリです。帳簿の記帳から税額計算、証券取引の所得計算、申告書の欄マッピングまでを一つのアプリで扱います。

データはローカルのSQLiteに保存し、既定で外部へ送信しません。デスクトップアプリ（Tauri v2）とDockerの両方で動作します。

## 主な機能

- 会計年度、勘定科目、期首残高を管理し、仕訳の登録・検索・訂正・削除と追記型の監査ログを扱う
- 試算表、損益計算書、貸借対照表、総勘定元帳、仕訳帳を表示し、JSON・CSVへ出力する
- 固定資産の定額法・200%定率法の償却スケジュール、少額特例、償却仕訳の記帳に対応する
- 令和7年分・令和8年分の所得税、復興特別所得税、所得控除、税額控除、消費税（2割特例・簡易課税・本則課税）、住民税、外国税額控除を計算する
- 投資信託・高配当株・海外ETF・MMFの売買、分配金、譲渡所得、NISA・特定口座、為替スナップショット、譲渡損失の3年繰越を扱う
- 銀行・カードCSVのプレビューと取込、為替CSVの取込、全データのJSON・CSVエクスポート、`VACUUM INTO`によるバックアップと復元に対応する
- 第一表、第三表、付表（上場株式等の譲渡損失）の欄番号と値をマッピングする
- stdioとStreamable HTTP（任意）のMCPサーバーを提供し、参照・計算・下書き登録のみを公開する。削除・確定・締めは公開しない
- `choai verify`で貸借一致、試算表、PL・BSの恒等式、監査ログ、孤立行、為替の再計算を検査する

## 対応範囲

| 項目 | 内容 |
| --- | --- |
| 対象年分 | 令和7年分（2025）、令和8年分（2026） |
| 利用形態 | 単一ユーザー・単一DB。デスクトップアプリまたは手元のDocker |
| 申告書 | 第一表・第三表・付表の欄マッピングまで。PDF生成とe-Tax送信は未対応 |
| 対象外 | 非居住者、不動産所得、退職所得、山林所得、FX取引、白色申告 |

## クイックスタート

### 必要な環境

- Rust 1.89以上
- Node.js 24以上、pnpm 12
- Dockerを使う場合はDocker Engine・Docker Compose
- Tauriのビルドには[公式の前提パッケージ](https://v2.tauri.app/start/prerequisites/)が必要

### デスクトップアプリ

```bash
cd frontend
pnpm install
pnpm build

cd ../backend/apps/desktop
pnpm install
pnpm exec tauri build --bundles app
```

macOSでは`backend/target/release/bundle/macos/choai.app`に生成されます。データの保存先はOSのアプリデータディレクトリで、`CHOAI_DATA_DIR`で変更できます。

### Docker

```bash
docker compose -f docker/compose.yaml up -d --build
```

`http://127.0.0.1:8787`にだけ公開されます。トークンは初回起動時に`/data/token`へ生成され、`docker compose cp`で取り出せます。

```bash
docker compose -f docker/compose.yaml cp choai:/data/token ./token.txt
```

`http://127.0.0.1:8787/setup`でトークンを入力して接続してください。

### CLIで起動する

```bash
cd backend
cargo build --release -p choai-cli --bin choai
./target/release/choai serve --db ../data/choai.db --token-file ../data/token --static-dir ../frontend/build
```

既定の待受は`127.0.0.1:8787`です。`--mcp-http`を付けると`/mcp`でStreamable HTTPのMCPサーバーも公開します（既定無効、Bearer認証必須）。Dockerイメージの既定コマンドは`--mcp-http`付きです。

### MCPサーバー

stdioサーバーは`choai mcp --db <path>`で起動します。MCPクライアントの設定例です。HTTPの場合は`--mcp-http`付きで`choai serve`を起動し、設定画面でAPIキーを発行して次のように接続します。

```json
{
  "mcpServers": {
    "choai": {
      "url": "http://127.0.0.1:8787/mcp",
      "headers": { "Authorization": "Bearer <APIキー>" }
    }
  }
}
```

```json
{
  "mcpServers": {
    "choai": {
      "command": "/path/to/choai",
      "args": ["mcp", "--db", "/path/to/choai.db"]
    }
  }
}
```

## 技術スタック

| 領域 | 採用技術 |
| --- | --- |
| バックエンド | Rust、axum、rusqlite（SQLite WAL）、rmcp |
| 計算コア | IO非依存の`choai-core`。金額は円単位の整数、税定数は年分モジュールごとに出典と確認日を保持 |
| フロントエンド | SvelteKit（adapter-staticのSPA）、Svelte 5、Tailwind CSS v4、shadcn-svelte、Fontsource（Noto Sans JP） |
| デスクトップ | Tauri v2。内部でaxumをloopback起動し、SPAとAPIを同一オリジンで配信 |
| 配布 | distroless・非rootのDockerイメージ、macOS・Windows・Linux向けデスクトップビルド |
| パッケージ管理 | frontendとdesktopはpnpm、RustはCargo |

## アーキテクチャ

```
backend/
  crates/core     # 金額・端数・税年ルール・帳簿・証券・申告書マッピング。IOなし
  crates/store    # SQLite、マイグレーション、監査ログ、バックアップ、エクスポート
  crates/api      # axumのHTTP API、Bearer認証、SPA静的配信
  crates/mcp      # MCPツール（coreとstoreを呼ぶだけ）
  crates/cli      # choai verify / serve / mcp / backup / restore / export
  apps/desktop    # Tauri v2シェルと組み込みサーバー
frontend/         # SvelteKitのSPAと管理画面
docker/           # Dockerfileとcompose.yaml
```

`core`は他のどのクレートにも依存せず、`api`・`mcp`・`cli`はビジネスロジックを持たずに`core`と`store`を呼び出します。税制改正は`tax/reiwa7.rs`・`tax/reiwa8.rs`のような年分モジュールを追加して対応し、既存年分の計算を壊しません。

## 開発

### バックエンド

```bash
cd backend
cargo fmt --all -- --check
cargo clippy --workspace --exclude choai-desktop --all-targets --all-features -- -D warnings
cargo test --workspace --exclude choai-desktop
```

`choai-desktop`はGTK・WebKitのシステムライブラリを必要とするため、ローカルでは`cargo check -p choai-desktop`で確認します。CIのdesktopジョブでは必要なシステムパッケージを導入して検証しています。

### フロントエンド

```bash
cd frontend
pnpm install
pnpm lint
pnpm check
pnpm test
pnpm build
pnpm e2e
```

### 便利なCLI

```bash
choai verify --db <path> [--json]
choai backup --db <path> --output <file>
choai restore --db <path> --backup <file>
choai export --db <path> --json --output <file>
choai export --db <path> --csv <table> --output <file>
```

## セキュリティと注意点

> [!WARNING]
> バックアップとDBファイルは平文のSQLiteです。OSのディスク暗号化とファイル権限で保護し、トークンとバックアップを第三者へ渡さないでください。

- APIとMCP HTTPは`Authorization: Bearer <token>`で認証します。トークンファイルの値に加え、設定画面で発行したAPIキーも使えます。APIキーは発行時に一度だけ全文を表示し、サーバーには`SHA-256`だけを保存します。
- MCPのHTTPエンドポイントは`--mcp-http`を指定したときだけ有効になります。設定画面のMCP欄に接続先とクライアント設定例を表示します。
- 為替レートは計算時に取得せず、出所と取得日つきで保存した値を使います。レートが未登録の日付は推測せずエラーにします。
- 監査ログは仕訳の訂正・削除を追記型で記録し、`choai verify`で帳簿全体の整合を検査できます。

## 免責事項

本ソフトウェアは現状のまま提供され、動作・計算結果・出力帳票の正確性、完全性、特定目的への適合性、法令や最新の税制への適合性について、明示・黙示を問わずいかなる保証も行いません。

税額計算・所得区分・控除・為替換算・申告書への転記などの最終確認と判断は利用者が行うものとし、作者および貢献者は本ソフトウェアの利用または利用不能により生じた誤申告、修正申告、追徴課税、加算税、延滞税、データの消失、その他いかなる損害についても一切の責任を負いません。
