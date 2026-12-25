<script lang="ts">
	import * as Table from '#lib/components/ui/table';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import Amount from '#lib/components/reports/amount.svelte';
	import type { Account, JournalBook } from '#lib/api/types';
	import { formatSide } from '#lib/format';

	let { report, accounts }: { report: JournalBook; accounts: Account[] } = $props();

	const accountNames = $derived(new Map(accounts.map((account) => [account.code, account.name])));

	function accountLabel(code: string): string {
		const name = accountNames.get(code);
		return name === undefined ? code : `${code} ${name}`;
	}
</script>

{#if report.journals.length === 0}
	<Empty>
		<EmptyHeader>
			<EmptyTitle>仕訳がありません</EmptyTitle>
			<EmptyDescription>この年度の仕訳はまだ登録されていません。</EmptyDescription>
		</EmptyHeader>
	</Empty>
{:else}
	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>日付</Table.Head>
				<Table.Head>摘要</Table.Head>
				<Table.Head>明細</Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each report.journals as journal (journal.id)}
				<Table.Row>
					<Table.Cell class="font-mono whitespace-nowrap align-top">{journal.date}</Table.Cell>
					<Table.Cell class="align-top">
						<div class="flex flex-col gap-0.5">
							<span class="font-medium">{journal.description}</span>
							<span class="text-muted-foreground text-xs">
								#{journal.id}
								{#if journal.counterparty !== null}
									· {journal.counterparty}
								{/if}
							</span>
						</div>
					</Table.Cell>
					<Table.Cell>
						<div class="flex flex-col gap-0.5 text-xs">
							{#each journal.lines as line, index (`${journal.id}-${index}`)}
								<span class="flex items-center justify-between gap-4">
									<span>
										{formatSide(line.side)} {accountLabel(line.account_code)}
									</span>
									<span class="tabular-nums"><Amount value={line.amount} /></span>
								</span>
							{/each}
						</div>
					</Table.Cell>
				</Table.Row>
			{/each}
		</Table.Body>
		<Table.Footer class="border-t-foreground/20">
			<Table.Row>
				<Table.Cell colspan={2} class="font-semibold">合計</Table.Cell>
				<Table.Cell>
					<div class="flex flex-col gap-0.5 text-xs">
						<span class="flex justify-between gap-4">
							<span class="font-medium">借方合計</span>
							<span class="font-medium tabular-nums"><Amount value={report.total_debit} /></span>
						</span>
						<span class="flex justify-between gap-4">
							<span class="font-medium">貸方合計</span>
							<span class="font-medium tabular-nums"><Amount value={report.total_credit} /></span>
						</span>
					</div>
				</Table.Cell>
			</Table.Row>
		</Table.Footer>
	</Table.Root>
{/if}
