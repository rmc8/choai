import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { getToken, initDesktopToken, isDesktop } from '#lib/auth';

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

describe('desktop bootstrap', () => {
	beforeEach(() => {
		vi.stubGlobal('localStorage', memoryStorage());
	});
	afterEach(() => {
		vi.unstubAllGlobals();
	});

	it('注入トークンを保存し、ブリッジを使い捨てる', () => {
		const win: { __CHOAI_DESKTOP__?: { token?: string } } = {
			__CHOAI_DESKTOP__: { token: '  desktop-token-0123456789abcdef  ' }
		};
		vi.stubGlobal('window', win);

		expect(isDesktop()).toBe(true);
		expect(initDesktopToken()).toBe(true);
		expect(getToken()).toBe('desktop-token-0123456789abcdef');
		expect(win.__CHOAI_DESKTOP__).toBeUndefined();
		expect(isDesktop()).toBe(false);
		expect(initDesktopToken()).toBe(false);
	});

	it('注入が無ければ何もしない', () => {
		vi.stubGlobal('window', {});
		expect(isDesktop()).toBe(false);
		expect(initDesktopToken()).toBe(false);
		expect(getToken()).toBeNull();
	});

	it('空のトークンは捨てて保存しない', () => {
		const win: { __CHOAI_DESKTOP__?: { token?: string } } = {
			__CHOAI_DESKTOP__: { token: '   ' }
		};
		vi.stubGlobal('window', win);
		expect(initDesktopToken()).toBe(false);
		expect(getToken()).toBeNull();
		expect(win.__CHOAI_DESKTOP__).toBeUndefined();
	});
});
