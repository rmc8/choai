<script lang="ts">
	import { untrack } from 'svelte';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import * as Card from '#lib/components/ui/card';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Checkbox } from '#lib/components/ui/checkbox';
	import { Spinner } from '#lib/components/ui/spinner';
	import TaxResultTable from '#lib/components/tax/tax-result-table.svelte';
	import TaxResultEvidence from '#lib/components/tax/tax-result-evidence.svelte';
	import ForeignCreditDetail from '#lib/components/tax/foreign-credit-detail.svelte';
	import FilingMappingView from '#lib/components/filing/filing-mapping.svelte';
	import { errorMessage } from '#lib/api/errors';
	import { mapFiling } from '#lib/api/filing';
	import { listForeignTaxCarryovers } from '#lib/api/securities';
	import { calculateIncomeTax } from '#lib/api/tax';
	import type {
		BlueDeduction,
		FilingMapping,
		IncomeTaxRequest,
		IncomeTaxResult,
		LocalTaxResidence,
		MedicalMethod,
		SecuritiesTaxRequest
	} from '#lib/api/types';
	import {
		BLUE_DEDUCTION_OPTIONS,
		LOCAL_TAX_RESIDENCE_OPTIONS,
		MEDICAL_METHOD_OPTIONS,
		buildIncomeTaxRequest,
		clearSecuritiesTaxHandoff,
		getSecuritiesTaxHandoff,
		hasForeignCredit,
		incomeEvidence,
		securitiesTaxHandoff,
		type IncomeDraft,
		type SecuritiesTaxHandoff
	} from '#lib/tax';
	import { formatYen } from '#lib/format';

	let { initialYear }: { initialYear: number } = $props();

	let handoff = $state<SecuritiesTaxHandoff | null>(untrack(() => getSecuritiesTaxHandoff()));
	let taxYear = $state(
		untrack(() => String(getSecuritiesTaxHandoff()?.summary.tax_year ?? initialYear))
	);

	$effect(() => {
		return securitiesTaxHandoff.subscribe((value) => {
			handoff = value;
			if (value !== null) taxYear = String(value.summary.tax_year);
		});
	});
	let salaryRevenue = $state('');
	let incomeAdjustmentEligible = $state(false);
	let businessRevenue = $state('');
	let businessExpenses = $state('');
	let blueDeduction = $state<BlueDeduction>('none');
	let miscIncome = $state('');
	let socialInsurance = $state('');
	let smallBusinessMutualAid = $state('');
	let lifeGeneralNew = $state('');
	let lifeGeneralOld = $state('');
	let lifeMedicalCare = $state('');
	let lifePensionNew = $state('');
	let lifePensionOld = $state('');
	let dependentUnder23 = $state(false);
	let earthquakeInsurance = $state('');
	let oldLongTermInsurance = $state('');
	let medicalExpenses = $state('');
	let medicalReimbursed = $state('');
	let medicalSelfMedicationExpenses = $state('');
	let medicalSelfMedicationEligible = $state(false);
	let medicalMethod = $state<MedicalMethod>('auto');
	let donations = $state('');
	let otherDeductions = $state('');
	let withholdingTax = $state('');
	let rsuForeignIncome = $state('');
	let rsuForeignTaxPaid = $state('');
	let localTaxResidence = $state<LocalTaxResidence>('non_designated_city');

	let result = $state<IncomeTaxResult | null>(null);
	let lastIncomeRequest = $state<IncomeTaxRequest | null>(null);
	let lastSecuritiesRequest = $state<SecuritiesTaxRequest | null>(null);
	let filingMapping = $state<FilingMapping | null>(null);
	let filingPending = $state(false);
	let error = $state<string | null>(null);
	let pending = $state(false);

	function setBlueDeduction(value: string): void {
		const match = BLUE_DEDUCTION_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) blueDeduction = match.value;
	}

	function setMedicalMethod(value: string): void {
		const match = MEDICAL_METHOD_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) medicalMethod = match.value;
	}

	function setLocalTaxResidence(value: string): void {
		const match = LOCAL_TAX_RESIDENCE_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) localTaxResidence = match.value;
	}

	function clearHandoff(): void {
		clearSecuritiesTaxHandoff();
		handoff = null;
	}

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (pending) return;
		const draft: IncomeDraft = {
			tax_year: taxYear,
			salary_revenue: salaryRevenue,
			income_adjustment_eligible: incomeAdjustmentEligible,
			business_revenue: businessRevenue,
			business_expenses: businessExpenses,
			blue_deduction: blueDeduction,
			misc_income: miscIncome,
			social_insurance: socialInsurance,
			small_business_mutual_aid: smallBusinessMutualAid,
			life_insurance: {
				general_new: lifeGeneralNew,
				general_old: lifeGeneralOld,
				medical_care: lifeMedicalCare,
				pension_new: lifePensionNew,
				pension_old: lifePensionOld
			},
			dependent_under_23: dependentUnder23,
			earthquake_insurance: earthquakeInsurance,
			old_long_term_insurance: oldLongTermInsurance,
			medical: {
				expenses: medicalExpenses,
				reimbursed: medicalReimbursed,
				self_medication_expenses: medicalSelfMedicationExpenses,
				self_medication_eligible: medicalSelfMedicationEligible,
				method: medicalMethod
			},
			donations,
			other_deductions: otherDeductions,
			withholding_tax: withholdingTax
		};
		const base = buildIncomeTaxRequest(draft);
		if (!base.ok) {
			error = base.message;
			return;
		}
		pending = true;
		error = null;
		filingMapping = null;
		try {
			if (handoff === null) {
				const calculated = await calculateIncomeTax(base.input);
				result = calculated;
				lastIncomeRequest = base.input;
				lastSecuritiesRequest = null;
				return;
			}
			const currentHandoff = handoff;
			const foreignTaxCarryovers = await listForeignTaxCarryovers();
			const built = buildIncomeTaxRequest(draft, {
				securities: currentHandoff.summary,
				foreignTax: {
					rsu_foreign_income: rsuForeignIncome,
					rsu_foreign_tax_paid: rsuForeignTaxPaid,
					local_tax_residence: localTaxResidence
				},
				foreignTaxCarryovers
			});
			if (!built.ok) {
				error = built.message;
				return;
			}
			const calculated = await calculateIncomeTax(built.input);
			result = calculated;
			lastIncomeRequest = built.input;
			lastSecuritiesRequest = currentHandoff.request;
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			pending = false;
		}
	}

	async function assignToFiling(): Promise<void> {
		if (filingPending || lastIncomeRequest === null) return;
		filingPending = true;
		error = null;
		try {
			filingMapping = await mapFiling({
				income: lastIncomeRequest,
				securities: lastSecuritiesRequest
			});
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			filingPending = false;
		}
	}

	const filingLabel = $derived(
		result === null
			? ''
			: result.filing_tax > 0
				? '申告納税額（納付）'
				: result.filing_tax < 0
					? '申告納税額（還付）'
					: '申告納税額'
	);

	const metaItems = $derived(
		result === null
			? []
			: [
					{ label: '課税所得', value: `${formatYen(result.taxable_income)} 円` },
					{ label: '限界税率', value: `${result.marginal_rate_percent}%` },
					{ label: '基準所得税額', value: `${formatYen(result.base_income_tax)} 円` },
					{ label: '復興特別所得税額', value: `${formatYen(result.reconstruction_tax)} 円` },
					{ label: '所得税及び復興特別所得税', value: `${formatYen(result.total_tax)} 円` },
					{ label: '源泉徴収税額', value: `${formatYen(result.withholding_tax)} 円` }
				]
	);

	const incomeRows = $derived(
		result === null
			? []
			: [
					{ label: '給与収入', value: result.income.salary_revenue },
					{ label: '給与所得（調整前）', value: result.income.salary_income_before_adjustment },
					{ label: '所得金額調整控除', value: result.income.income_adjustment },
					{ label: '給与所得', value: result.income.salary_income },
					{ label: '事業収入', value: result.income.business_revenue },
					{ label: '事業の必要経費', value: result.income.business_expenses },
					{ label: '青色申告特別控除', value: result.income.blue_deduction_applied },
					{ label: '事業所得', value: result.income.business_income },
					{ label: 'その他の雑所得', value: result.income.misc_income }
				]
	);

	const incomeTotal = $derived(
		result === null ? null : { label: '合計所得金額', value: result.income.total_income }
	);

	const deductionRows = $derived(
		result === null
			? []
			: [
					{ label: '基礎控除', value: result.deductions.basic },
					{ label: '社会保険料控除', value: result.deductions.social_insurance },
					{ label: '小規模企業共済等掛金控除', value: result.deductions.small_business_mutual_aid },
					{ label: '生命保険料控除', value: result.deductions.life_insurance },
					{ label: '地震保険料控除', value: result.deductions.earthquake },
					{ label: '医療費控除', value: result.deductions.medical },
					{ label: '寄附金控除', value: result.deductions.donation },
					{ label: 'その他の所得控除', value: result.deductions.other }
				]
	);

	const deductionTotal = $derived(
		result === null ? null : { label: '所得控除合計', value: result.deductions.total }
	);

	const taxRows = $derived(
		result === null
			? []
			: [
					{ label: '総合課税の配当所得（国内株式）', value: result.general_dividends.domestic_stock },
					{ label: '総合課税の配当所得（投資信託）', value: result.general_dividends.fund_distribution },
					{ label: '総合課税の配当所得（外国法人）', value: result.general_dividends.foreign },
					{ label: '総合課税分の所得税', value: result.comprehensive_income_tax },
					{ label: '分離課税分の所得税', value: result.separate_income_tax },
					{ label: '配当控除', value: result.dividend_credit },
					{ label: '申告分離課税の課税標準', value: result.separate_taxable_base }
				]
	);

	const taxTotal = $derived(
		result === null ? null : { label: '源泉徴収税額の合計', value: result.total_withholding_tax }
	);

	const evidence = $derived(result === null ? null : incomeEvidence(result));

	const handoffItems = $derived.by(() => {
		if (handoff === null) return [];
		const summary = handoff.summary;
		const general =
			summary.general_dividends.domestic_stock +
			summary.general_dividends.fund_distribution +
			summary.general_dividends.foreign;
		return [
			{ label: 'RSU 給与算入額', value: summary.rsu_salary_revenue },
			{ label: '総合課税の配当所得', value: general },
			{ label: '申告分離課税の譲渡所得等', value: summary.separate_listed_gain_after },
			{ label: '申告分離課税の配当所得等', value: summary.separate_dividend_after },
			{ label: '申告分離課税の利子所得等', value: summary.separate_interest_after },
			{ label: '源泉徴収税額', value: summary.reported_withholding_tax },
			{ label: '外国源泉税額', value: summary.foreign_tax_paid },
			{ label: '国外所得金額', value: summary.foreign_source_income }
		];
	});
