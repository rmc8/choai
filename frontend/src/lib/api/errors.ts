export interface ApiErrorBody {
	code: string;
	message: string;
	details?: unknown;
}

export class ApiError extends Error {
	readonly status: number;
	readonly code: string;
	readonly details: unknown;

	constructor(status: number, body: ApiErrorBody) {
		super(body.message);
		this.name = 'ApiError';
		this.status = status;
		this.code = body.code;
		this.details = body.details;
	}
}

/** サーバーのエラー封筒 `{ error: { code, message, details } }` を読む。封筒でなければ HTTP からの既定文言。 */
export function parseErrorBody(payload: unknown, status: number): ApiErrorBody {
	if (typeof payload === 'object' && payload !== null && 'error' in payload) {
		const error = payload.error;
		if (typeof error === 'object' && error !== null) {
			const code =
				'code' in error && typeof error.code === 'string' ? error.code : `http_${status}`;
			const message =
				'message' in error && typeof error.message === 'string'
					? error.message
					: `HTTP ${status}`;
			const details = 'details' in error ? error.details : undefined;
			return { code, message, details };
		}
	}
	return { code: `http_${status}`, message: `通信に失敗しました（HTTP ${status}）` };
}

export function errorMessage(error: unknown): string {
	if (error instanceof ApiError) return error.message;
	if (error instanceof Error) return error.message;
	return '予期しないエラーが発生しました';
}
