<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Tabs from '#lib/components/ui/tabs';
	import ImportPanel from '#lib/components/data/import-panel.svelte';
	import BackupPanel from '#lib/components/data/backup-panel.svelte';
	import { isDataTab, type DataTab } from '#lib/data';

	let { data } = $props();

	let tab = $state<DataTab>(untrack(() => data.tab));

	$effect(() => {
		tab = data.tab;
	});

	function changeTab(value: string | undefined): void {
		if (!isDataTab(value)) return;
		tab = value;
		void goto(`/data?tab=${value}`, { replaceState: true });
	}
</script>

<PageHeader title="データ管理" description="CSV 取込とバックアップ・エクスポート" />

<Tabs.Root bind:value={tab} onValueChange={changeTab}>
	<Tabs.List>
		<Tabs.Trigger value="import">CSV 取込</Tabs.Trigger>
		<Tabs.Trigger value="backup">バックアップ・エクスポート</Tabs.Trigger>
	</Tabs.List>
	<Tabs.Content value="import" class="min-w-0">
		<ImportPanel accounts={data.accounts} sources={data.sources} />
	</Tabs.Content>
	<Tabs.Content value="backup" class="min-w-0">
		<BackupPanel />
	</Tabs.Content>
</Tabs.Root>
