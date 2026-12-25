import { apiRequest } from '#lib/api/client';
import type { FilingMapping, FilingMappingRequest } from '#lib/api/types';

export function mapFiling(input: FilingMappingRequest): Promise<FilingMapping> {
	return apiRequest<FilingMapping>('/filing/mapping', { method: 'POST', body: input });
}
