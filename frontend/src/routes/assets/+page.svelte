<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Tabs from '#lib/components/ui/tabs';
	import AssetsPanel from '#lib/components/assets/assets-panel.svelte';
	import DepreciationPanel from '#lib/components/assets/depreciation-panel.svelte';
	import { isAssetsTab, type AssetsTab } from '#lib/assets';

	let { data } = $props();

	let tab = $state<AssetsTab>(untrack(() => data.tab));

	$effect(() => {
		tab = data.tab;
	});

	function changeTab(value: string | undefined): void {
		if (!isAssetsTab(value)) return;
		tab = value;
		const yearQuery =
			value === 'depreciation' && data.selectedYear !== null ? `&year=${data.selectedYear}` : '';
		void goto(`/assets?tab=${value}${yearQuery}`, { replaceState: true });
	}
</script>

<PageHeader title="固定資産" description="固定資産台帳と減価償却費のスケジュール・記帳" />

<Tabs.Root bind:value={tab} onValueChange={changeTab}>
	<Tabs.List>
		<Tabs.Trigger value="list">資産一覧</Tabs.Trigger>
		<Tabs.Trigger value="depreciation">減価償却</Tabs.Trigger>
	</Tabs.List>
	<Tabs.Content value="list" class="min-w-0">
		<AssetsPanel
			assets={data.assets}
			accounts={data.accounts}
			defaultThroughYear={data.defaultThroughYear}
		/>
	</Tabs.Content>
	<Tabs.Content value="depreciation" class="min-w-0">
		<DepreciationPanel
			fiscalYears={data.fiscalYears}
			selectedYear={data.selectedYear}
			assets={data.assets}
			posts={data.posts}
		/>
	</Tabs.Content>
</Tabs.Root>
