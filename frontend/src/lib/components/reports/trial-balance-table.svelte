<script lang="ts">
	import * as Table from '#lib/components/ui/table';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import Amount from '#lib/components/reports/amount.svelte';
	import type { TrialBalance } from '#lib/api/types';

	let { report }: { report: TrialBalance } = $props();
</script>

{#if report.rows.length === 0}
	<Empty>
		<EmptyHeader>
			<EmptyTitle>残高がありません</EmptyTitle>
			<EmptyDescription>仕訳を登録すると残高試算表に反映されます。</EmptyDescription>
		</EmptyHeader>
	</Empty>
{:else}
	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>科目</Table.Head>
				<Table.Head class="text-right">期首借方</Table.Head>
				<Table.Head class="text-right">期首貸方</Table.Head>
				<Table.Head class="text-right">当期借方</Table.Head>
				<Table.Head class="text-right">当期貸方</Table.Head>
				<Table.Head class="text-right">期末借方</Table.Head>
				<Table.Head class="text-right">期末貸方</Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each report.rows as row (row.account.code)}
				<Table.Row>
					<Table.Cell>
						<span class="font-mono">{row.account.code}</span> {row.account.name}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.opening_debit} /></Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.opening_credit} /></Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.period_debit} /></Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.period_credit} /></Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.closing_debit} /></Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.closing_credit} /></Table.Cell>
				</Table.Row>
			{/each}
		</Table.Body>
		<Table.Footer class="border-t-foreground/20">
			<Table.Row>
				<Table.Cell class="font-medium">当期合計</Table.Cell>
				<Table.Cell></Table.Cell>
				<Table.Cell></Table.Cell>
				<Table.Cell class="text-right font-medium tabular-nums">
					<Amount value={report.total_debit} />
				</Table.Cell>
				<Table.Cell class="text-right font-medium tabular-nums">
					<Amount value={report.total_credit} />
				</Table.Cell>
				<Table.Cell></Table.Cell>
				<Table.Cell></Table.Cell>
			</Table.Row>
		</Table.Footer>
	</Table.Root>
{/if}
