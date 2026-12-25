<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import { toast } from 'svelte-sonner';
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
	import { createSecuritiesAccount, deleteSecuritiesAccount } from '#lib/api/securities';
	import type { AccountKind, SecuritiesAccount } from '#lib/api/types';
	import { ACCOUNT_KIND_OPTIONS, buildAccountInput, formatAccountKind } from '#lib/securities';

	let { accounts }: { accounts: SecuritiesAccount[] } = $props();

	let createOpen = $state(false);
	let name = $state('');
	let broker = $state('');
	let kind = $state<AccountKind>('general');
	let createError = $state<string | null>(null);
	let createPending = $state(false);

	let deleteTarget = $state<SecuritiesAccount | null>(null);
	let deleteError = $state<string | null>(null);
	let deletePending = $state(false);

	function setKind(value: string): void {
		const match = ACCOUNT_KIND_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) kind = match.value;
	}

	function openCreate(): void {
		name = '';
		broker = '';
		kind = 'general';
		createError = null;
		createOpen = true;
	}

	async function submitCreate(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (createPending) return;
		const built = buildAccountInput({ name, broker, kind });
		if (!built.ok) {
			createError = built.message;
			return;
		}
		createPending = true;
		createError = null;
		try {
			const created = await createSecuritiesAccount(built.input);
			toast.success(`口座「${created.name}」を作成しました`);
			createOpen = false;
			await invalidateAll();
		} catch (cause) {
			createError = errorMessage(cause);
		} finally {
			createPending = false;
		}
	}

	async function confirmDelete(): Promise<void> {
		if (deletePending || deleteTarget === null) return;
		deletePending = true;
		deleteError = null;
		try {
			await deleteSecuritiesAccount(deleteTarget.id);
			toast.success(`口座「${deleteTarget.name}」を削除しました`);
			deleteTarget = null;
			await invalidateAll();
		} catch (cause) {
			deleteError = errorMessage(cause);
		} finally {
			deletePending = false;
		}
	}
</script>

<Card.Root>
	<Card.Header class="flex flex-row flex-wrap items-center justify-between gap-4">
		<div class="flex flex-col gap-1">
			<Card.Title>証券口座</Card.Title>
			<Card.Description>取引・収益・RSU の記録先になる口座です。</Card.Description>
		</div>
		<Button onclick={openCreate}>口座を作成</Button>
	</Card.Header>
	<Card.Content>
		{#if accounts.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>口座がありません</EmptyTitle>
					<EmptyDescription>証券口座を登録すると取引・収益・RSU を記録できます。</EmptyDescription>
				</EmptyHeader>
			</Empty>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>ID</Table.Head>
						<Table.Head>口座名</Table.Head>
						<Table.Head>証券会社</Table.Head>
						<Table.Head>区分</Table.Head>
						<Table.Head class="text-right">操作</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each accounts as account (account.id)}
						<Table.Row>
							<Table.Cell class="font-mono tabular-nums">{account.id}</Table.Cell>
							<Table.Cell>{account.name}</Table.Cell>
							<Table.Cell>{account.broker}</Table.Cell>
							<Table.Cell class="text-muted-foreground text-sm">
								{formatAccountKind(account.kind)}
							</Table.Cell>
							<Table.Cell class="text-right">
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
			<Dialog.Title>証券口座を作成</Dialog.Title>
			<Dialog.Description>口座名・証券会社・口座区分を入力します。</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitCreate} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<Field.Field>
					<Field.FieldLabel for="securities-account-name">口座名</Field.FieldLabel>
					<Input id="securities-account-name" placeholder="特定口座（SBI）" bind:value={name} />
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="securities-account-broker">証券会社</Field.FieldLabel>
					<Input id="securities-account-broker" placeholder="SBI証券" bind:value={broker} />
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="securities-account-kind">口座区分</Field.FieldLabel>
					<Select.Root
						type="single"
						value={kind}
						items={[...ACCOUNT_KIND_OPTIONS]}
						onValueChange={setKind}
					>
						<Select.Trigger id="securities-account-kind" class="w-full">
							<Select.Value placeholder="区分" />
						</Select.Trigger>
						<Select.Content>
							<Select.Group>
								{#each ACCOUNT_KIND_OPTIONS as item (item.value)}
									<Select.Item value={item.value} label={item.label}>
										{item.label}
									</Select.Item>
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

<AlertDialog.Root
	open={deleteTarget !== null}
	onOpenChange={(open) => (deleteTarget = open ? deleteTarget : null)}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>証券口座を削除</AlertDialog.Title>
			<AlertDialog.Description>
				{deleteTarget?.name}（{deleteTarget?.broker}）を削除します。取引・収益が登録済みの口座は削除できません。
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
