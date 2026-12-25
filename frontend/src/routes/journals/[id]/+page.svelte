<script lang="ts">
	import { goto, invalidateAll } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import PageHeader from '#lib/components/page-header.svelte';
	import JournalForm from '#lib/components/journal-form.svelte';
	import * as Card from '#lib/components/ui/card';
	import * as Table from '#lib/components/ui/table';
	import * as AlertDialog from '#lib/components/ui/alert-dialog';
	import * as Field from '#lib/components/ui/field';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button, buttonVariants } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import { errorMessage } from '#lib/api/errors';
	import { deleteJournal, updateJournal } from '#lib/api/ledger';
	import type { JournalInput } from '#lib/api/types';
	import { formatAuditAction } from '#lib/format';
	import { summarizeJournalSnapshot, toJournalDraft } from '#lib/journal';

	let { data } = $props();

	const journal = $derived(data.journal);
	const draft = $derived(toJournalDraft(data.journal));

	async function submit(input: JournalInput, reason: string): Promise<void> {
		await updateJournal(data.journal.id, input, reason);
		toast.success(`仕訳 #${data.journal.id} を保存しました`);
		await invalidateAll();
	}

	let deleteOpen = $state(false);
	let deleteReason = $state('');
	let deleteError = $state<string | null>(null);
	let deletePending = $state(false);

	async function confirmDelete(): Promise<void> {
		if (deletePending) return;
		deletePending = true;
		deleteError = null;
		try {
			await deleteJournal(data.journal.id, deleteReason);
			toast.success(`仕訳 #${data.journal.id} を削除しました`);
			deleteOpen = false;
			await goto(`/journals?year=${data.journal.fiscal_year}`);
		} catch (cause) {
			deleteError = errorMessage(cause);
		} finally {
			deletePending = false;
		}
	}
</script>

<PageHeader
	title={`仕訳 #${journal.id}`}
	description={`${journal.date} ${journal.description}（${journal.fiscal_year} 年分）`}
>
	{#snippet actions()}
		<a
			href="/journals?year={journal.fiscal_year}"
			class={buttonVariants({
				variant: 'ghost',
				class: 'text-muted-foreground hover:text-foreground'
			})}
		>
			一覧へ戻る
		</a>
		<Button
			variant="ghost"
			class="text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
			onclick={() => {
				deleteError = null;
				deleteReason = '';
				deleteOpen = true;
			}}
		>
			削除
		</Button>
	{/snippet}
</PageHeader>

<div class="flex flex-col gap-6">
	<Card.Root>
		<Card.Header>
			<Card.Title>仕訳の編集</Card.Title>
			<Card.Description>保存すると監査ログに変更前後が記録されます。</Card.Description>
		</Card.Header>
		<Card.Content>
			<JournalForm
				accounts={data.accounts}
				initial={draft}
				submitLabel="保存"
				includeReason
				onSubmit={submit}
			/>
		</Card.Content>
	</Card.Root>

	<Card.Root>
		<Card.Header>
			<Card.Title>監査ログ</Card.Title>
			<Card.Description>この仕訳に対する訂正・削除の履歴です。</Card.Description>
		</Card.Header>
		<Card.Content>
			{#if data.audit.length === 0}
				<Empty>
					<EmptyHeader>
						<EmptyTitle>履歴がありません</EmptyTitle>
						<EmptyDescription>訂正または削除するとここに追記されます。</EmptyDescription>
					</EmptyHeader>
				</Empty>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>操作</Table.Head>
							<Table.Head>日時</Table.Head>
							<Table.Head>理由</Table.Head>
							<Table.Head>変更前</Table.Head>
							<Table.Head>変更後</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each data.audit as entry (entry.id)}
							<Table.Row>
								<Table.Cell class="text-muted-foreground text-sm">
									{formatAuditAction(entry.action)}
								</Table.Cell>
								<Table.Cell class="font-mono text-xs whitespace-nowrap">
									{entry.created_at}
								</Table.Cell>
								<Table.Cell>{entry.reason ?? '—'}</Table.Cell>
								<Table.Cell class="text-xs">{summarizeJournalSnapshot(entry.before)}</Table.Cell>
								<Table.Cell class="text-xs">{summarizeJournalSnapshot(entry.after)}</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			{/if}
		</Card.Content>
	</Card.Root>
</div>

<AlertDialog.Root bind:open={deleteOpen}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>仕訳を削除</AlertDialog.Title>
			<AlertDialog.Description>
				{journal.date} {journal.description} を削除します。削除は監査ログに記録されます。
			</AlertDialog.Description>
		</AlertDialog.Header>
		<Field.FieldGroup>
			<Field.Field>
				<Field.FieldLabel for="detail-delete-reason">理由（任意）</Field.FieldLabel>
				<Input id="detail-delete-reason" bind:value={deleteReason} placeholder="誤登録のため" />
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
