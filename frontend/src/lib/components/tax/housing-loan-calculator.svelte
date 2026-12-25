<script lang="ts">
	import { untrack } from 'svelte';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import * as Card from '#lib/components/ui/card';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Checkbox } from '#lib/components/ui/checkbox';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import TaxResultTable from '#lib/components/tax/tax-result-table.svelte';
	import TaxResultEvidence from '#lib/components/tax/tax-result-evidence.svelte';
	import { errorMessage } from '#lib/api/errors';
	import { calculateHousingLoanCredit } from '#lib/api/tax';
	import type { HousingCategory, HousingLoanCreditResult } from '#lib/api/types';
	import { buildHousingLoanCreditRequest, HOUSING_CATEGORY_OPTIONS } from '#lib/tax-extra';
	import { formatYen } from '#lib/format';

	let { initialYear }: { initialYear: number } = $props();

	let residenceYear = $state(untrack(() => String(initialYear)));
	let totalIncome = $state('');
	let yearEndLoanBalance = $state('');
	let category = $state<HousingCategory>('zeh_level');
	let childRearing = $state(false);
	let incomeTaxBeforeCredit = $state('');
	let residentTaxableIncome = $state('');

	let result = $state<HousingLoanCreditResult | null>(null);
	let error = $state<string | null>(null);
	let pending = $state(false);

	function setCategory(value: string): void {
		const match = HOUSING_CATEGORY_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) category = match.value;
	}

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (pending) return;
		const built = buildHousingLoanCreditRequest({
			residence_year: residenceYear,
			total_income: totalIncome,
			year_end_loan_balance: yearEndLoanBalance,
			category,
			child_rearing_or_young_couple: childRearing,
			income_tax_before_credit: incomeTaxBeforeCredit,
			resident_taxable_income: residentTaxableIncome
		});
		if (!built.ok) {
			error = built.message;
			return;
		}
		pending = true;
		error = null;
		try {
			result = await calculateHousingLoanCredit(built.input);
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			pending = false;
		}
	}

	const rows = $derived(
		result === null
			? []
			: [
					{ label: '借入限度額', value: result.loan_limit },
					{ label: '控除対象の年末残高', value: result.applicable_balance },
					{ label: '控除額（税額上限前・0.7%）', value: result.credit_before_tax_cap },
					{ label: '所得税からの控除額', value: result.income_tax_credit },
					{ label: '所得税で控除しきれない額', value: result.unused_credit },
					{ label: '住民税からの控除目安', value: result.estimated_resident_tax_credit }
				]
	);
</script>

<Card.Root class="min-w-0">
	<Card.Header>
		<Card.Title class="font-serif text-lg font-semibold">住宅ローン控除</Card.Title>
		<Card.Description>
			令和7年・8年居住の新築・買取再販住宅の住宅借入金等特別控除を計算します（入力は保存しません）
		</Card.Description>
	</Card.Header>
	<Card.Content>
		<form onsubmit={submit} class="flex flex-col gap-6">
			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="housing-residence-year">居住開始年</Field.FieldLabel>
						<Input
							id="housing-residence-year"
							type="number"
							inputmode="numeric"
							step="1"
							class="max-w-40"
							value={residenceYear}
							oninput={(event) => (residenceYear = event.currentTarget.value)}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="housing-category">住宅区分</Field.FieldLabel>
						<Select.Root
							type="single"
							value={category}
							items={[...HOUSING_CATEGORY_OPTIONS]}
							onValueChange={setCategory}
						>
							<Select.Trigger id="housing-category" class="w-full">
								<Select.Value placeholder="区分" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each HOUSING_CATEGORY_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="housing-total-income">合計所得金額</Field.FieldLabel>
						<Input
							id="housing-total-income"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="6000000"
							bind:value={totalIncome}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="housing-loan-balance">年末ローン残高</Field.FieldLabel>
						<Input
							id="housing-loan-balance"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="40000000"
							bind:value={yearEndLoanBalance}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="housing-income-tax">控除前の所得税額</Field.FieldLabel>
						<Input
							id="housing-income-tax"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="180000"
							bind:value={incomeTaxBeforeCredit}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="housing-resident-taxable">住民税の課税総所得金額</Field.FieldLabel>
						<Input
							id="housing-resident-taxable"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="4000000"
							bind:value={residentTaxableIncome}
						/>
					</Field.Field>
					<Field.Field orientation="horizontal">
						<Checkbox id="housing-child-rearing" bind:checked={childRearing} />
						<Field.FieldLabel for="housing-child-rearing">
							子育て世帯・若者夫婦世帯の上乗せ対象
						</Field.FieldLabel>
					</Field.Field>
				</div>
			</Field.FieldGroup>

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

{#if result !== null}
	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">
				{result.residence_year} 年居住 住宅ローン控除の計算結果
			</Card.Title>
			<Card.Description>
				{result.eligible ? '控除対象' : '要件外（控除額 0 円）'}
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<div class="grid gap-6 sm:grid-cols-2">
				<div class="flex flex-col gap-1">
					<span class="text-muted-foreground text-xs">所得税からの控除額</span>
					<span class="font-serif text-4xl font-semibold tabular-nums">
						{formatYen(result.income_tax_credit)}
						<span class="text-muted-foreground ml-1 font-sans text-base font-normal">円</span>
					</span>
				</div>
				<div class="flex flex-col gap-1">
					<span class="text-muted-foreground text-xs">住民税からの控除目安</span>
					<span class="font-serif text-4xl font-semibold tabular-nums">
						{formatYen(result.estimated_resident_tax_credit)}
						<span class="text-muted-foreground ml-1 font-sans text-base font-normal">円</span>
					</span>
				</div>
			</div>
			<TaxResultTable title="内訳" {rows} />
			<TaxResultEvidence
				sources={result.sources}
				assumptions={result.assumptions}
				disclaimer={result.disclaimer}
			/>
		</Card.Content>
	</Card.Root>
{/if}
