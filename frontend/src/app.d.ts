// See https://svelte.dev/docs/kit/types#app.d.ts
// for information about these interfaces
declare global {
	interface Window {
		/** Tauri デスクトップの初期化スクリプトが注入するブリッジ（起動時に消費して消す）。 */
		__CHOAI_DESKTOP__?: { token?: string };
	}

	namespace App {
		// interface Error {}
		// interface Locals {}
		// interface PageData {}
		// interface PageState {}
		// interface Platform {}
	}
}

export {};
