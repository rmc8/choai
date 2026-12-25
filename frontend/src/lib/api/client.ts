import { clearToken, getToken, notifyUnauthorized } from '#lib/auth';
import { ApiError, parseErrorBody } from '#lib/api/errors';

export const API_BASE = '/v1';

export interface RequestOptions {
	method?: 'GET' | 'POST' | 'PATCH' | 'DELETE' | 'PUT';
	body?: unknown;
	/** 明示指定したトークンで送る（未指定なら保存済みトークン）。 */
	token?: string | null;
}

/**
 * `/v1` への JSON リクエスト。エラー封筒を {@link ApiError} に変換し、401 では保存トークンを消して通知する。
 */
export async function apiRequest<T>(path: string, options: RequestOptions = {}): Promise<T> {
	const token = options.token === undefined ? getToken() : options.token;
	const headers: Record<string, string> = { Accept: 'application/json' };
	if (token !== null && token !== '') {
		headers['Authorization'] = `Bearer ${token}`;
	}
	const init: RequestInit = { method: options.method ?? 'GET', headers };
	if (options.body !== undefined) {
		headers['Content-Type'] = 'application/json';
		init.body = JSON.stringify(options.body);
	}

	let response: Response;
	try {
		response = await fetch(`${API_BASE}${path}`, init);
	} catch (cause) {
		const detail = cause instanceof Error ? cause.message : String(cause);
		throw new Error(`API に接続できません: ${detail}`, { cause });
	}

	if (response.status === 204) {
		return undefined as T;
	}

	const text = await response.text();
	let payload: unknown;
	if (text.length > 0) {
		try {
			payload = JSON.parse(text);
		} catch {
			payload = undefined;
		}
	}

	if (!response.ok) {
		const body = parseErrorBody(payload, response.status);
		if (response.status === 401) {
			clearToken();
			notifyUnauthorized();
		}
		throw new ApiError(response.status, body);
	}

	return payload as T;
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