</script>

<Card.Root data-print-hide-on-filing>
	<Card.Header>
		<Card.Title class="font-serif text-lg font-semibold">所得税の計算</Card.Title>
		<Card.Description>
			給与・事業・雑所得と所得控除から所得税・復興特別所得税・申告納税額を計算します（入力は保存しません）
		</Card.Description>
	</Card.Header>
	<Card.Content>
		<form onsubmit={submit} class="flex flex-col gap-6">
			{#if handoff !== null}
				<section class="flex flex-col gap-3 rounded-md border p-4">
					<div class="flex flex-wrap items-start justify-between gap-4">
						<div class="flex flex-col gap-1">
							<h2 class="text-sm font-medium">
								証券台帳の計算結果を引き継ぎ中（{handoff.summary.tax_year} 年分）
							</h2>
							<p class="text-muted-foreground text-sm">
								証券税の計算結果を所得税計算へ渡します（入力は保存しません）
							</p>
						</div>
						<Button type="button" variant="outline" size="sm" onclick={clearHandoff}>
							解除
						</Button>
					</div>
					<dl class="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-4">
						{#each handoffItems as item (item.label)}
							<div class="flex flex-col gap-1">
								<dt class="text-muted-foreground text-xs">{item.label}</dt>
								<dd class="text-sm tabular-nums">{formatYen(item.value)} 円</dd>
							</div>
						{/each}
					</dl>
				</section>
			{/if}
			<section class="flex flex-col gap-4">
				<h2 class="text-sm font-medium">年分</h2>
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.FieldLabel for="income-tax-year">対象年分</Field.FieldLabel>
							<Input
								id="income-tax-year"
								type="number"
								inputmode="numeric"
								min="1"
								step="1"
								class="max-w-40"
								value={taxYear}
								oninput={(event) => (taxYear = event.currentTarget.value)}
							/>
							<Field.FieldDescription>令和7年分（2025）・令和8年分（2026）に対応</Field.FieldDescription>
						</Field.Field>
					</div>
				</Field.FieldGroup>
			</section>

			<section class="flex flex-col gap-4">
				<h2 class="text-sm font-medium">所得</h2>
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.FieldLabel for="income-salary-revenue">給与収入</Field.FieldLabel>
							<Input
								id="income-salary-revenue"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={salaryRevenue}
							/>
						</Field.Field>
						<Field.Field orientation="horizontal">
							<Checkbox
								id="income-income-adjustment-eligible"
								bind:checked={incomeAdjustmentEligible}
							/>
							<Field.FieldLabel for="income-income-adjustment-eligible">
								所得金額調整控除の対象
							</Field.FieldLabel>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-business-revenue">事業収入</Field.FieldLabel>
							<Input
								id="income-business-revenue"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={businessRevenue}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-business-expenses">事業の必要経費</Field.FieldLabel>
							<Input
								id="income-business-expenses"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={businessExpenses}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-blue-deduction">青色申告特別控除</Field.FieldLabel>
							<Select.Root
								type="single"
								value={blueDeduction}
								items={[...BLUE_DEDUCTION_OPTIONS]}
								onValueChange={setBlueDeduction}
							>
								<Select.Trigger id="income-blue-deduction" class="w-full">
									<Select.Value placeholder="区分を選択" />
								</Select.Trigger>
								<Select.Content>
									<Select.Group>
										{#each BLUE_DEDUCTION_OPTIONS as item (item.value)}
											<Select.Item value={item.value} label={item.label} />
										{/each}
									</Select.Group>
								</Select.Content>
							</Select.Root>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-misc-income">その他の雑所得</Field.FieldLabel>
							<Input
								id="income-misc-income"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={miscIncome}
							/>
						</Field.Field>
					</div>
				</Field.FieldGroup>
			</section>

			<section class="flex flex-col gap-4">
				<h2 class="text-sm font-medium">所得控除</h2>
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.FieldLabel for="income-social-insurance">社会保険料</Field.FieldLabel>
							<Input
								id="income-social-insurance"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={socialInsurance}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-small-business-mutual-aid">小規模企業共済等掛金</Field.FieldLabel>
							<Input
								id="income-small-business-mutual-aid"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={smallBusinessMutualAid}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-life-general-new">生命保険料（新契約・一般）</Field.FieldLabel>
							<Input
								id="income-life-general-new"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={lifeGeneralNew}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-life-general-old">生命保険料（旧契約・一般）</Field.FieldLabel>
							<Input
								id="income-life-general-old"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={lifeGeneralOld}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-life-medical-care">介護医療保険料</Field.FieldLabel>
							<Input
								id="income-life-medical-care"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={lifeMedicalCare}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-life-pension-new">個人年金保険料（新契約）</Field.FieldLabel>
							<Input
								id="income-life-pension-new"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={lifePensionNew}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-life-pension-old">個人年金保険料（旧契約）</Field.FieldLabel>
							<Input
								id="income-life-pension-old"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={lifePensionOld}
							/>
						</Field.Field>
						<Field.Field orientation="horizontal">
							<Checkbox id="income-dependent-under-23" bind:checked={dependentUnder23} />
							<Field.FieldLabel for="income-dependent-under-23">
								23歳未満の扶養親族がいる
							</Field.FieldLabel>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-earthquake-insurance">地震保険料</Field.FieldLabel>
							<Input
								id="income-earthquake-insurance"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={earthquakeInsurance}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-old-long-term-insurance">旧長期損害保険料</Field.FieldLabel>
							<Input
								id="income-old-long-term-insurance"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={oldLongTermInsurance}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-medical-expenses">医療費</Field.FieldLabel>
							<Input
								id="income-medical-expenses"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={medicalExpenses}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-medical-reimbursed">保険金等の補てん額</Field.FieldLabel>
							<Input
								id="income-medical-reimbursed"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={medicalReimbursed}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-medical-self-medication-expenses">
								セルフメディケーション対象の購入費
							</Field.FieldLabel>
							<Input
								id="income-medical-self-medication-expenses"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={medicalSelfMedicationExpenses}
							/>
						</Field.Field>
						<Field.Field orientation="horizontal">
							<Checkbox
								id="income-medical-self-medication-eligible"
								bind:checked={medicalSelfMedicationEligible}
							/>
							<Field.FieldLabel for="income-medical-self-medication-eligible">
								健康診断等の取組をしている
							</Field.FieldLabel>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-medical-method">医療費控除の計算方法</Field.FieldLabel>
							<Select.Root
								type="single"
								value={medicalMethod}
								items={[...MEDICAL_METHOD_OPTIONS]}
								onValueChange={setMedicalMethod}
							>
								<Select.Trigger id="income-medical-method" class="w-full">
									<Select.Value placeholder="計算方法を選択" />
								</Select.Trigger>
								<Select.Content>
									<Select.Group>
										{#each MEDICAL_METHOD_OPTIONS as item (item.value)}
											<Select.Item value={item.value} label={item.label} />
										{/each}
									</Select.Group>
								</Select.Content>
							</Select.Root>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-donations">寄附金</Field.FieldLabel>
							<Input
								id="income-donations"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={donations}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="income-other-deductions">その他の所得控除</Field.FieldLabel>
							<Input
								id="income-other-deductions"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={otherDeductions}
							/>
						</Field.Field>
					</div>
				</Field.FieldGroup>
			</section>

			<section class="flex flex-col gap-4">
				<h2 class="text-sm font-medium">税額</h2>
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.FieldLabel for="income-withholding-tax">源泉徴収税額</Field.FieldLabel>
							<Input
								id="income-withholding-tax"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={withholdingTax}
							/>
						</Field.Field>
					</div>
				</Field.FieldGroup>
			</section>

			{#if handoff !== null}
				<section class="flex flex-col gap-4">
					<h2 class="text-sm font-medium">外国税額控除（証券分）</h2>
					<Field.FieldGroup>
						<div class="grid gap-4 sm:grid-cols-2">
							<Field.Field>
								<Field.FieldLabel for="income-rsu-foreign-income">
									RSU の国外源泉給与所得
								</Field.FieldLabel>
								<Input
									id="income-rsu-foreign-income"
									inputmode="numeric"
									class="text-right tabular-nums"
									placeholder="0"
									bind:value={rsuForeignIncome}
								/>
								<Field.FieldDescription>
									調整国外所得金額に算入する RSU の国外源泉部分（円）
								</Field.FieldDescription>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="income-rsu-foreign-tax-paid">
									RSU の外国源泉税（国外部分）
								</Field.FieldLabel>
								<Input
									id="income-rsu-foreign-tax-paid"
									inputmode="numeric"
									class="text-right tabular-nums"
									placeholder="0"
									bind:value={rsuForeignTaxPaid}
								/>
								<Field.FieldDescription>
									控除対象となる RSU の外国源泉税のうち国外源泉部分（円）
								</Field.FieldDescription>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="income-local-tax-residence">住民税の区分</Field.FieldLabel>
								<Select.Root
									type="single"
									value={localTaxResidence}
									items={[...LOCAL_TAX_RESIDENCE_OPTIONS]}
									onValueChange={setLocalTaxResidence}
								>
									<Select.Trigger id="income-local-tax-residence" class="w-full">
										<Select.Value placeholder="区分を選択" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each LOCAL_TAX_RESIDENCE_OPTIONS as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
								<Field.FieldDescription>地方税の控除限度額の按分</Field.FieldDescription>
							</Field.Field>
						</div>
					</Field.FieldGroup>
				</section>
			{/if}

			{#if error !== null}
				<Alert variant="destructive">
					<AlertDescription>{error}</AlertDescription>
				</Alert>
			{/if}

			<div class="flex justify-end">
				<Button type="submit" disabled={pending}>
					{#if pending}
						<Spinner data-icon="inline-start" />
					{/if}
					計算する
				</Button>
			</div>
		</form>
	</Card.Content>
</Card.Root>

{#if result !== null && evidence !== null}
	<Card.Root class="min-w-0" data-print-hide-on-filing>
		<Card.Header class="flex flex-row flex-wrap items-start justify-between gap-4">
			<div class="flex flex-col gap-1">
				<Card.Title class="font-serif text-lg font-semibold">{result.rules_label} 所得税の計算結果</Card.Title>
				<Card.Description>所得税・復興特別所得税と申告納税額（入力は保存していません）</Card.Description>
			</div>
			<Button
				type="button"
				variant="outline"
				disabled={filingPending || lastIncomeRequest === null}
				onclick={() => void assignToFiling()}
			>
				{#if filingPending}
					<Spinner data-icon="inline-start" />
				{/if}
				申告書の欄へ割り当てる
			</Button>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<div class="flex flex-col gap-1">
				<span class="text-muted-foreground text-xs">{filingLabel}</span>
				<span class="font-serif text-4xl font-semibold tabular-nums">
					{formatYen(Math.abs(result.filing_tax))}
					<span class="text-muted-foreground ml-1 font-sans text-base font-normal">円</span>
				</span>
			</div>
			<dl class="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-3">
				{#each metaItems as item (item.label)}
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">{item.label}</dt>
						<dd class="text-sm tabular-nums">{item.value}</dd>
					</div>
				{/each}
			</dl>
			<TaxResultTable title="所得の内訳" rows={incomeRows} total={incomeTotal} />
			<TaxResultTable title="所得控除の内訳" rows={deductionRows} total={deductionTotal} />
			<TaxResultTable title="税額の内訳" rows={taxRows} total={taxTotal} />
			{#if hasForeignCredit(result.foreign_tax_credit)}
				<div class="flex flex-col gap-3">
					<h3 class="text-sm font-medium">外国税額控除</h3>
					<ForeignCreditDetail credit={result.foreign_tax_credit} />
				</div>
			{/if}
			<TaxResultEvidence
				sources={evidence.sources}
				assumptions={evidence.assumptions}
				disclaimer={evidence.disclaimer}
			/>
		</Card.Content>
	</Card.Root>
{/if}

{#if filingMapping !== null}
	<FilingMappingView mapping={filingMapping} />
{/if}
