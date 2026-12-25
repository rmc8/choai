# choai Web UI

SvelteKit（adapter-static・SPA）+ Tailwind CSS v4 + shadcn-svelte。`choai serve --static-dir frontend/build` から配信する。

## コマンド

```
npm ci                # 依存をインストール（package-lock.json を追跡）
npm run dev           # Vite dev（/v1 と /healthz を 127.0.0.1:8787 へ proxy）
npm run check         # svelte-check（型）
npm run test          # Vitest
npm run build         # build/ に index.html フォールバック付き SPA を出力
```

開発時は別ターミナルで API サーバーを起動する:

```
cd backend
cargo run -p choai-cli -- serve --db /tmp/choai.db --token-file /tmp/choai.token --bind 127.0.0.1:8787
```

トークンは `/setup` で入力し、ブラウザの `localStorage` に保存する（URL・ログには出さない）。

## 構成

- `src/routes/` — 画面（ダッシュボード、会計年度、勘定科目、仕訳、決算書、設定、`/setup`）
- `src/lib/api/` — `/v1` クライアント・型・エラー封筒の変換
- `src/lib/auth.ts` — トークンの保存と 401 通知
- `src/lib/components/ui/` — shadcn-svelte 生成物（手編集しない。更新は `npx shadcn-svelte@latest update`）
- `src/lib/components/` — アプリ固有のコンポーネント（サイドバー、仕訳フォーム、帳票表）
- `#lib/...` — `src/lib` へのサブパス import（SvelteKit 3 の既定。`$lib` は使わない）
