<script lang="ts">
	import { untrack } from 'svelte';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import * as Card from '#lib/components/ui/card';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import TaxResultTable from '#lib/components/tax/tax-result-table.svelte';
	import TaxResultEvidence from '#lib/components/tax/tax-result-evidence.svelte';
	import { errorMessage } from '#lib/api/errors';
	import { calculateConsumptionTax } from '#lib/api/tax';
	import type {
		ConsumptionMethod,
		ConsumptionTaxResult,
		SimplifiedBusinessClass
	} from '#lib/api/types';
	import {
		buildConsumptionTaxRequest,
		CONSUMPTION_METHOD_OPTIONS,
		defaultSimplifiedSaleDraft,
		SIMPLIFIED_CLASS_OPTIONS,
		type SimplifiedSaleDraft
	} from '#lib/tax-extra';
	import { formatYen } from '#lib/format';

	let { initialYear }: { initialYear: number } = $props();

	let taxYear = $state(untrack(() => String(initialYear)));
	let method = $state<ConsumptionMethod>('two_wari_special');
	let standardSales = $state('');
	let reducedSales = $state('');
	let standardPurchases = $state('');
	let reducedPurchases = $state('');
	let simplifiedSales = $state<SimplifiedSaleDraft[]>([defaultSimplifiedSaleDraft()]);
	let interimNational = $state('');
	let interimLocal = $state('');

	let result = $state<ConsumptionTaxResult | null>(null);
	let error = $state<string | null>(null);
	let pending = $state(false);

	function setMethod(value: string): void {
		const match = CONSUMPTION_METHOD_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) method = match.value;
	}

	function setSimplifiedClass(index: number, value: string): void {
		const row = simplifiedSales[index];
		if (row === undefined) return;
		const match = SIMPLIFIED_CLASS_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) row.class = match.value as SimplifiedBusinessClass;
	}

	function addRow(): void {
		simplifiedSales = [...simplifiedSales, defaultSimplifiedSaleDraft()];
	}

	function removeRow(index: number): void {
		simplifiedSales = simplifiedSales.filter((_, i) => i !== index);
	}

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (pending) return;
		const built = buildConsumptionTaxRequest({
			tax_year: taxYear,
			method,
			standard_sales_tax_included: standardSales,
			reduced_sales_tax_included: reducedSales,
			standard_purchases_tax_included: standardPurchases,
			reduced_purchases_tax_included: reducedPurchases,
			simplified_sales: simplifiedSales,
			interim_national_tax: interimNational,
			interim_local_tax: interimLocal
		});
		if (!built.ok) {
			error = built.message;
			return;
		}
		pending = true;
		error = null;
		try {
			result = await calculateConsumptionTax(built.input);
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			pending = false;
		}
	}

	const filingLabel = $derived(
		result === null
			? ''
			: result.total_filing_tax > 0
				? '消費税及び地方消費税（納付）'
				: result.total_filing_tax < 0
					? '消費税及び地方消費税（還付）'
					: '消費税及び地方消費税'
	);

	const breakdownRows = $derived(
		result === null
			? []
			: [
					{ label: '課税標準額（標準 10%）', value: result.standard_taxable_base },
					{ label: '課税標準額（軽減 8%）', value: result.reduced_taxable_base },
					{ label: '売上に係る国税消費税額', value: result.output_national_tax },
					{ label: '控除対象仕入税額（国税分）', value: result.input_credit_national_tax },
					{ label: '差引国税消費税額', value: result.national_tax_due },
					{ label: '地方消費税額', value: result.local_tax_due },
					{ label: '中間納付（国税）', value: result.interim_national_tax },
					{ label: '中間納付（地方消費税）', value: result.interim_local_tax },
					{ label: '申告納付/還付額（国税）', value: result.filing_national_tax },
					{ label: '申告納付/還付額（地方消費税）', value: result.filing_local_tax }
				]
	);
</script>

