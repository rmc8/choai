import type {
	AssetClass,
	DepreciationMethod,
	ExpensePolicy,
	FixedAsset,
	NewFixedAsset
} from '#lib/api/types';
import { parseAmountField, parseIntegerField, type BuildResult } from '#lib/amounts';

export type AssetsTab = 'list' | 'depreciation';

export function isAssetsTab(value: string | null | undefined): value is AssetsTab {
	return value === 'list' || value === 'depreciation';
}

export const ASSET_CLASS_OPTIONS: readonly { value: AssetClass; label: string }[] = [
	{ value: 'building', label: '建物' },
	{ value: 'building_equipment', label: '建物附属設備' },
	{ value: 'structure', label: '構築物' },
	{ value: 'machinery', label: '機械及び装置' },
	{ value: 'tools_fixtures', label: '工具・器具・備品' },
	{ value: 'vehicles', label: '車両運搬具' },
	{ value: 'intangible', label: '無形固定資産' },
	{ value: 'other', label: 'その他' }
];

export const DEPRECIATION_METHOD_OPTIONS: readonly { value: DepreciationMethod; label: string }[] = [
	{ value: 'straight_line', label: '定額法' },
	{ value: 'declining_balance', label: '定率法' }
];

export const EXPENSE_POLICY_OPTIONS: readonly { value: ExpensePolicy; label: string }[] = [
	{ value: 'depreciable', label: '通常の減価償却' },
	{ value: 'immediate_expense', label: '少額資産（即時償却）' },
	{ value: 'small_business_special', label: '少額減価償却資産の特例' }
];

export function formatAssetClass(value: AssetClass): string {
	return ASSET_CLASS_OPTIONS.find((item) => item.value === value)?.label ?? value;
}

export function formatDepreciationMethod(value: DepreciationMethod | null): string {
	if (value === null) return '—';
	return DEPRECIATION_METHOD_OPTIONS.find((item) => item.value === value)?.label ?? value;
}

export function formatExpensePolicy(value: ExpensePolicy): string {
	return EXPENSE_POLICY_OPTIONS.find((item) => item.value === value)?.label ?? value;
}

export interface FixedAssetDraft {
	name: string;
	class: AssetClass;
	acquisition_date: string;
	service_start_date: string;
	acquisition_cost: string;
	useful_life_years: string;
	method: DepreciationMethod;
	policy: ExpensePolicy;
	is_short_life: boolean;
	is_for_leasing: boolean;
	asset_account_code: string;
	accumulated_depreciation_account_code: string;
	depreciation_expense_account_code: string;
}

export function defaultFixedAssetDraft(): FixedAssetDraft {
	return {
		name: '',
		class: 'tools_fixtures',
		acquisition_date: '',
		service_start_date: '',
		acquisition_cost: '',
		useful_life_years: '',
		method: 'straight_line',
		policy: 'depreciable',
		is_short_life: false,
		is_for_leasing: false,
		asset_account_code: '',
		accumulated_depreciation_account_code: '',
		depreciation_expense_account_code: ''
	};
}

export function toFixedAssetDraft(asset: FixedAsset): FixedAssetDraft {
	return {
		name: asset.name,
		class: asset.class,
		acquisition_date: asset.acquisition_date,
		service_start_date: asset.service_start_date,
		acquisition_cost: String(asset.acquisition_cost),
		useful_life_years: asset.useful_life_years === null ? '' : String(asset.useful_life_years),
		method: asset.method ?? 'straight_line',
		policy: asset.policy,
		is_short_life: asset.is_short_life,
		is_for_leasing: asset.is_for_leasing,
		asset_account_code: asset.asset_account_code,
		accumulated_depreciation_account_code: asset.accumulated_depreciation_account_code ?? '',
		depreciation_expense_account_code: asset.depreciation_expense_account_code
	};
}

/** フォーム下書きを `/v1/assets` のペイロードへ変換する（業務検証はサーバー）。 */
export function buildFixedAssetRequest(draft: FixedAssetDraft): BuildResult<NewFixedAsset> {
	const name = draft.name.trim();
	if (name === '') return { ok: false, message: '資産名を入力してください' };
	const cost = parseAmountField('取得価額', draft.acquisition_cost);
	if (!cost.ok) return cost;

	const input: NewFixedAsset = {
		name,
		class: draft.class,
		acquisition_date: draft.acquisition_date.trim(),
		service_start_date: draft.service_start_date.trim(),
		acquisition_cost: cost.value,
		policy: draft.policy,
		is_short_life: draft.is_short_life,
		is_for_leasing: draft.is_for_leasing,
		asset_account_code: draft.asset_account_code,
		depreciation_expense_account_code: draft.depreciation_expense_account_code
	};

	if (draft.policy === 'depreciable') {
		const life = parseIntegerField('耐用年数', draft.useful_life_years);
		if (!life.ok) return life;
		input.useful_life_years = life.value;
		input.method = draft.method;
	}

	const accumulated = draft.accumulated_depreciation_account_code.trim();
	if (accumulated !== '') {
		input.accumulated_depreciation_account_code = accumulated;
	}

	return { ok: true, input };
}
