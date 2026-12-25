import { apiRequest, toQuery } from '#lib/api/client';
import type {
	DepreciationEntry,
	DepreciationPost,
	DepreciationPostSummary,
	FixedAsset,
	NewFixedAsset
} from '#lib/api/types';

export function listAssets(): Promise<FixedAsset[]> {
	return apiRequest<FixedAsset[]>('/assets');
}

export function createAsset(input: NewFixedAsset): Promise<FixedAsset> {
	return apiRequest<FixedAsset>('/assets', { method: 'POST', body: input });
}

export function updateAsset(id: number, input: NewFixedAsset): Promise<FixedAsset> {
	return apiRequest<FixedAsset>(`/assets/${id}`, { method: 'PUT', body: input });
}

export function deleteAsset(id: number): Promise<void> {
	return apiRequest<void>(`/assets/${id}`, { method: 'DELETE' });
}

export function getAssetSchedule(id: number, throughYear: number): Promise<DepreciationEntry[]> {
	return apiRequest<DepreciationEntry[]>(
		`/assets/${id}/schedule${toQuery({ through_year: throughYear })}`
	);
}

export function listDepreciationPosts(fiscalYear: number): Promise<DepreciationPost[]> {
	return apiRequest<DepreciationPost[]>(
		`/depreciation/posts${toQuery({ fiscal_year: fiscalYear })}`
	);
}

export function postDepreciation(fiscalYear: number): Promise<DepreciationPostSummary> {
	return apiRequest<DepreciationPostSummary>('/depreciation/post', {
		method: 'POST',
		body: { fiscal_year: fiscalYear }
	});
}
