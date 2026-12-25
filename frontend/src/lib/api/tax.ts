import { apiRequest } from '#lib/api/client';
import type {
	ConsumptionTaxRequest,
	ConsumptionTaxResult,
	ForeignTaxCreditRequest,
	ForeignTaxCreditResult,
	FurusatoLimitResult,
	HousingLoanCreditRequest,
	HousingLoanCreditResult,
	IncomeTaxRequest,
	IncomeTaxResult,
	ResidentTaxRequest,
	ResidentTaxResult,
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

export function calculateConsumptionTax(
	input: ConsumptionTaxRequest
): Promise<ConsumptionTaxResult> {
	return apiRequest('/tax/consumption', { method: 'POST', body: input });
}

export function calculateResidentTax(input: ResidentTaxRequest): Promise<ResidentTaxResult> {
	return apiRequest('/tax/resident', { method: 'POST', body: input });
}

export function estimateFurusatoLimit(input: ResidentTaxRequest): Promise<FurusatoLimitResult> {
	return apiRequest('/tax/furusato-limit', { method: 'POST', body: input });
}

export function calculateHousingLoanCredit(
	input: HousingLoanCreditRequest
): Promise<HousingLoanCreditResult> {
	return apiRequest('/tax/housing-loan-credit', { method: 'POST', body: input });
}
