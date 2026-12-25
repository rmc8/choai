<script lang="ts">
	import * as Table from '#lib/components/ui/table';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import Amount from '#lib/components/reports/amount.svelte';
	import type { ProfitAndLoss } from '#lib/api/types';

	let { report }: { report: ProfitAndLoss } = $props();
</script>

{#if report.revenues.length === 0 && report.expenses.length === 0}
	<Empty>
		<EmptyHeader>
			<EmptyTitle>損益のデータがありません</EmptyTitle>
			<EmptyDescription>収益・費用の仕訳を登録すると損益計算書に反映されます。</EmptyDescription>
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
				<Table.Cell colspan={2} class="font-medium">収益</Table.Cell>
			</Table.Row>
			{#each report.revenues as row (row.account.code)}
				<Table.Row>
					<Table.Cell>
						<span class="font-mono">{row.account.code}</span> {row.account.name}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.amount} /></Table.Cell>
				</Table.Row>
			{/each}
			<Table.Row>
				<Table.Cell class="font-medium">収益合計</Table.Cell>
				<Table.Cell class="text-right font-medium tabular-nums">
					<Amount value={report.total_revenue} />
				</Table.Cell>
			</Table.Row>
			<Table.Row class="bg-muted/50">
				<Table.Cell colspan={2} class="font-medium">費用</Table.Cell>
			</Table.Row>
			{#each report.expenses as row (row.account.code)}
				<Table.Row>
					<Table.Cell>
						<span class="font-mono">{row.account.code}</span> {row.account.name}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.amount} /></Table.Cell>
				</Table.Row>
			{/each}
			<Table.Row>
				<Table.Cell class="font-medium">費用合計</Table.Cell>
				<Table.Cell class="text-right font-medium tabular-nums">
					<Amount value={report.total_expense} />
				</Table.Cell>
			</Table.Row>
		</Table.Body>
		<Table.Footer class="border-t-foreground/20">
			<Table.Row>
				<Table.Cell class="font-semibold">当期純利益</Table.Cell>
				<Table.Cell class="text-right font-semibold tabular-nums">
					<Amount value={report.net_income} />
				</Table.Cell>
			</Table.Row>
		</Table.Footer>
	</Table.Root>
{/if}
