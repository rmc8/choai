<script lang="ts">
	import * as Table from '#lib/components/ui/table';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import Amount from '#lib/components/reports/amount.svelte';
	import type { GeneralLedger } from '#lib/api/types';
	import { formatTaxCategory } from '#lib/format';

	let { report }: { report: GeneralLedger } = $props();

	const isEmpty = $derived(report.entries.length === 0 && report.opening === null);
</script>

<div class="text-muted-foreground mb-3 text-sm">
	<span class="font-mono">{report.account.code}</span> {report.account.name}
</div>

{#if isEmpty}
	<Empty>
		<EmptyHeader>
			<EmptyTitle>明細がありません</EmptyTitle>
			<EmptyDescription>この科目の仕訳が登録されていません。</EmptyDescription>
		</EmptyHeader>
	</Empty>
{:else}
	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>日付</Table.Head>
				<Table.Head>仕訳</Table.Head>
				<Table.Head>摘要</Table.Head>
				<Table.Head>税区分</Table.Head>
				<Table.Head class="text-right">借方</Table.Head>
				<Table.Head class="text-right">貸方</Table.Head>
				<Table.Head class="text-right">残高</Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#if report.opening !== null}
				<Table.Row>
					<Table.Cell class="font-mono">—</Table.Cell>
					<Table.Cell>—</Table.Cell>
					<Table.Cell class="font-medium">期首残高</Table.Cell>
					<Table.Cell>—</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{#if report.opening.side === 'debit'}<Amount value={report.opening.amount} />{/if}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{#if report.opening.side === 'credit'}<Amount value={report.opening.amount} />{/if}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						<Amount
							value={report.opening.side === 'debit'
								? report.opening.amount
								: -report.opening.amount}
						/>
					</Table.Cell>
				</Table.Row>
			{/if}
			{#each report.entries as entry, index (`${entry.journal_id}-${index}`)}
				<Table.Row>
					<Table.Cell class="font-mono whitespace-nowrap">{entry.date}</Table.Cell>
					<Table.Cell class="font-mono">#{entry.journal_id}</Table.Cell>
					<Table.Cell>
						<div class="flex flex-col gap-0.5">
							<span>{entry.description}</span>
							{#if entry.counterparty !== null}
								<span class="text-muted-foreground text-xs">{entry.counterparty}</span>
							{/if}
						</div>
					</Table.Cell>
					<Table.Cell class="text-xs">{formatTaxCategory(entry.tax_category)}</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{#if entry.side === 'debit'}<Amount value={entry.amount} />{/if}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{#if entry.side === 'credit'}<Amount value={entry.amount} />{/if}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={entry.running_balance} /></Table.Cell>
				</Table.Row>
			{/each}
		</Table.Body>
		<Table.Footer class="border-t-foreground/20">
			<Table.Row>
				<Table.Cell colspan={6} class="font-semibold">期末残高</Table.Cell>
				<Table.Cell class="text-right font-semibold tabular-nums">
					<Amount value={report.closing_balance} />
				</Table.Cell>
			</Table.Row>
		</Table.Footer>
	</Table.Root>
{/if}
