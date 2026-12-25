export type DataTab = 'import' | 'backup';

export function isDataTab(value: string | null | undefined): value is DataTab {
	return value === 'import' || value === 'backup';
}

export const EXPORT_TABLES = [
	'accounts',
	'depreciation_entries',
	'fiscal_years',
	'fixed_assets',
	'foreign_tax_carryovers',
	'fx_rates',
	'import_sources',
	'journal_audit_log',
	'journal_lines',
	'journals',
	'opening_balances',
	'rsu_vests',
	'securities_accounts',
	'securities_income',
	'securities_instruments',
	'securities_loss_carryovers',
	'securities_transactions'
] as const;

export type ExportTable = (typeof EXPORT_TABLES)[number];

export const EXPORT_JSON_FILENAME = 'choai-export.json';

export function exportCsvFilename(table: string): string {
	return `choai-${table}.csv`;
}

/** テキスト本文をそのまま Blob としてダウンロード保存する（再整形・再生成しない）。 */
export function downloadText(fileName: string, text: string, mimeType: string): void {
	const blob = new Blob([text], { type: mimeType });
	const url = URL.createObjectURL(blob);
	const link = document.createElement('a');
	link.href = url;
	link.download = fileName;
	link.style.display = 'none';
	document.body.appendChild(link);
	link.click();
	link.remove();
	URL.revokeObjectURL(url);
}
