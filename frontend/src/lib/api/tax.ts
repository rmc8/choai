import { apiRequest } from '#lib/api/client';
import type {
	ForeignTaxCreditRequest,
	ForeignTaxCreditResult,
	IncomeTaxRequest,
	IncomeTaxResult,
	SecuritiesTaxRequest,
	SecuritiesTaxResult
} from '#lib/api/types';

export function calculateIncomeTax(input: IncomeTaxRequest): Promise<IncomeTaxResult> {
	return apiRequest('/tax/income', { method: 'POST', body: input });
}

export function calculateForeignTaxCredit(
	input: ForeignTaxCreditRequest
): Promise<ForeignTaxCreditResult> {
	return apiRequest('/tax/foreign-credit', { method: 'POST', body: input });
}

export function calculateSecuritiesTax(input: SecuritiesTaxRequest): Promise<SecuritiesTaxResult> {
	return apiRequest('/tax/securities', { method: 'POST', body: input });
}
