<script lang="ts">
	import { untrack } from 'svelte';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import * as Card from '#lib/components/ui/card';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import TaxResultEvidence from '#lib/components/tax/tax-result-evidence.svelte';
	import ForeignCreditDetail from '#lib/components/tax/foreign-credit-detail.svelte';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import { errorMessage } from '#lib/api/errors';
	import { calculateForeignTaxCredit } from '#lib/api/tax';
	import type { ForeignTaxCreditResult, LocalTaxResidence } from '#lib/api/types';
	import {
		LOCAL_TAX_RESIDENCE_OPTIONS,
		buildForeignTaxCreditRequest,
		defaultCarryoverDraft,
		type CarryoverDraft
	} from '#lib/tax';
	import { formatYen } from '#lib/format';

	let { initialYear }: { initialYear: number } = $props();

	let taxYear = $state(untrack(() => String(initialYear)));
	let incomeTaxBeforeCredit = $state('');
	let reconstructionTaxBeforeCredit = $state('');
	let totalIncomeAmount = $state('');
	let foreignIncome = $state('');
	let foreignTaxPaid = $state('');
	let localTaxResidence = $state<LocalTaxResidence>('non_designated_city');
	let carryovers = $state<CarryoverDraft[]>([]);

	let result = $state<ForeignTaxCreditResult | null>(null);
	let error = $state<string | null>(null);
	let pending = $state(false);

	function setLocalTaxResidence(value: string): void {
		const match = LOCAL_TAX_RESIDENCE_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) localTaxResidence = match.value;
	}

	function addCarryover(): void {
		carryovers.push(defaultCarryoverDraft());
	}

	function removeCarryover(index: number): void {
		carryovers.splice(index, 1);
	}

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (pending) return;
		const built = buildForeignTaxCreditRequest({
			tax_year: taxYear,
			income_tax_before_credit: incomeTaxBeforeCredit,
			reconstruction_tax_before_credit: reconstructionTaxBeforeCredit,
			total_income_amount: totalIncomeAmount,
			foreign_income: foreignIncome,
			foreign_tax_paid: foreignTaxPaid,
			local_tax_residence: localTaxResidence,
			carryovers: carryovers.map((row) => ({ ...row }))
		});
		if (!built.ok) {
			error = built.message;
			return;
		}
		pending = true;
		error = null;
		try {
			result = await calculateForeignTaxCredit(built.input);
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			pending = false;
		}
	}

	const currentCredit = $derived(
		result === null
			? 0
			: result.income_tax_credit +
					result.reconstruction_tax_credit +
					result.prefectural_tax_credit +
					result.municipal_tax_credit
	);
	const carriedCredit = $derived(
		result === null
			? 0
			: result.carried_income_tax_credit +
					result.carried_prefectural_tax_credit +
					result.carried_municipal_tax_credit
	);
	const totalCredit = $derived(currentCredit + carriedCredit);

	const metaItems = $derived(
		result === null
			? []
			: [
					{ label: '当年分の控除額', value: `${formatYen(currentCredit)} 円` },
					{ label: '繰越分の控除額', value: `${formatYen(carriedCredit)} 円` },
					{ label: '控除限度額（所得税）', value: `${formatYen(result.income_tax_limit)} 円` },
					{ label: '控除限度額（地方税計）', value: `${formatYen(result.local_tax_limit)} 円` }
				]
	);
</script>

