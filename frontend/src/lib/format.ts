import type { Account, AccountCategory, Side, TaxCategory } from '#lib/api/types';

const yenFormatter = new Intl.NumberFormat('ja-JP');

/** 円の整数を 3 桁区切りで表示する。負値は `△` を付ける（会計慣行）。 */
export function formatYen(value: number): string {
	if (value === 0) return '0';
	const sign = value < 0 ? '△' : '';
	return `${sign}${yenFormatter.format(Math.abs(value))}`;
}

/** 全角数字・全角カンマ・空白を取り除き、半角数字だけの文字列にする。 */
export function normalizeDigits(input: string): string {
	return input
		.replace(/[０-９]/g, (char) => String.fromCharCode(char.charCodeAt(0) - 0xfee0))
		.replace(/[，,]/g, '')
		.replace(/\s+/g, '');
}

/** 金額入力（数字列）を安全な整数へ変換する。空・負値・非数字・範囲外は null。 */
export function parseAmount(input: string): number | null {
	const normalized = normalizeDigits(input);
	if (!/^\d+$/.test(normalized)) return null;
	const value = Number(normalized);
	return Number.isSafeInteger(value) ? value : null;
}

export function formatSide(side: Side): string {
	return side === 'debit' ? '借方' : '貸方';
}

export const ACCOUNT_CATEGORIES: readonly { value: AccountCategory; label: string }[] = [
	{ value: 'asset', label: '資産' },
	{ value: 'liability', label: '負債' },
	{ value: 'equity', label: '純資産' },
	{ value: 'revenue', label: '収益' },
	{ value: 'expense', label: '費用' }
];

export function formatAccountCategory(category: AccountCategory): string {
	return ACCOUNT_CATEGORIES.find((item) => item.value === category)?.label ?? category;
}

export const TAX_CATEGORIES: readonly { value: TaxCategory; label: string }[] = [
	{ value: 'out_of_scope', label: '対象外' },
	{ value: 'exempt', label: '非課税' },
	{ value: 'taxable_sale_10', label: '課税売上 10%' },
	{ value: 'taxable_sale_8', label: '課税売上 8%' },
	{ value: 'taxable_purchase_10', label: '課税仕入 10%' },
	{ value: 'taxable_purchase_8', label: '課税仕入 8%' }
];

export function formatTaxCategory(category: TaxCategory): string {
	return TAX_CATEGORIES.find((item) => item.value === category)?.label ?? category;
}

export function formatAccountLabel(account: Account): string {
	return `${account.code} ${account.name}`;
}

export function formatAuditAction(action: string): string {
	switch (action) {
		case 'create':
			return '作成';
		case 'update':
			return '訂正';
		case 'delete':
			return '削除';
		default:
			return action;
	}
}
