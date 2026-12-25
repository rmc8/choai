<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Tabs from '#lib/components/ui/tabs';
	import AccountsPanel from '#lib/components/securities/accounts-panel.svelte';
	import InstrumentsPanel from '#lib/components/securities/instruments-panel.svelte';
	import TransactionsPanel from '#lib/components/securities/transactions-panel.svelte';
	import IncomePanel from '#lib/components/securities/income-panel.svelte';
	import RsuPanel from '#lib/components/securities/rsu-panel.svelte';
	import CarryoversPanel from '#lib/components/securities/carryovers-panel.svelte';
	import { SECURITIES_TABS, isSecuritiesTab, type SecuritiesTab } from '#lib/securities';

	let { data } = $props();

	let tab = $state<SecuritiesTab>(untrack(() => data.tab));

	function changeTab(value: string | undefined): void {
		if (!isSecuritiesTab(value)) return;
		tab = value;
		void goto(`/securities?tab=${value}`, { replaceState: true });
	}
</script>

<PageHeader
	title="証券台帳"
	description="証券口座・銘柄・取引・受給・繰越の記録（円換算はスナップショットで固定）"
/>

<Tabs.Root bind:value={tab} onValueChange={changeTab}>
	<Tabs.List>
		{#each SECURITIES_TABS as item (item.value)}
			<Tabs.Trigger value={item.value}>{item.label}</Tabs.Trigger>
		{/each}
	</Tabs.List>
	<Tabs.Content value="accounts" class="min-w-0">
		<AccountsPanel accounts={data.accounts} />
	</Tabs.Content>
	<Tabs.Content value="instruments" class="min-w-0">
		<InstrumentsPanel instruments={data.instruments} />
	</Tabs.Content>
	<Tabs.Content value="transactions" class="min-w-0">
		<TransactionsPanel
			accounts={data.accounts}
			instruments={data.instruments}
			transactions={data.transactions}
		/>
	</Tabs.Content>
	<Tabs.Content value="income" class="min-w-0">
		<IncomePanel accounts={data.accounts} instruments={data.instruments} income={data.income} />
	</Tabs.Content>
	<Tabs.Content value="rsu" class="min-w-0">
		<RsuPanel accounts={data.accounts} instruments={data.instruments} rsuVests={data.rsuVests} />
	</Tabs.Content>
	<Tabs.Content value="carryovers" class="min-w-0">
		<CarryoversPanel
			lossCarryovers={data.lossCarryovers}
			foreignTaxCarryovers={data.foreignTaxCarryovers}
		/>
	</Tabs.Content>
</Tabs.Root>
