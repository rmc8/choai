<script lang="ts">
	import { goto, invalidateAll } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Card from '#lib/components/ui/card';
	import * as Select from '#lib/components/ui/select';
	import * as Table from '#lib/components/ui/table';
	import * as AlertDialog from '#lib/components/ui/alert-dialog';
	import * as Field from '#lib/components/ui/field';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button, buttonVariants } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import { errorMessage } from '#lib/api/errors';
	import { deleteJournal } from '#lib/api/ledger';
	import type { Account, Journal } from '#lib/api/types';
	import { formatSide, formatTaxCategory, formatYen } from '#lib/format';

	let { data } = $props();

	const accountNames = $derived(new Map(data.accounts.map((account: Account) => [account.code, account.name])));

	function accountLabel(code: string): string {
		const name = accountNames.get(code);
		return name === undefined ? code : `${code} ${name}`;
	}

	let deleteTarget = $state<Journal | null>(null);
	let deleteReason = $state('');
	let deleteError = $state<string | null>(null);
	let deletePending = $state(false);

	async function confirmDelete(): Promise<void> {
		if (deletePending || deleteTarget === null) return;
		deletePending = true;
		deleteError = null;
		try {
			await deleteJournal(deleteTarget.id, deleteReason);
			toast.success(`仕訳 #${deleteTarget.id} を削除しました`);
			deleteTarget = null;
			deleteReason = '';
			await invalidateAll();
		} catch (cause) {
			deleteError = errorMessage(cause);
		} finally {
			deletePending = false;
		}
	}

	function changeYear(value: string | undefined): void {
		if (value === undefined || value === '') return;
		void goto(`/journals?year=${value}`);
	}

	function journalTotal(journal: Journal): number {
		return journal.lines
			.filter((line) => line.side === 'debit')
			.reduce((sum, line) => sum + line.amount, 0);
	}

</script>

<PageHeader title="仕訳" description="会計年度ごとの仕訳一覧・登録・訂正・削除">
	{#snippet actions()}
		{#if data.years.length > 0}
			<Select.Root
				type="single"
				value={data.selectedYear === null ? undefined : String(data.selectedYear)}
				items={data.years.map((fiscalYear) => ({
					value: String(fiscalYear.year),
					label: `${fiscalYear.year} 年分`
				}))}
				onValueChange={changeYear}
			>
				<Select.Trigger class="w-36" aria-label="会計年度">
					<Select.Value placeholder="年度" />
				</Select.Trigger>
				<Select.Content>
					<Select.Group>
						{#each data.years as fiscalYear (fiscalYear.year)}
							<Select.Item value={String(fiscalYear.year)} label={`${fiscalYear.year} 年分`} />
						{/each}
					</Select.Group>
				</Select.Content>
			</Select.Root>
			{#if data.selectedYear !== null}
				<a
					href="/journals/new?year={data.selectedYear}"
					class={buttonVariants()}
				>
					仕訳を登録
				</a>
			{/if}
		{/if}
	{/snippet}
</PageHeader>

<Card.Root>
	<Card.Header>
		<Card.Title class="flex items-center gap-2">
			{#if data.selectedYear !== null}
				{data.selectedYear} 年分の仕訳
				{#if data.selectedStatus === 'closed'}
					<span class="text-muted-foreground inline-flex items-center gap-2 text-sm font-normal">
						<span class="bg-muted-foreground/50 size-1.5 rounded-full"></span>
						締め済み
					</span>
				{/if}
			{:else}
				仕訳
			{/if}
		</Card.Title>
	</Card.Header>
	<Card.Content>
		{#if data.years.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>会計年度がありません</EmptyTitle>
					<EmptyDescription>会計年度を作成すると仕訳を登録できます。</EmptyDescription>
				</EmptyHeader>
				<a href="/fiscal-years" class={buttonVariants()}>会計年度へ</a>
			</Empty>
		{:else if data.journals.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>仕訳がありません</EmptyTitle>
					<EmptyDescription>{data.selectedYear} 年分の仕訳はまだありません。</EmptyDescription>
				</EmptyHeader>
			</Empty>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>日付</Table.Head>
						<Table.Head>摘要</Table.Head>
						<Table.Head>相手先</Table.Head>
						<Table.Head>明細</Table.Head>
						<Table.Head class="text-right">金額</Table.Head>
						<Table.Head class="text-right">操作</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each data.journals as journal (journal.id)}
						<Table.Row>
							<Table.Cell class="font-mono whitespace-nowrap">{journal.date}</Table.Cell>
							<Table.Cell>
								<div class="flex flex-col gap-0.5">
									<span class="font-medium">{journal.description}</span>
									<span class="text-muted-foreground text-xs">出所: {journal.source}</span>
								</div>
							</Table.Cell>
							<Table.Cell>{journal.counterparty ?? '—'}</Table.Cell>
							<Table.Cell>
								<div class="flex flex-col gap-0.5 text-xs">
									{#each journal.lines as line, index (`${journal.id}-${index}`)}
										<span class="whitespace-nowrap">
											{formatSide(line.side)} {accountLabel(line.account_code)}
											<span class="text-muted-foreground">
												{formatTaxCategory(line.tax_category)}
											</span>
										</span>
									{/each}
								</div>
							</Table.Cell>
							<Table.Cell class="text-right whitespace-nowrap tabular-nums">
								{formatYen(journalTotal(journal))}
							</Table.Cell>
							<Table.Cell>
								<div class="flex justify-end gap-1">
									<a
										href="/journals/{journal.id}"
										class={buttonVariants({
											variant: 'ghost',
											size: 'sm',
											class: 'text-muted-foreground hover:text-foreground'
										})}
									>
										詳細
									</a>
									<Button
										variant="ghost"
										size="sm"
										class="text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
										onclick={() => {
											deleteError = null;
											deleteReason = '';
											deleteTarget = journal;
										}}
									>
										削除
									</Button>
								</div>
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		{/if}
	</Card.Content>
</Card.Root>

<AlertDialog.Root open={deleteTarget !== null} onOpenChange={(open) => (deleteTarget = open ? deleteTarget : null)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>仕訳を削除</AlertDialog.Title>
			<AlertDialog.Description>
				{deleteTarget?.date} {deleteTarget?.description} を削除します。削除は監査ログに記録されます。
			</AlertDialog.Description>
		</AlertDialog.Header>
		<Field.FieldGroup>
			<Field.Field>
				<Field.FieldLabel for="delete-reason">理由（任意）</Field.FieldLabel>
				<Input id="delete-reason" bind:value={deleteReason} placeholder="誤登録のため" />
			</Field.Field>
		</Field.FieldGroup>
		{#if deleteError !== null}
			<Alert variant="destructive">
				<AlertDescription>{deleteError}</AlertDescription>
			</Alert>
		{/if}
		<AlertDialog.Footer>
			<AlertDialog.Cancel>キャンセル</AlertDialog.Cancel>
			<AlertDialog.Action onclick={() => void confirmDelete()} disabled={deletePending}>
				{#if deletePending}
					<Spinner data-icon="inline-start" />
				{/if}
				削除する
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
