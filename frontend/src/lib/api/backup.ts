import { apiRequest, apiText, toQuery } from '#lib/api/client';
import type { BackupCreated } from '#lib/api/types';

export function createBackup(dest: string): Promise<BackupCreated> {
	return apiRequest<BackupCreated>('/backup', { method: 'POST', body: { dest } });
}

export function exportJsonText(): Promise<string> {
	return apiText('/export/json');
}

export function exportCsvText(table: string): Promise<string> {
	return apiText(`/export/csv${toQuery({ table })}`);
}
