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
	import { calculateResidentTax, estimateFurusatoLimit } from '#lib/api/tax';
	import type { FurusatoLimitResult, ResidentTaxResult } from '#lib/api/types';
	import { buildResidentTaxRequest, MARGINAL_RATE_OPTIONS } from '#lib/tax-extra';
	import { formatYen } from '#lib/format';

	let { initialYear }: { initialYear: number } = $props();

	let taxYear = $state(untrack(() => String(initialYear)));
	let totalIncome = $state('');
	let deductionsExcludingBasic = $state('');
	let humanDeductionDiff = $state('50000');
	let marginalRate = $state('10');
	let furusatoDonation = $state('');
	let includePerCapitaTax = $state(true);

	let result = $state<ResidentTaxResult | null>(null);
	let limitResult = $state<FurusatoLimitResult | null>(null);
	let error = $state<string | null>(null);
	let pending = $state(false);

	async function calculate(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (pending) return;
		const built = buildResidentTaxRequest({
			tax_year: taxYear,
			total_income: totalIncome,
			deductions_excluding_basic: deductionsExcludingBasic,
			human_deduction_diff: humanDeductionDiff,
			income_tax_marginal_rate_percent: marginalRate,
			furusato_donation: furusatoDonation,
			include_per_capita_tax: includePerCapitaTax
		});
		if (!built.ok) {
			error = built.message;
			return;
		}
		pending = true;
		error = null;
		try {
			const [resident, limit] = await Promise.all([
				calculateResidentTax(built.input),
				estimateFurusatoLimit(built.input)
			]);
			result = resident;
			limitResult = limit;
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			pending = false;
		}
	}

	const residentRows = $derived(
		result === null
			? []
			: [
					{ label: '基礎控除', value: result.basic_deduction },
					{ label: '課税所得金額', value: result.taxable_income },
					{ label: '所得割額（調整控除前）', value: result.income_levy_before_credits },
					{ label: '調整控除', value: result.adjustment_credit },
					{ label: '所得割額（ふるさと納税控除前）', value: result.income_levy_before_furusato },
					{ label: '所得割額（控除後）', value: result.income_levy },
					{ label: '均等割', value: result.per_capita_tax },
					{ label: '森林環境税', value: result.forest_environment_tax }
				]
	);

	const furusatoRows = $derived(
		result === null
			? []
			: [
					{ label: '寄附金額', value: result.furusato.donation },
					{ label: '所得税からの控除（復興税含む）', value: result.furusato.income_tax_deduction },
					{ label: '住民税基本分（10%）', value: result.furusato.resident_basic_credit },
					{ label: '住民税特例分（上限前）', value: result.furusato.resident_special_credit_raw },
					{
						label: '住民税特例分の上限（所得割 20%）',
						value: result.furusato.resident_special_credit_limit
					},
					{ label: '住民税特例分（控除額）', value: result.furusato.resident_special_credit },
					{ label: '実質自己負担', value: result.furusato.net_self_burden }
				]
	);
</script>

<Card.Root class="min-w-0">
	<Card.Header>
		<Card.Title class="font-serif text-lg font-semibold">住民税・ふるさと納税</Card.Title>
		<Card.Description>
			個人住民税の年額、ふるさと納税の控除内訳と推定上限額を計算します（入力は保存しません）
		</Card.Description>
	</Card.Header>
	<Card.Content>
		<form onsubmit={calculate} class="flex flex-col gap-6">
			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="resident-tax-year">対象年分（所得）</Field.FieldLabel>
						<Input
							id="resident-tax-year"
							type="number"
							inputmode="numeric"
							step="1"
							class="max-w-40"
							value={taxYear}
							oninput={(event) => (taxYear = event.currentTarget.value)}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="resident-marginal-rate">所得税の限界税率</Field.FieldLabel>
						<Select.Root
							type="single"
							value={marginalRate}
							items={[...MARGINAL_RATE_OPTIONS]}
							onValueChange={(value) => (marginalRate = value)}
						>
							<Select.Trigger id="resident-marginal-rate" class="w-full">
								<Select.Value placeholder="税率" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each MARGINAL_RATE_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="resident-total-income">合計所得金額</Field.FieldLabel>
						<Input
							id="resident-total-income"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="4000000"
							bind:value={totalIncome}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="resident-deductions">基礎控除以外の所得控除</Field.FieldLabel>
						<Input
							id="resident-deductions"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="600000"
							bind:value={deductionsExcludingBasic}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="resident-human-diff">人的控除差の合計</Field.FieldLabel>
						<Input
							id="resident-human-diff"
							inputmode="numeric"
							class="text-right tabular-nums"
							bind:value={humanDeductionDiff}
						/>
						<Field.FieldDescription>基礎控除差 50,000 円を含む</Field.FieldDescription>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="resident-furusato">ふるさと納税額</Field.FieldLabel>
						<Input
							id="resident-furusato"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="0"
							bind:value={furusatoDonation}
						/>
					</Field.Field>
					<Field.Field orientation="horizontal">
						<Checkbox id="resident-per-capita" bind:checked={includePerCapitaTax} />
						<Field.FieldLabel for="resident-per-capita">
							均等割（4,000 円）と森林環境税（1,000 円）を含める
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

{#if result !== null && limitResult !== null}
	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">
				{result.tax_year} 年分 住民税・ふるさと納税の計算結果
			</Card.Title>
			<Card.Description>入力・結果は保存していません</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<div class="grid gap-6 sm:grid-cols-2">
				<div class="flex flex-col gap-1">
					<span class="text-muted-foreground text-xs">住民税・森林環境税（年額）</span>
					<span class="font-serif text-4xl font-semibold tabular-nums">
						{formatYen(result.total_tax)}
						<span class="text-muted-foreground ml-1 font-sans text-base font-normal">円</span>
					</span>
				</div>
				<div class="flex flex-col gap-1">
					<span class="text-muted-foreground text-xs">ふるさと納税 推定上限額（目安）</span>
					<span class="font-serif text-4xl font-semibold tabular-nums">
						{formatYen(limitResult.estimated_limit)}
						<span class="text-muted-foreground ml-1 font-sans text-base font-normal">円</span>
					</span>
				</div>
			</div>
			<TaxResultTable
				title="住民税の内訳"
				rows={residentRows}
				total={{ label: '合計年額', value: result.total_tax }}
			/>
			<TaxResultTable
				title="ふるさと納税の控除内訳"
				rows={furusatoRows}
				total={{ label: '控除合計', value: result.furusato.total_credit }}
			/>
			<TaxResultEvidence
				sources={result.sources}
				assumptions={result.assumptions}
				disclaimer={result.disclaimer}
			/>
		</Card.Content>
	</Card.Root>
{/if}
