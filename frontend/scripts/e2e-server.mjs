import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

// Playwright の webServer から起動する。一時 DB とトークンで `choai serve` を
// 立ち上げ、フロントのビルド成果物を配信する。トークンのパスはテストと共有する。

const here = dirname(fileURLToPath(import.meta.url));
const frontendDir = resolve(here, '..');
const repoRoot = resolve(frontendDir, '..');
const binary = process.env.CHOAI_BIN ?? resolve(repoRoot, 'backend/target/debug/choai');
const staticDir = process.env.CHOAI_STATIC_DIR ?? resolve(frontendDir, 'build');
const port = Number(process.env.E2E_PORT ?? 8791);
const tokenFile = process.env.E2E_TOKEN_FILE ?? join(tmpdir(), 'choai-e2e-token');

if (!existsSync(binary)) {
	console.error(
		`choai バイナリが見つかりません: ${binary}\nbackend で "cargo build -p choai-cli" を実行してください。`
	);
	process.exit(1);
}
if (!existsSync(join(staticDir, 'index.html'))) {
	console.error(`SPA のビルド成果物がありません: ${staticDir}\nfrontend で "npm run build" を実行してください。`);
	process.exit(1);
}

rmSync(tokenFile, { force: true });
const dataDir = mkdtempSync(join(tmpdir(), 'choai-e2e-'));

const child = spawn(
	binary,
	[
		'serve',
		'--db',
		join(dataDir, 'choai.db'),
		'--token-file',
		tokenFile,
		'--bind',
		`127.0.0.1:${port}`,
		'--static-dir',
		staticDir,
		'--mcp-http'
	],
	{ stdio: 'inherit' }
);

for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
	process.on(signal, () => {
		child.kill('SIGTERM');
	});
}
child.on('exit', (code, signal) => {
	rmSync(dataDir, { recursive: true, force: true });
	rmSync(tokenFile, { force: true });
	process.exit(code ?? (signal ? 1 : 0));
});
process.on('exit', () => {
	rmSync(dataDir, { recursive: true, force: true });
});
