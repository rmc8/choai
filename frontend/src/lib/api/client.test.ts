import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { apiRequest, apiText, toQuery } from '#lib/api/client';
import { ApiError, parseErrorBody } from '#lib/api/errors';
import { clearToken, getToken, setToken, TOKEN_STORAGE_KEY } from '#lib/auth';

function memoryStorage() {
	const map = new Map<string, string>();
	return {
		getItem: (key: string) => map.get(key) ?? null,
		setItem: (key: string, value: string) => {
			map.set(key, value);
		},
		removeItem: (key: string) => {
			map.delete(key);
		}
	};
}

describe('auth token storage', () => {
	beforeEach(() => {
		vi.stubGlobal('localStorage', memoryStorage());
	});
	afterEach(() => {
		vi.unstubAllGlobals();
	});

	it('保存・取得・削除し、前後の空白を落とす', () => {
		expect(getToken()).toBeNull();
		setToken('  secret-token  ');
		expect(getToken()).toBe('secret-token');
		clearToken();
		expect(getToken()).toBeNull();
	});

	it('空文字は保存しない', () => {
		setToken('   ');
		expect(getToken()).toBeNull();
	});
});

describe('parseErrorBody', () => {
	it('エラー封筒を読む', () => {
		expect(
			parseErrorBody(
				{ error: { code: 'validation_error', message: '貸借が一致しません', details: { x: 1 } } },
				422
			)
		).toEqual({ code: 'validation_error', message: '貸借が一致しません', details: { x: 1 } });
	});

	it('封筒でなければ HTTP 既定の文言', () => {
		expect(parseErrorBody('oops', 500)).toEqual({
			code: 'http_500',
			message: '通信に失敗しました（HTTP 500）'
		});
	});
});

describe('apiRequest', () => {
	beforeEach(() => {
		vi.stubGlobal('localStorage', memoryStorage());
		setToken('t'.repeat(40));
	});
	afterEach(() => {
		vi.unstubAllGlobals();
	});

	it('Bearer を付けて /v1 の JSON を返す', async () => {
		const fetchMock = vi.fn(async () => new Response('[{"year":2025,"status":"open"}]', { status: 200 }));
		vi.stubGlobal('fetch', fetchMock);
		const result = await apiRequest<{ year: number }[]>('/fiscal-years');
		expect(result).toEqual([{ year: 2025, status: 'open' }]);
		const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
		expect(url).toBe('/v1/fiscal-years');
		expect((init.headers as Record<string, string>)['Authorization']).toBe(`Bearer ${'t'.repeat(40)}`);
	});

	it('POST は本文を JSON にして Content-Type を付ける', async () => {
		const fetchMock = vi.fn(async () => new Response('{"year":2026,"status":"open"}', { status: 201 }));
		vi.stubGlobal('fetch', fetchMock);
		await apiRequest('/fiscal-years', { method: 'POST', body: { year: 2026 } });
		const [, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
		expect(init.method).toBe('POST');
		expect(init.body).toBe('{"year":2026}');
		expect((init.headers as Record<string, string>)['Content-Type']).toBe('application/json');
	});

	it('204 は undefined を返す', async () => {
		vi.stubGlobal('fetch', vi.fn(async () => new Response(null, { status: 204 })));
		await expect(apiRequest('/journals/1', { method: 'DELETE' })).resolves.toBeUndefined();
	});

	it('422 のエラー封筒を ApiError にする', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(
				async () =>
					new Response(JSON.stringify({ error: { code: 'validation_error', message: '貸借が一致しません' } }), {
						status: 422
					})
			)
		);
		await expect(apiRequest('/journals', { method: 'POST', body: {} })).rejects.toMatchObject({
			name: 'ApiError',
			status: 422,
			code: 'validation_error',
			message: '貸借が一致しません'
		});
	});

	it('401 で保存トークンを消す', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(async () => new Response(JSON.stringify({ error: { code: 'unauthorized', message: '認証が必要です' } }), { status: 401 }))
		);
		await expect(apiRequest('/fiscal-years')).rejects.toBeInstanceOf(ApiError);
		expect(getToken()).toBeNull();
	});

	it('明示トークンは保存済みトークンより優先する', async () => {
		const fetchMock = vi.fn(async () => new Response('[]', { status: 200 }));
		vi.stubGlobal('fetch', fetchMock);
		await apiRequest('/fiscal-years', { token: 'candidate-token' });
		const [, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
		expect((init.headers as Record<string, string>)['Authorization']).toBe('Bearer candidate-token');
	});

	it('通信失敗はユーザー向けメッセージの Error にする', async () => {
		vi.stubGlobal('fetch', vi.fn(async () => Promise.reject(new TypeError('Failed to fetch'))));
		await expect(apiRequest('/fiscal-years')).rejects.toThrow('API に接続できません');
	});
});

describe('apiText', () => {
	beforeEach(() => {
		vi.stubGlobal('localStorage', memoryStorage());
		setToken('t'.repeat(40));
	});
	afterEach(() => {
		vi.unstubAllGlobals();
	});

	it('Bearer を付けて生テキストをそのまま返す', async () => {
		const csv = 'code,name\n1000,現金\n';
		const fetchMock = vi.fn(async () => new Response(csv, { status: 200 }));
		vi.stubGlobal('fetch', fetchMock);
		await expect(apiText('/export/csv?table=accounts')).resolves.toBe(csv);
		const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
		expect(url).toBe('/v1/export/csv?table=accounts');
		expect((init.headers as Record<string, string>)['Authorization']).toBe(`Bearer ${'t'.repeat(40)}`);
	});

	it('エラー時は封筒を ApiError にし、非 JSON は既定文言', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(
				async () =>
					new Response(JSON.stringify({ error: { code: 'invalid_request', message: 'table が不正です' } }), {
						status: 400
					})
			)
		);
		await expect(apiText('/export/csv?table=bad')).rejects.toMatchObject({
			name: 'ApiError',
			status: 400,
			message: 'table が不正です'
		});
		vi.stubGlobal('fetch', vi.fn(async () => new Response('boom', { status: 500 })));
		await expect(apiText('/export/json')).rejects.toMatchObject({
			name: 'ApiError',
			status: 500,
			message: '通信に失敗しました（HTTP 500）'
		});
	});
});

describe('toQuery', () => {
	it('undefined と空文字を落とす', () => {
		expect(toQuery({ fiscal_year: 2025, account_code: undefined, q: '' })).toBe('?fiscal_year=2025');
		expect(toQuery({})).toBe('');
	});

	it('TOKEN_STORAGE_KEY は固定', () => {
		expect(TOKEN_STORAGE_KEY).toBe('choai.token');
	});
});
