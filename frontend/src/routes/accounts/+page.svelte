<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Card from '#lib/components/ui/card';
	import * as Dialog from '#lib/components/ui/dialog';
	import * as AlertDialog from '#lib/components/ui/alert-dialog';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import * as Table from '#lib/components/ui/table';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import { errorMessage } from '#lib/api/errors';
	import { createAccount, deleteAccount, updateAccount } from '#lib/api/ledger';
	import type { Account, AccountCategory } from '#lib/api/types';
	import { ACCOUNT_CATEGORIES, formatAccountCategory } from '#lib/format';

	let { data } = $props();

	let categoryFilter = $state('all');
	const filtered = $derived(
		categoryFilter === 'all'
			? data.accounts
			: data.accounts.filter((account) => account.category === categoryFilter)
	);

	let createOpen = $state(false);
	let code = $state('');
	let name = $state('');
	let createCategory = $state('asset');
	let createError = $state<string | null>(null);
	let createPending = $state(false);

	let editTarget = $state<Account | null>(null);
	let editName = $state('');
	let editError = $state<string | null>(null);
	let editPending = $state(false);

	let deleteTarget = $state<Account | null>(null);
	let deleteError = $state<string | null>(null);
	let deletePending = $state(false);

	function toAccountCategory(value: string): AccountCategory {
		const match = ACCOUNT_CATEGORIES.find((item) => item.value === value);
		if (match === undefined) {
			throw new Error(`不明なカテゴリです: ${value}`);
		}
		return match.value;
	}

	async function submitCreate(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (createPending) return;
		createPending = true;
		createError = null;
		try {
			const created = await createAccount({
				code: code.trim(),
				name: name.trim(),
				category: toAccountCategory(createCategory)
			});
			toast.success(`勘定科目 ${created.code} を作成しました`);
			createOpen = false;
			code = '';
			name = '';
			createCategory = 'asset';
			await invalidateAll();
		} catch (cause) {
			createError = errorMessage(cause);
		} finally {
			createPending = false;
		}
	}

	function openEdit(account: Account): void {
		editTarget = account;
		editName = account.name;
		editError = null;
	}

	async function submitEdit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (editPending || editTarget === null) return;
		editPending = true;
		editError = null;
		try {
			await updateAccount(editTarget.code, editName.trim());
			toast.success(`勘定科目 ${editTarget.code} を更新しました`);
			editTarget = null;
			await invalidateAll();
		} catch (cause) {
			editError = errorMessage(cause);
		} finally {
			editPending = false;
		}
	}

	async function confirmDelete(): Promise<void> {
		if (deletePending || deleteTarget === null) return;
		deletePending = true;
		deleteError = null;
		try {
			await deleteAccount(deleteTarget.code);
			toast.success(`勘定科目 ${deleteTarget.code} を削除しました`);
			deleteTarget = null;
			await invalidateAll();
		} catch (cause) {
			deleteError = errorMessage(cause);
		} finally {
			deletePending = false;
		}
	}
</script>