<Card.Root class="min-w-0">
	<Card.Header>
		<Card.Title class="font-serif text-lg font-semibold">消費税の計算</Card.Title>
		<Card.Description>
			2割特例・簡易課税制度・本則課税（割戻し計算）で消費税・地方消費税を計算します（入力は保存しません）
		</Card.Description>
	</Card.Header>
	<Card.Content>
		<form onsubmit={submit} class="flex flex-col gap-6">
			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="consumption-tax-year">対象年分</Field.FieldLabel>
						<Input
							id="consumption-tax-year"
							type="number"
							inputmode="numeric"
							step="1"
							class="max-w-40"
							value={taxYear}
							oninput={(event) => (taxYear = event.currentTarget.value)}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="consumption-method">計算方式</Field.FieldLabel>
						<Select.Root
							type="single"
							value={method}
							items={[...CONSUMPTION_METHOD_OPTIONS]}
							onValueChange={setMethod}
						>
							<Select.Trigger id="consumption-method" class="w-full">
								<Select.Value placeholder="方式を選択" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each CONSUMPTION_METHOD_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
				</div>
			</Field.FieldGroup>

			{#if method === 'simplified'}
				<section class="flex flex-col gap-3">
					<div class="flex items-center justify-between gap-2">
						<h2 class="text-sm font-medium">事業区分別の課税売上（税込）</h2>
						<Button type="button" variant="outline" size="sm" onclick={addRow}>区分を追加</Button>
					</div>
					{#each simplifiedSales as row, index (index)}
						<div class="grid gap-3 rounded-md border p-3 sm:grid-cols-4 sm:items-end">
							<Field.Field>
								<Field.FieldLabel for="simplified-{index}-class">事業区分</Field.FieldLabel>
								<Select.Root
									type="single"
									value={row.class}
									items={[...SIMPLIFIED_CLASS_OPTIONS]}
									onValueChange={(value) => setSimplifiedClass(index, value)}
								>
									<Select.Trigger id="simplified-{index}-class" class="w-full">
										<Select.Value placeholder="区分" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each SIMPLIFIED_CLASS_OPTIONS as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="simplified-{index}-std">標準 10% 売上</Field.FieldLabel>
								<Input
									id="simplified-{index}-std"
									inputmode="numeric"
									class="text-right tabular-nums"
									placeholder="0"
									bind:value={row.standard_sales_tax_included}
								/>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="simplified-{index}-red">軽減 8% 売上</Field.FieldLabel>
								<Input
									id="simplified-{index}-red"
									inputmode="numeric"
									class="text-right tabular-nums"
									placeholder="0"
									bind:value={row.reduced_sales_tax_included}
								/>
							</Field.Field>
							<Button
								type="button"
								variant="ghost"
								size="sm"
								disabled={simplifiedSales.length <= 1}
								onclick={() => removeRow(index)}
							>
								削除
							</Button>
						</div>
					{/each}
				</section>
			{:else}
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.FieldLabel for="consumption-std-sales">標準税率10% 税込売上</Field.FieldLabel>
							<Input
								id="consumption-std-sales"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={standardSales}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="consumption-red-sales">軽減税率8% 税込売上</Field.FieldLabel>
							<Input
								id="consumption-red-sales"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={reducedSales}
							/>
						</Field.Field>
						{#if method === 'standard'}
							<Field.Field>
								<Field.FieldLabel for="consumption-std-purchases">標準税率10% 税込仕入</Field.FieldLabel>
								<Input
									id="consumption-std-purchases"
									inputmode="numeric"
									class="text-right tabular-nums"
									placeholder="0"
									bind:value={standardPurchases}
								/>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="consumption-red-purchases">軽減税率8% 税込仕入</Field.FieldLabel>
								<Input
									id="consumption-red-purchases"
									inputmode="numeric"
									class="text-right tabular-nums"
									placeholder="0"
									bind:value={reducedPurchases}
								/>
							</Field.Field>
						{/if}
					</div>
				</Field.FieldGroup>
			{/if}

			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="consumption-interim-national">中間納付（国税）</Field.FieldLabel>
						<Input
							id="consumption-interim-national"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="0"
							bind:value={interimNational}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="consumption-interim-local">中間納付（地方消費税）</Field.FieldLabel>
						<Input
							id="consumption-interim-local"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="0"
							bind:value={interimLocal}
						/>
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
				{result.tax_year} 年分 消費税の計算結果
			</Card.Title>
			<Card.Description>国税・地方消費税の合計（入力・結果は保存していません）</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<div class="flex flex-col gap-1">
				<span class="text-muted-foreground text-xs">{filingLabel}</span>
				<span class="font-serif text-4xl font-semibold tabular-nums">
					{formatYen(Math.abs(result.total_filing_tax))}
					<span class="text-muted-foreground ml-1 font-sans text-base font-normal">円</span>
				</span>
			</div>
			<TaxResultTable
				title="内訳"
				rows={breakdownRows}
				total={{ label: '合計納付/還付額', value: result.total_filing_tax }}
			/>
			<TaxResultEvidence
				sources={result.sources}
				assumptions={result.assumptions}
				disclaimer={result.disclaimer}
			/>
		</Card.Content>
	</Card.Root>
{/if}
