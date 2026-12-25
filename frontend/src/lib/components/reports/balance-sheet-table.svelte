<script lang="ts">
	import * as Table from '#lib/components/ui/table';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import Amount from '#lib/components/reports/amount.svelte';
	import type { BalanceSheet } from '#lib/api/types';

	let { report }: { report: BalanceSheet } = $props();

	const isEmpty = $derived(
		report.assets.length === 0 &&
			report.liabilities.length === 0 &&
			report.equity.length === 0 &&
			report.net_income === 0
	);
</script>

{#if isEmpty}
	<Empty>
		<EmptyHeader>
			<EmptyTitle>貸借対照表のデータがありません</EmptyTitle>
			<EmptyDescription>仕訳や期首残高を登録すると反映されます。</EmptyDescription>
		</EmptyHeader>
	</Empty>
{:else}
	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>科目</Table.Head>
				<Table.Head class="text-right">金額</Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			<Table.Row class="bg-muted/50">
				<Table.Cell colspan={2} class="font-medium">資産</Table.Cell>
			</Table.Row>
			{#each report.assets as row (row.account.code)}
				<Table.Row>
					<Table.Cell>
						<span class="font-mono">{row.account.code}</span> {row.account.name}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.amount} /></Table.Cell>
				</Table.Row>
			{/each}
			<Table.Row>
				<Table.Cell class="font-medium">資産合計</Table.Cell>
				<Table.Cell class="text-right font-medium tabular-nums">
					<Amount value={report.total_assets} />
				</Table.Cell>
			</Table.Row>
			<Table.Row class="bg-muted/50">
				<Table.Cell colspan={2} class="font-medium">負債</Table.Cell>
			</Table.Row>
			{#each report.liabilities as row (row.account.code)}
				<Table.Row>
					<Table.Cell>
						<span class="font-mono">{row.account.code}</span> {row.account.name}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.amount} /></Table.Cell>
				</Table.Row>
			{/each}
			<Table.Row>
				<Table.Cell class="font-medium">負債合計</Table.Cell>
				<Table.Cell class="text-right font-medium tabular-nums">
					<Amount value={report.total_liabilities} />
				</Table.Cell>
			</Table.Row>
			<Table.Row class="bg-muted/50">
				<Table.Cell colspan={2} class="font-medium">純資産</Table.Cell>
			</Table.Row>
			{#each report.equity as row (row.account.code)}
				<Table.Row>
					<Table.Cell>
						<span class="font-mono">{row.account.code}</span> {row.account.name}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.amount} /></Table.Cell>
				</Table.Row>
			{/each}
			<Table.Row>
				<Table.Cell>当期純利益</Table.Cell>
				<Table.Cell class="text-right tabular-nums"><Amount value={report.net_income} /></Table.Cell>
			</Table.Row>
			<Table.Row>
				<Table.Cell class="font-medium">純資産合計</Table.Cell>
				<Table.Cell class="text-right font-medium tabular-nums">
					<Amount value={report.total_equity + report.net_income} />
				</Table.Cell>
			</Table.Row>
		</Table.Body>
		<Table.Footer class="border-t-foreground/20">
			<Table.Row>
				<Table.Cell class="font-semibold">負債・純資産合計</Table.Cell>
				<Table.Cell class="text-right font-semibold tabular-nums">
					<Amount value={report.total_liabilities_and_equity} />
				</Table.Cell>
			</Table.Row>
		</Table.Footer>
	</Table.Root>
{/if}