<PageHeader title="勘定科目" description="勘定科目マスタの作成・名称変更・削除">
	{#snippet actions()}
		<Button onclick={() => (createOpen = true)}>科目を作成</Button>
	{/snippet}
</PageHeader>

<Card.Root>
	<Card.Header class="flex flex-row items-center justify-between gap-4">
		<Card.Title>科目一覧</Card.Title>
		<div class="flex items-center gap-2">
			<span class="text-muted-foreground text-sm">カテゴリ</span>
			<Select.Root
				type="single"
				bind:value={categoryFilter}
				items={[{ value: 'all', label: 'すべて' }, ...ACCOUNT_CATEGORIES]}
			>
				<Select.Trigger class="w-36" aria-label="カテゴリで絞り込み">
					<Select.Value placeholder="すべて" />
				</Select.Trigger>
				<Select.Content>
					<Select.Group>
						<Select.Item value="all" label="すべて">すべて</Select.Item>
						{#each ACCOUNT_CATEGORIES as item (item.value)}
							<Select.Item value={item.value} label={item.label}>{item.label}</Select.Item>
						{/each}
					</Select.Group>
				</Select.Content>
			</Select.Root>
		</div>
	</Card.Header>
	<Card.Content>
		{#if filtered.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>勘定科目がありません</EmptyTitle>
					<EmptyDescription>必要な科目を作成してください。</EmptyDescription>
				</EmptyHeader>
			</Empty>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>コード</Table.Head>
						<Table.Head>名称</Table.Head>
						<Table.Head>カテゴリ</Table.Head>
						<Table.Head class="text-right">操作</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each filtered as account (account.code)}
						<Table.Row>
							<Table.Cell class="font-mono">{account.code}</Table.Cell>
							<Table.Cell>{account.name}</Table.Cell>
							<Table.Cell class="text-muted-foreground text-sm">
								{formatAccountCategory(account.category)}
							</Table.Cell>
							<Table.Cell>
								<div class="flex justify-end gap-1">
									<Button
										variant="ghost"
										size="sm"
										class="text-muted-foreground hover:text-foreground"
										onclick={() => openEdit(account)}
									>
										名称変更
									</Button>
									<Button
										variant="ghost"
										size="sm"
										class="text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
										onclick={() => {
											deleteError = null;
											deleteTarget = account;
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

<Dialog.Root bind:open={createOpen}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>勘定科目を作成</Dialog.Title>
			<Dialog.Description>コード・名称・カテゴリを入力します。</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitCreate} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<Field.Field data-invalid={createError !== null}>
					<Field.FieldLabel for="account-code">コード</Field.FieldLabel>
					<Input id="account-code" placeholder="1001" bind:value={code} />
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="account-name">名称</Field.FieldLabel>
					<Input id="account-name" placeholder="現金" bind:value={name} />
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="account-category">カテゴリ</Field.FieldLabel>
					<Select.Root type="single" bind:value={createCategory} items={[...ACCOUNT_CATEGORIES]}>
						<Select.Trigger id="account-category" class="w-full">
							<Select.Value placeholder="選択" />
						</Select.Trigger>
						<Select.Content>
							<Select.Group>
								{#each ACCOUNT_CATEGORIES as item (item.value)}
									<Select.Item value={item.value} label={item.label}>{item.label}</Select.Item>
								{/each}
							</Select.Group>
						</Select.Content>
					</Select.Root>
				</Field.Field>
			</Field.FieldGroup>
			{#if createError !== null}
				<Alert variant="destructive">
					<AlertDescription>{createError}</AlertDescription>
				</Alert>
			{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={() => (createOpen = false)}>
					キャンセル
				</Button>
				<Button type="submit" disabled={createPending}>
					{#if createPending}
						<Spinner data-icon="inline-start" />
					{/if}
					作成
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root open={editTarget !== null} onOpenChange={(open) => (editTarget = open ? editTarget : null)}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>名称を変更</Dialog.Title>
			<Dialog.Description>
				{editTarget?.code} の名称を変更します。
			</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitEdit} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<Field.Field data-invalid={editError !== null}>
					<Field.FieldLabel for="edit-name">名称</Field.FieldLabel>
					<Input id="edit-name" bind:value={editName} aria-invalid={editError !== null} />
				</Field.Field>
			</Field.FieldGroup>
			{#if editError !== null}
				<Alert variant="destructive">
					<AlertDescription>{editError}</AlertDescription>
				</Alert>
			{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={() => (editTarget = null)}>
					キャンセル
				</Button>
				<Button type="submit" disabled={editPending}>
					{#if editPending}
						<Spinner data-icon="inline-start" />
					{/if}
					保存
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root open={deleteTarget !== null} onOpenChange={(open) => (deleteTarget = open ? deleteTarget : null)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>勘定科目を削除</AlertDialog.Title>
			<AlertDialog.Description>
				{deleteTarget?.code} {deleteTarget?.name} を削除します。使用中の科目は削除できません。
			</AlertDialog.Description>
		</AlertDialog.Header>
		{#if deleteError !== null}
			<Alert variant="destructive">
				<AlertDescription>{deleteError}</AlertDescription>
			</Alert>
		{/if}
		<AlertDialog.Footer>
			<AlertDialog.Cancel>キャンセル</AlertDialog.Cancel>
			<AlertDialog.Action onclick={() => void confirmDelete()} disabled={deletePending}>
				削除する
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
