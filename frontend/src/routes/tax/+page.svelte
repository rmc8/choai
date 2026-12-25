<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Tabs from '#lib/components/ui/tabs';
	import IncomeCalculator from '#lib/components/tax/income-calculator.svelte';
	import ForeignCreditCalculator from '#lib/components/tax/foreign-credit-calculator.svelte';
	import SecuritiesCalculator from '#lib/components/tax/securities-calculator.svelte';
	import ConsumptionCalculator from '#lib/components/tax/consumption-calculator.svelte';
	import ResidentCalculator from '#lib/components/tax/resident-calculator.svelte';
	import HousingLoanCalculator from '#lib/components/tax/housing-loan-calculator.svelte';
	import type { TaxTab } from '#lib/tax';

	let { data } = $props();

	let tab = $state<TaxTab>(untrack(() => data.tab));

	$effect(() => {
		tab = data.tab;
	});

	function changeTab(value: string | undefined): void {
		if (
			value !== 'income' &&
			value !== 'foreign' &&
			value !== 'securities' &&
			value !== 'consumption' &&
			value !== 'resident' &&
			value !== 'housing'
		)
			return;
		tab = value;
		void goto(`/tax?tab=${value}`, { replaceState: true });
	}
</script>

<PageHeader
	title="税額計算"
	description="所得税・各種控除・消費税・住民税・ふるさと納税"
/>

<Tabs.Root bind:value={tab} onValueChange={changeTab}>
	<Tabs.List class="flex-wrap">
		<Tabs.Trigger value="income">所得税</Tabs.Trigger>
		<Tabs.Trigger value="foreign">外国税額控除</Tabs.Trigger>
		<Tabs.Trigger value="securities">証券</Tabs.Trigger>
		<Tabs.Trigger value="consumption">消費税</Tabs.Trigger>
		<Tabs.Trigger value="resident">住民税・ふるさと納税</Tabs.Trigger>
		<Tabs.Trigger value="housing">住宅ローン控除</Tabs.Trigger>
	</Tabs.List>
	<Tabs.Content value="income" class="min-w-0">
		<IncomeCalculator initialYear={data.year} />
	</Tabs.Content>
	<Tabs.Content value="foreign" class="min-w-0">
		<ForeignCreditCalculator initialYear={data.year} />
	</Tabs.Content>
	<Tabs.Content value="securities" class="min-w-0">
		<SecuritiesCalculator
			initialYear={data.year}
			accounts={data.accounts}
			instruments={data.instruments}
		/>
	</Tabs.Content>
	<Tabs.Content value="consumption" class="min-w-0">
		<ConsumptionCalculator initialYear={data.year} />
	</Tabs.Content>
	<Tabs.Content value="resident" class="min-w-0">
		<ResidentCalculator initialYear={data.year} />
	</Tabs.Content>
	<Tabs.Content value="housing" class="min-w-0">
		<HousingLoanCalculator initialYear={data.year} />
	</Tabs.Content>
</Tabs.Root>