<Card.Root>
	<Card.Header>
		<Card.Title class="font-serif text-lg font-semibold">外国税額控除の計算</Card.Title>
		<Card.Description>
			国外所得と控除対象外国所得税額から控除限度額・控除額・翌年への繰越を計算します（入力は保存しません）
		</Card.Description>
	</Card.Header>
	<Card.Content>
		<form onsubmit={submit} class="flex flex-col gap-6">
			<section class="flex flex-col gap-4">
				<h2 class="text-sm font-medium">年分と税額</h2>
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.FieldLabel for="foreign-tax-year">対象年分</Field.FieldLabel>
							<Input
								id="foreign-tax-year"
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
						<Field.Field>
							<Field.FieldLabel for="foreign-income-tax-before-credit">その年分の所得税の額</Field.FieldLabel>
							<Input
								id="foreign-income-tax-before-credit"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={incomeTaxBeforeCredit}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="foreign-reconstruction-tax-before-credit">
								その年分の復興特別所得税の額
							</Field.FieldLabel>
							<Input
								id="foreign-reconstruction-tax-before-credit"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={reconstructionTaxBeforeCredit}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="foreign-foreign-tax-paid">控除対象外国所得税額</Field.FieldLabel>
							<Input
								id="foreign-foreign-tax-paid"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={foreignTaxPaid}
							/>
						</Field.Field>
					</div>
				</Field.FieldGroup>
			</section>

			<section class="flex flex-col gap-4">
				<h2 class="text-sm font-medium">所得と住民税</h2>
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.FieldLabel for="foreign-total-income-amount">所得総額</Field.FieldLabel>
							<Input
								id="foreign-total-income-amount"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={totalIncomeAmount}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="foreign-foreign-income">国外所得金額</Field.FieldLabel>
							<Input
								id="foreign-foreign-income"
								inputmode="numeric"
								class="text-right tabular-nums"
								placeholder="0"
								bind:value={foreignIncome}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="foreign-local-tax-residence">住民税の区分</Field.FieldLabel>
							<Select.Root
								type="single"
								value={localTaxResidence}
								items={[...LOCAL_TAX_RESIDENCE_OPTIONS]}
								onValueChange={setLocalTaxResidence}
							>
								<Select.Trigger id="foreign-local-tax-residence" class="w-full">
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
						</Field.Field>
					</div>
				</Field.FieldGroup>
			</section>

			<section class="flex flex-col gap-4">
				<div class="flex items-center justify-between">
					<h2 class="text-sm font-medium">前年以前 3 年内の繰越残高</h2>
					<Button type="button" variant="outline" size="sm" onclick={addCarryover}>
						<PlusIcon data-icon="inline-start" />
						繰越を追加
					</Button>
				</div>
				{#if carryovers.length === 0}
					<p class="text-muted-foreground text-sm">繰越残高はありません（任意）</p>
				{:else}
					<div class="flex flex-col gap-3">
						{#each carryovers as carryover, index (index)}
							<div
								class="grid gap-3 rounded-md border p-3 sm:grid-cols-[6rem_repeat(4,minmax(0,1fr))_auto] sm:items-end"
							>
								<Field.Field>
									<Field.FieldLabel for="carryover-{index}-year">年</Field.FieldLabel>
									<Input
										id="carryover-{index}-year"
										inputmode="numeric"
										class="text-right tabular-nums"
										placeholder="0"
										bind:value={carryover.year}
									/>
								</Field.Field>
								<Field.Field>
									<Field.FieldLabel for="carryover-{index}-excess">控除限度超過額</Field.FieldLabel>
									<Input
										id="carryover-{index}-excess"
										inputmode="numeric"
										class="text-right tabular-nums"
										placeholder="0"
										bind:value={carryover.excess}
									/>
								</Field.Field>
								<Field.Field>
									<Field.FieldLabel for="carryover-{index}-income-margin">所得税余裕額</Field.FieldLabel>
									<Input
										id="carryover-{index}-income-margin"
										inputmode="numeric"
										class="text-right tabular-nums"
										placeholder="0"
										bind:value={carryover.income_margin}
									/>
								</Field.Field>
								<Field.Field>
									<Field.FieldLabel for="carryover-{index}-prefectural-margin">
										道府県余裕額
									</Field.FieldLabel>
									<Input
										id="carryover-{index}-prefectural-margin"
										inputmode="numeric"
										class="text-right tabular-nums"
										placeholder="0"
										bind:value={carryover.prefectural_margin}
									/>
								</Field.Field>
								<Field.Field>
									<Field.FieldLabel for="carryover-{index}-municipal-margin">市町村余裕額</Field.FieldLabel>
									<Input
										id="carryover-{index}-municipal-margin"
										inputmode="numeric"
										class="text-right tabular-nums"
										placeholder="0"
										bind:value={carryover.municipal_margin}
									/>
								</Field.Field>
								<Button
									type="button"
									variant="outline"
									size="icon"
									aria-label="繰越 {index + 1} 行目を削除"
									onclick={() => removeCarryover(index)}
								>
									<Trash2Icon data-icon="inline-start" />
								</Button>
							</div>
						{/each}
					</div>
				{/if}
			</section>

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
	<Card.Root>
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">外国税額控除の計算結果</Card.Title>
			<Card.Description>控除限度額・控除額・翌年への繰越（入力は保存していません）</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<div class="flex flex-col gap-1">
				<span class="text-muted-foreground text-xs">控除額合計（当年 + 繰越）</span>
				<span class="font-serif text-4xl font-semibold tabular-nums">
					{formatYen(totalCredit)}
					<span class="text-muted-foreground ml-1 font-sans text-base font-normal">円</span>
				</span>
			</div>
			<dl class="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-4">
				{#each metaItems as item (item.label)}
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">{item.label}</dt>
						<dd class="text-sm tabular-nums">{item.value}</dd>
					</div>
				{/each}
			</dl>
			<ForeignCreditDetail credit={result} />
			<TaxResultEvidence
				sources={result.sources}
				assumptions={result.assumptions}
				disclaimer={result.disclaimer}
			/>
		</Card.Content>
	</Card.Root>
{/if}
