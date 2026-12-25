import { parseAmount } from '#lib/format';

/** フォームの入力文字列を API ペイロードへ変換した結果。 */
export type BuildResult<T> = { ok: true; input: T } | { ok: false; message: string };

type Parsed<K extends string> =
	| { ok: true; values: Record<K, number> }
	| { ok: false; message: string };

/** 金額項目のまとまりを整数へ変換する（空欄は 0、非数値はラベル付きエラー）。 */
export function parseAmounts<K extends string>(
	labels: Record<K, string>,
	values: Record<NoInfer<K>, string>
): Parsed<K> {
	const parsed = {} as Record<K, number>;
	for (const key of Object.keys(labels) as K[]) {
		const raw = values[key].trim();
		const value = raw === '' ? 0 : parseAmount(raw);
		if (value === null) {
			return { ok: false, message: `${labels[key]}は 0 以上の整数で入力してください` };
		}
		parsed[key] = value;
	}
	return { ok: true, values: parsed };
}

/** 単一の金額入力を整数へ変換する（空欄は 0、非数値はラベル付きエラー）。 */
export function parseAmountField(
	label: string,
	raw: string
): { ok: true; value: number } | { ok: false; message: string } {
	const text = raw.trim();
	const value = text === '' ? 0 : parseAmount(text);
	if (value === null) {
		return { ok: false, message: `${label}は 0 以上の整数で入力してください` };
	}
	return { ok: true, value };
}

/** 任意の金額入力。空欄は `undefined`（送らない）、非数値はラベル付きエラー。 */
export function parseOptionalAmountField(
	label: string,
	raw: string
): { ok: true; value: number | undefined } | { ok: false; message: string } {
	const text = raw.trim();
	if (text === '') return { ok: true, value: undefined };
	const value = parseAmount(text);
	if (value === null) {
		return { ok: false, message: `${label}は 0 以上の整数で入力してください` };
	}
	return { ok: true, value };
}

/** 必須の整数入力（空欄・非数値はラベル付きエラー）。 */
export function parseIntegerField(
	label: string,
	raw: string
): { ok: true; value: number } | { ok: false; message: string } {
	const text = raw.trim();
	if (text === '') return { ok: false, message: `${label}を整数で入力してください` };
	const value = parseAmount(text);
	if (value === null) return { ok: false, message: `${label}を整数で入力してください` };
	return { ok: true, value };
}
