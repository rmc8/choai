import { apiRequest } from '#lib/api/client';
import type {
	ImportApplyResult,
	ImportCsvRequest,
	ImportPreview,
	ImportSource
} from '#lib/api/types';

export function previewCsvImport(input: ImportCsvRequest): Promise<ImportPreview> {
	return apiRequest<ImportPreview>('/import/csv/preview', { method: 'POST', body: input });
}

export function applyCsvImport(input: ImportCsvRequest): Promise<ImportApplyResult> {
	return apiRequest<ImportApplyResult>('/import/csv', { method: 'POST', body: input });
}

export function listImportSources(): Promise<ImportSource[]> {
	return apiRequest<ImportSource[]>('/import/sources');
}
