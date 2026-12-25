import { apiRequest } from '#lib/api/client';
import type {
	CarryoverLoss,
	ForeignTaxCarryover,
	ForeignTaxCarryoverInput,
	LossCarryoverInput,
	NewRsuVest,
	NewSecuritiesAccount,
	NewSecuritiesIncome,
	NewSecuritiesInstrument,
	NewSecuritiesTransaction,
	RsuVest,
	SecuritiesAccount,
	SecuritiesIncome,
	SecuritiesInstrument,
	SecuritiesTransaction
} from '#lib/api/types';

export function listSecuritiesAccounts(): Promise<SecuritiesAccount[]> {
	return apiRequest('/securities/accounts');
}

export function createSecuritiesAccount(input: NewSecuritiesAccount): Promise<SecuritiesAccount> {
	return apiRequest('/securities/accounts', { method: 'POST', body: input });
}

export function deleteSecuritiesAccount(id: number): Promise<void> {
	return apiRequest(`/securities/accounts/${id}`, { method: 'DELETE' });
}

export function listSecuritiesInstruments(): Promise<SecuritiesInstrument[]> {
	return apiRequest('/securities/instruments');
}

export function createSecuritiesInstrument(
	input: NewSecuritiesInstrument
): Promise<SecuritiesInstrument> {
	return apiRequest('/securities/instruments', { method: 'POST', body: input });
}

export function deleteSecuritiesInstrument(id: number): Promise<void> {
	return apiRequest(`/securities/instruments/${id}`, { method: 'DELETE' });
}

export function listSecuritiesTransactions(): Promise<SecuritiesTransaction[]> {
	return apiRequest('/securities/transactions');
}

export function createSecuritiesTransaction(
	input: NewSecuritiesTransaction
): Promise<SecuritiesTransaction> {
	return apiRequest('/securities/transactions', { method: 'POST', body: input });
}

export function deleteSecuritiesTransaction(id: number): Promise<void> {
	return apiRequest(`/securities/transactions/${id}`, { method: 'DELETE' });
}

export function listSecuritiesIncome(): Promise<SecuritiesIncome[]> {
	return apiRequest('/securities/income');
}

export function createSecuritiesIncome(input: NewSecuritiesIncome): Promise<SecuritiesIncome> {
	return apiRequest('/securities/income', { method: 'POST', body: input });
}

export function deleteSecuritiesIncome(id: number): Promise<void> {
	return apiRequest(`/securities/income/${id}`, { method: 'DELETE' });
}

export function listRsuVests(): Promise<RsuVest[]> {
	return apiRequest('/securities/rsu-vests');
}

export function createRsuVest(input: NewRsuVest): Promise<RsuVest> {
	return apiRequest('/securities/rsu-vests', { method: 'POST', body: input });
}

export function deleteRsuVest(id: number): Promise<void> {
	return apiRequest(`/securities/rsu-vests/${id}`, { method: 'DELETE' });
}

export function listLossCarryovers(): Promise<CarryoverLoss[]> {
	return apiRequest('/securities/loss-carryovers');
}

export function putLossCarryover(year: number, input: LossCarryoverInput): Promise<CarryoverLoss> {
	return apiRequest(`/securities/loss-carryovers/${year}`, { method: 'PUT', body: input });
}

export function deleteLossCarryover(year: number): Promise<void> {
	return apiRequest(`/securities/loss-carryovers/${year}`, { method: 'DELETE' });
}

export function listForeignTaxCarryovers(): Promise<ForeignTaxCarryover[]> {
	return apiRequest('/securities/foreign-tax-carryovers');
}

export function putForeignTaxCarryover(
	year: number,
	input: ForeignTaxCarryoverInput
): Promise<ForeignTaxCarryover> {
	return apiRequest(`/securities/foreign-tax-carryovers/${year}`, { method: 'PUT', body: input });
}

export function deleteForeignTaxCarryover(year: number): Promise<void> {
	return apiRequest(`/securities/foreign-tax-carryovers/${year}`, { method: 'DELETE' });
}
