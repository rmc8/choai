<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Tabs from '#lib/components/ui/tabs';
	import RatesPanel from '#lib/components/fx/rates-panel.svelte';
	import ConvertPanel from '#lib/components/fx/convert-panel.svelte';
	import { isFxTab, type FxTab } from '#lib/fx';

	let { data } = $props();

	let tab = $state<FxTab>(untrack(() => data.tab));

	$effect(() => {
		tab = data.tab;
	});

	function changeTab(value: string | undefined): void {
		if (!isFxTab(value)) return;
		tab = value;
		void goto(`/fx?tab=${value}`, { replaceState: true });
	}
</script>

<PageHeader title="為替レート" description="為替レートの登録・参照と USD から円への換算" />

<Tabs.Root bind:value={tab} onValueChange={changeTab}>
	<Tabs.List>
		<Tabs.Trigger value="rates">一覧・登録</Tabs.Trigger>
		<Tabs.Trigger value="convert">参照・換算</Tabs.Trigger>
	</Tabs.List>
	<Tabs.Content value="rates" class="min-w-0">
		<RatesPanel rates={data.rates} />
	</Tabs.Content>
	<Tabs.Content value="convert" class="min-w-0">
		<ConvertPanel />
	</Tabs.Content>
</Tabs.Root>
