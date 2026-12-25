export const TOKEN_STORAGE_KEY = 'choai.token';
export const UNAUTHORIZED_EVENT = 'choai:unauthorized';

/** Tauri デスクトップの初期化スクリプトがブリッジを注入しているか。 */
export function isDesktop(): boolean {
	if (typeof window === 'undefined') return false;
	return window.__CHOAI_DESKTOP__ !== undefined;
}

/**
 * デスクトップ起動時に注入されたトークンを保存し、ブリッジを消す。
 * トークンが注入されていれば true。ブラウザ配信では常に false。
 */
export function initDesktopToken(): boolean {
	if (typeof window === 'undefined') return false;
	const bridge = window.__CHOAI_DESKTOP__;
	if (bridge === undefined) return false;
	delete window.__CHOAI_DESKTOP__;
	if (typeof bridge.token !== 'string') return false;
	const token = bridge.token.trim();
	if (token === '') return false;
	setToken(token);
	return true;
}

/** 保存済みトークンを返す。無い・読めないときは null。 */
export function getToken(): string | null {
	try {
		const token = globalThis.localStorage?.getItem(TOKEN_STORAGE_KEY);
		return token === null || token === undefined || token.trim() === '' ? null : token;
	} catch {
		return null;
	}
}

/** トークンを保存する（前後の空白だけ除去）。 */
export function setToken(token: string): void {
	const trimmed = token.trim();
	if (trimmed === '') return;
	try {
		globalThis.localStorage?.setItem(TOKEN_STORAGE_KEY, trimmed);
	} catch {
		// ストレージが使えない環境では保存できない（呼び出し側で検証後に遷移する）。
	}
}

/** 保存済みトークンを消す。 */
export function clearToken(): void {
	try {
		globalThis.localStorage?.removeItem(TOKEN_STORAGE_KEY);
	} catch {
		// 何も無ければ何もしない。
	}
}

/** 401 をレイアウトへ通知する。 */
export function notifyUnauthorized(): void {
	if (typeof window !== 'undefined') {
		window.dispatchEvent(new Event(UNAUTHORIZED_EVENT));
	}
}

/** 401 の通知を購読する。戻り値は購読解除。 */
export function onUnauthorized(handler: () => void): () => void {
	if (typeof window === 'undefined') return () => {};
	window.addEventListener(UNAUTHORIZED_EVENT, handler);
	return () => window.removeEventListener(UNAUTHORIZED_EVENT, handler);
}
