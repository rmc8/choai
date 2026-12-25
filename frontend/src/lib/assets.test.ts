import { describe, expect, it } from 'vitest';
import {
	buildFixedAssetRequest,
	defaultFixedAssetDraft,
	formatAssetClass,
	formatDepreciationMethod,
	formatExpensePolicy,
	isAssetsTab,
	toFixedAssetDraft
} from '#lib/assets';
import type { FixedAsset } from '#lib/api/types';

describe('assets helpers', () => {
	it('タブ判定は list / depreciation のみ通す', () => {
		expect(isAssetsTab('list')).toBe(true);
		expect(isAssetsTab('depreciation')).toBe(true);
		expect(isAssetsTab('other')).toBe(false);
		expect(isAssetsTab(null)).toBe(false);
	});

	it('表示ラベルを返す', () => {
		expect(formatAssetClass('tools_fixtures')).toBe('工具・器具・備品');
		expect(formatDepreciationMethod('straight_line')).toBe('定額法');
		expect(formatDepreciationMethod(null)).toBe('—');
		expect(formatExpensePolicy('small_business_special')).toBe('少額減価償却資産の特例');
	});
});

describe('buildFixedAssetRequest', () => {
	it('通常償却資産は耐用年数・償却方法を含め、累計額は空なら省略する', () => {
		const result = buildFixedAssetRequest({
			...defaultFixedAssetDraft(),
			name: ' ノート PC ',
			acquisition_date: '2025-01-10',
			service_start_date: '2025-01-10',
			acquisition_cost: '400,000',
			useful_life_years: '4',
			method: 'straight_line',
			policy: 'depreciable',
			asset_account_code: '1211',
			accumulated_depreciation_account_code: '1212',
			depreciation_expense_account_code: '5212'
		});
		expect(result).toEqual({
			ok: true,
			input: {
				name: 'ノート PC',
				class: 'tools_fixtures',
				acquisition_date: '2025-01-10',
				service_start_date: '2025-01-10',
				acquisition_cost: 400_000,
				useful_life_years: 4,
				method: 'straight_line',
				policy: 'depreciable',
				is_short_life: false,
				is_for_leasing: false,
				asset_account_code: '1211',
				accumulated_depreciation_account_code: '1212',
				depreciation_expense_account_code: '5212'
			}
		});
	});

	it('少額特例では耐用年数・償却方法・空の累計額を省略する', () => {
		const result = buildFixedAssetRequest({
			...defaultFixedAssetDraft(),
			name: 'モニター',
			acquisition_date: '2025-02-01',
			service_start_date: '2025-02-01',
			acquisition_cost: '150000',
			policy: 'small_business_special',
			asset_account_code: '1211',
			accumulated_depreciation_account_code: '',
			depreciation_expense_account_code: '5212'
		});
		expect(result.ok).toBe(true);
		if (!result.ok) return;
		expect('useful_life_years' in result.input).toBe(false);
		expect('method' in result.input).toBe(false);
		expect('accumulated_depreciation_account_code' in result.input).toBe(false);
	});

	it('資産名空欄・通常償却の耐用年数空欄はエラー', () => {
		expect(buildFixedAssetRequest(defaultFixedAssetDraft())).toEqual({
			ok: false,
			message: '資産名を入力してください'
		});
		expect(
			buildFixedAssetRequest({
				...defaultFixedAssetDraft(),
				name: 'PC',
				acquisition_cost: '200000',
				useful_life_years: ''
			})
		).toEqual({
			ok: false,
			message: '耐用年数を整数で入力してください'
		});
	});

	it('toFixedAssetDraft で既存資産をフォーム下書きに変換する', () => {
		const asset: FixedAsset = {
			id: 3,
			name: 'PC',
			class: 'tools_fixtures',
			acquisition_date: '2025-01-01',
			service_start_date: '2025-01-01',
			acquisition_cost: 300_000,
			useful_life_years: 4,
			method: 'declining_balance',
			policy: 'depreciable',
			is_short_life: false,
			is_for_leasing: true,
			asset_account_code: '1211',
			accumulated_depreciation_account_code: null,
			depreciation_expense_account_code: '5212'
		};
		expect(toFixedAssetDraft(asset)).toMatchObject({
			name: 'PC',
			acquisition_cost: '300000',
			useful_life_years: '4',
			method: 'declining_balance',
			is_for_leasing: true,
			accumulated_depreciation_account_code: ''
		});
	});
});
