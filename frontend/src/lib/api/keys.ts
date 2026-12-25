import { apiRequest } from '#lib/api/client';
import type { ApiKeyInfo, CreatedApiKey, ServerInfo } from '#lib/api/types';

export function getServerInfo(): Promise<ServerInfo> {
	return apiRequest('/info');
}

export function listApiKeys(): Promise<ApiKeyInfo[]> {
	return apiRequest('/api-keys');
}

export function createApiKey(name: string): Promise<CreatedApiKey> {
	return apiRequest('/api-keys', { method: 'POST', body: { name } });
}

export function revokeApiKey(id: number): Promise<void> {
	return apiRequest(`/api-keys/${id}`, { method: 'DELETE' });
}
