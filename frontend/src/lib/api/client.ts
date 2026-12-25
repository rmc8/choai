import { clearToken, getToken, notifyUnauthorized } from '#lib/auth';
import { ApiError, parseErrorBody } from '#lib/api/errors';

export const API_BASE = '/v1';

export interface RequestOptions {
	method?: 'GET' | 'POST' | 'PATCH' | 'DELETE' | 'PUT';
	body?: unknown;
	/** 明示指定したトークンで送る（未指定なら保存済みトークン）。 */
	token?: string | null;
}

async function sendRequest(
	path: string,
	options: RequestOptions,
	accept: string
): Promise<Response> {
	const token = options.token === undefined ? getToken() : options.token;
	const headers: Record<string, string> = { Accept: accept };
	if (token !== null && token !== '') {
		headers['Authorization'] = `Bearer ${token}`;
	}
	const init: RequestInit = { method: options.method ?? 'GET', headers };
	if (options.body !== undefined) {
		headers['Content-Type'] = 'application/json';
		init.body = JSON.stringify(options.body);
	}

	try {
		return await fetch(`${API_BASE}${path}`, init);
	} catch (cause) {
		const detail = cause instanceof Error ? cause.message : String(cause);
		throw new Error(`API に接続できません: ${detail}`, { cause });
	}
}

function parseJsonOrUndefined(text: string): unknown {
	if (text.length === 0) return undefined;
	try {
		return JSON.parse(text);
	} catch {
		return undefined;
	}
}

function throwForErrorStatus(response: Response, text: string): never {
	const body = parseErrorBody(parseJsonOrUndefined(text), response.status);
	if (response.status === 401) {
		clearToken();
		notifyUnauthorized();
	}
	throw new ApiError(response.status, body);
}

/**
 * `/v1` への JSON リクエスト。エラー封筒を {@link ApiError} に変換し、401 では保存トークンを消して通知する。
 */
export async function apiRequest<T>(path: string, options: RequestOptions = {}): Promise<T> {
	const response = await sendRequest(path, options, 'application/json');
	if (response.status === 204) {
		return undefined as T;
	}
	const text = await response.text();
	if (!response.ok) {
		throwForErrorStatus(response, text);
	}
	return parseJsonOrUndefined(text) as T;
}

/**
 * `/v1` から生本文テキストを取得する。エラー封筒・401 の扱いは {@link apiRequest} と同じ。
 */
export async function apiText(path: string, options: RequestOptions = {}): Promise<string> {
	const response = await sendRequest(path, options, '*/*');
	const text = await response.text();
	if (!response.ok) {
		throwForErrorStatus(response, text);
	}
	return text;
}

/** クエリ文字列を作る（undefined は落とす）。 */
export function toQuery(params: Record<string, string | number | undefined>): string {
	const search = new URLSearchParams();
	for (const [key, value] of Object.entries(params)) {
		if (value !== undefined && value !== '') {
			search.set(key, String(value));
		}
	}
	const text = search.toString();
	return text === '' ? '' : `?${text}`;
}
