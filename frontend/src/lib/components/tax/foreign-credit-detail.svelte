<script lang="ts">
	import * as Table from '#lib/components/ui/table';
	import Amount from '#lib/components/reports/amount.svelte';
	import TaxResultTable from '#lib/components/tax/tax-result-table.svelte';
	import type { ForeignTaxCreditResult } from '#lib/api/types';

	let { credit }: { credit: ForeignTaxCreditResult } = $props();

	const currentCredit = $derived(
		credit.income_tax_credit +
			credit.reconstruction_tax_credit +
			credit.prefectural_tax_credit +
			credit.municipal_tax_credit
	);
	const carriedCredit = $derived(
		credit.carried_income_tax_credit +
			credit.carried_prefectural_tax_credit +
			credit.carried_municipal_tax_credit
	);

	const limitRows = $derived([
		{ label: '調整国外所得金額', value: credit.adjusted_foreign_income },
		{ label: '所得税の控除限度額', value: credit.income_tax_limit },
		{ label: '復興特別所得税の控除限度額', value: credit.reconstruction_tax_limit },
		{ label: '道府県民税の控除限度額', value: credit.prefectural_tax_limit },
		{ label: '市町村民税の控除限度額', value: credit.municipal_tax_limit }
	]);
	const currentRows = $derived([
		{ label: '所得税', value: credit.income_tax_credit },
		{ label: '復興特別所得税', value: credit.reconstruction_tax_credit },
		{ label: '道府県民税', value: credit.prefectural_tax_credit },
		{ label: '市町村民税', value: credit.municipal_tax_credit }
	]);
	const carriedRows = $derived([
		{ label: '所得税', value: credit.carried_income_tax_credit },
		{ label: '道府県民税', value: credit.carried_prefectural_tax_credit },
		{ label: '市町村民税', value: credit.carried_municipal_tax_credit }
	]);
	const marginRows = $derived([
		{ label: '控除限度超過額', value: credit.excess_current_year },
		{ label: '所得税の控除余裕額', value: credit.income_margin_current_year },
		{ label: '道府県民税の控除余裕額', value: credit.prefectural_margin_current_year },
		{ label: '市町村民税の控除余裕額', value: credit.municipal_margin_current_year }
	]);
</script>

<div class="flex flex-col gap-6">
	<TaxResultTable
		title="控除限度額"
		rows={limitRows}
		total={{ label: '地方税の控除限度額', value: credit.local_tax_limit }}
	/>
	<TaxResultTable
		title="控除額（当年）"
		rows={currentRows}
		total={{ label: '当年分の控除額合計', value: currentCredit }}
	/>
	<TaxResultTable
		title="控除額（繰越）"
		rows={carriedRows}
		total={{ label: '繰越分の控除額合計', value: carriedCredit }}
	/>
	<TaxResultTable title="超過額と余裕額" rows={marginRows} />
	{#if credit.carryover_used.length > 0}
		<div class="flex flex-col gap-2">
			<h3 class="text-sm font-medium">繰越控除で控除した額</h3>
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>年分</Table.Head>
						<Table.Head class="text-right">所得税</Table.Head>
						<Table.Head class="text-right">道府県民税</Table.Head>
						<Table.Head class="text-right">市町村民税</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each credit.carryover_used as row (row.year)}
						<Table.Row>
							<Table.Cell class="whitespace-nowrap">{row.year} 年分</Table.Cell>
							<Table.Cell class="text-right tabular-nums"><Amount value={row.income_tax} /></Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								<Amount value={row.prefectural_tax} />
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								<Amount value={row.municipal_tax} />
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
	{/if}
	{#if credit.carryover_out.length > 0}
		<div class="flex flex-col gap-2">
			<h3 class="text-sm font-medium">翌年への繰越</h3>
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>年分</Table.Head>
						<Table.Head class="text-right">控除限度超過額</Table.Head>
						<Table.Head class="text-right">所得税の控除余裕額</Table.Head>
						<Table.Head class="text-right">道府県民税の控除余裕額</Table.Head>
						<Table.Head class="text-right">市町村民税の控除余裕額</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each credit.carryover_out as row (row.year)}
						<Table.Row>
							<Table.Cell class="whitespace-nowrap">{row.year} 年分</Table.Cell>
							<Table.Cell class="text-right tabular-nums"><Amount value={row.excess} /></Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								<Amount value={row.income_margin} />
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								<Amount value={row.prefectural_margin} />
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								<Amount value={row.municipal_margin} />
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
	{/if}
</div>
