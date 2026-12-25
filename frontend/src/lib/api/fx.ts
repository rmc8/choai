import { apiRequest, toQuery } from '#lib/api/client';
import type {
	ConvertFxRequest,
	ConvertFxResult,
	FxImportSummary,
	FxRate,
	ImportFxRatesCsvRequest,
	NewFxRate,
	RateKind,
	RateLookup
} from '#lib/api/types';

export function listFxRates(): Promise<FxRate[]> {
	return apiRequest<FxRate[]>('/fx/rates');
}

export function createFxRate(input: NewFxRate): Promise<FxRate> {
	return apiRequest<FxRate>('/fx/rates', { method: 'POST', body: input });
}

export function lookupFxRate(query: {
	date: string;
	kind: RateKind;
	source: string;
}): Promise<RateLookup> {
	return apiRequest<RateLookup>(`/fx/rates/lookup${toQuery(query)}`);
}

export function convertFx(input: ConvertFxRequest): Promise<ConvertFxResult> {
	return apiRequest<ConvertFxResult>('/fx/convert', { method: 'POST', body: input });
}

export function importFxRatesCsv(input: ImportFxRatesCsvRequest): Promise<FxImportSummary> {
	return apiRequest<FxImportSummary>('/fx/rates/import', { method: 'POST', body: input });
}
