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
	import FxSnapshotFields from '#lib/components/securities/fx-snapshot-fields.svelte';
	import { errorMessage } from '#lib/api/errors';
	import { createSecuritiesTransaction, deleteSecuritiesTransaction } from '#lib/api/securities';
	import type {
		Currency,
		SecuritiesAccount,
		SecuritiesInstrument,
		SecuritiesTransaction,
	} from '#lib/api/types';
	import { formatYen } from '#lib/format';
	import {
		TRANSACTION_KIND_OPTIONS,
		buildTransactionRequest,
		defaultRateKindForTransaction,
		defaultTransactionDraft,
		formatMinorUnits,
		formatQuantity,
		formatTransactionKind,
		type TransactionDraft,
	} from '#lib/securities';

	let {
		accounts,
		instruments,
		transactions,
	}: {
		accounts: SecuritiesAccount[];
		instruments: SecuritiesInstrument[];
		transactions: SecuritiesTransaction[];
	} = $props();

	const canCreate = $derived(accounts.length > 0 && instruments.length > 0);
	const accountNames = $derived(new Map(accounts.map((item) => [item.id, item.name])));
	const instrumentById = $derived(new Map(instruments.map((item) => [item.id, item])));

	function accountLabel(id: number): string {
		return accountNames.get(id) ?? `#${id}`;
	}

	function instrumentLabel(id: number): string {
		const item = instrumentById.get(id);
		return item === undefined ? `#${id}` : `${item.symbol} ${item.name}`;
	}

	function currencyOf(id: number): Currency {
		return instrumentById.get(id)?.currency ?? 'JPY';
	}

	let createOpen = $state(false);
	let draft = $state<TransactionDraft>(defaultTransactionDraft());
	let createError = $state<string | null>(null);
	let createPending = $state(false);

	const selectedCurrency = $derived(currencyOf(Number(draft.instrument_id)));
	const isUsd = $derived(selectedCurrency === 'USD');

	let deleteTarget = $state<SecuritiesTransaction | null>(null);
	let deleteError = $state<string | null>(null);
	let deletePending = $state(false);

	function setTransactionKind(value: string): void {
		const match = TRANSACTION_KIND_OPTIONS.find((item) => item.value === value);
		if (match === undefined) return;
		draft.kind = match.value;
		draft.fx.kind = defaultRateKindForTransaction(match.value);
	}

	function openCreate(): void {
		draft = defaultTransactionDraft();
		createError = null;
		createOpen = true;
	}

	async function submitCreate(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (createPending) return;
		const built = buildTransactionRequest(draft, selectedCurrency);
		if (!built.ok) {
			createError = built.message;
			return;
		}
		createPending = true;
		createError = null;
		try {
			const created = await createSecuritiesTransaction(built.input);
			toast.success(`取引 #${created.id} を作成しました`);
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
			await deleteSecuritiesTransaction(deleteTarget.id);
			toast.success(`取引 #${deleteTarget.id} を削除しました`);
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
			<Card.Title>取引</Card.Title>
			<Card.Description
				>買付・売却・償還を元通貨額と円換算スナップショットで記録します。</Card.Description
			>
		</div>
		<Button onclick={openCreate} disabled={!canCreate}>取引を作成</Button>
	</Card.Header>
	<Card.Content>
		{#if !canCreate}
			<p class="text-muted-foreground mb-4 text-sm">口座と銘柄を先に作成してください。</p>
		{/if}
		{#if transactions.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>取引がありません</EmptyTitle>
					<EmptyDescription>口座と銘柄を作成すると取引を記録できます。</EmptyDescription>
				</EmptyHeader>
			</Empty>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>ID</Table.Head>
						<Table.Head>受渡日</Table.Head>
						<Table.Head>口座</Table.Head>
						<Table.Head>銘柄</Table.Head>
						<Table.Head>区分</Table.Head>
						<Table.Head class="text-right">数量</Table.Head>
						<Table.Head class="text-right">単価</Table.Head>
						<Table.Head class="text-right">元通貨額</Table.Head>
						<Table.Head class="text-right">手数料</Table.Head>
						<Table.Head class="text-right">源泉徴収税額</Table.Head>
						<Table.Head class="text-right">円換算額</Table.Head>
						<Table.Head class="text-right">操作</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each transactions as transaction (transaction.id)}
						<Table.Row>
							<Table.Cell class="font-mono tabular-nums">{transaction.id}</Table.Cell>
							<Table.Cell class="font-mono text-sm">{transaction.trade_date}</Table.Cell>
							<Table.Cell>{accountLabel(transaction.account_id)}</Table.Cell>
							<Table.Cell>{instrumentLabel(transaction.instrument_id)}</Table.Cell>
							<Table.Cell class="text-muted-foreground text-sm">
								{formatTransactionKind(transaction.kind)}
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatQuantity(transaction.quantity)}
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{transaction.price === null
									? '—'
									: formatMinorUnits(transaction.price, currencyOf(transaction.instrument_id))}
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatMinorUnits(transaction.gross_amount, currencyOf(transaction.instrument_id))}
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatMinorUnits(transaction.fee, currencyOf(transaction.instrument_id))}
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatYen(transaction.withholding_tax)} 円
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatYen(transaction.yen_gross_amount)} 円
							</Table.Cell>
							<Table.Cell class="text-right">
								<Button
									variant="ghost"
									size="sm"
									class="text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
									onclick={() => {
										deleteError = null;
										deleteTarget = transaction;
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
	<Dialog.Content class="max-h-[90svh] overflow-y-auto sm:max-w-xl">
		<Dialog.Header>
			<Dialog.Title>取引を作成</Dialog.Title>
			<Dialog.Description>
				口座・銘柄・取引区分・金額を入力します。外貨は約定日と円換算レートも入力します。
			</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitCreate} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="securities-transaction-account">口座</Field.FieldLabel>
						<Select.Root
							type="single"
							value={draft.account_id === '' ? undefined : draft.account_id}
							items={accounts.map((account) => ({
								value: String(account.id),
								label: `${account.name}（${account.broker}）`,
							}))}
							onValueChange={(value) => (draft.account_id = value)}
						>
							<Select.Trigger id="securities-transaction-account" class="w-full">
								<Select.Value placeholder="口座を選択" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each accounts as account (account.id)}
										<Select.Item
											value={String(account.id)}
											label={`${account.name}（${account.broker}）`}
										/>
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-transaction-instrument">銘柄</Field.FieldLabel>
						<Select.Root
							type="single"
							value={draft.instrument_id === '' ? undefined : draft.instrument_id}
							items={instruments.map((instrument) => ({
								value: String(instrument.id),
								label: `${instrument.symbol} ${instrument.name}（${instrument.currency}）`,
							}))}
							onValueChange={(value) => (draft.instrument_id = value)}
						>
							<Select.Trigger id="securities-transaction-instrument" class="w-full">
								<Select.Value placeholder="銘柄を選択" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each instruments as instrument (instrument.id)}
										<Select.Item
											value={String(instrument.id)}
											label={`${instrument.symbol} ${instrument.name}（${instrument.currency}）`}
										/>
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-transaction-kind">取引区分</Field.FieldLabel>
						<Select.Root
							type="single"
							value={draft.kind}
							items={[...TRANSACTION_KIND_OPTIONS]}
							onValueChange={setTransactionKind}
						>
							<Select.Trigger id="securities-transaction-kind" class="w-full">
								<Select.Value placeholder="区分" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each TRANSACTION_KIND_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label}>
											{item.label}
										</Select.Item>
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-transaction-trade-date">受渡日</Field.FieldLabel>
						<Input
							id="securities-transaction-trade-date"
							type="date"
							bind:value={draft.trade_date}
						/>
					</Field.Field>
				</div>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="securities-transaction-quantity">数量</Field.FieldLabel>
						<Input
							id="securities-transaction-quantity"
							inputmode="numeric"
							placeholder="100"
							class="text-right tabular-nums"
							bind:value={draft.quantity}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-transaction-price">単価（任意）</Field.FieldLabel>
						<Input
							id="securities-transaction-price"
							inputmode="numeric"
							placeholder={selectedCurrency === 'USD' ? 'セント単位' : '円'}
							class="text-right tabular-nums"
							bind:value={draft.price}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-transaction-gross">元通貨額</Field.FieldLabel>
						<Input
							id="securities-transaction-gross"
							inputmode="numeric"
							placeholder={selectedCurrency === 'USD' ? 'セント単位' : '円'}
							class="text-right tabular-nums"
							bind:value={draft.gross_amount}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-transaction-fee">手数料（任意）</Field.FieldLabel>
						<Input
							id="securities-transaction-fee"
							inputmode="numeric"
							placeholder={selectedCurrency === 'USD' ? 'セント単位' : '円'}
							class="text-right tabular-nums"
							bind:value={draft.fee}
						/>
					</Field.Field>
					{#if isUsd}
						<Field.Field>
							<Field.FieldLabel for="securities-transaction-contract-date">約定日</Field.FieldLabel>
							<Input
								id="securities-transaction-contract-date"
								type="date"
								bind:value={draft.contract_date}
							/>
						</Field.Field>
					{/if}
					<Field.Field>
						<Field.FieldLabel for="securities-transaction-withholding"
							>源泉徴収税額（任意・円）</Field.FieldLabel
						>
						<Input
							id="securities-transaction-withholding"
							inputmode="numeric"
							placeholder="0"
							class="text-right tabular-nums"
							bind:value={draft.withholding_tax}
						/>
					</Field.Field>
				</div>
				<Field.Field>
					<Field.FieldLabel for="securities-transaction-memo">メモ（任意）</Field.FieldLabel>
					<Input
						id="securities-transaction-memo"
						placeholder="購入理由など"
						bind:value={draft.memo}
					/>
				</Field.Field>
			</Field.FieldGroup>
			{#if isUsd}
				<FxSnapshotFields bind:value={draft.fx} idPrefix="securities-transaction-fx" />
			{/if}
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
			<AlertDialog.Title>取引を削除</AlertDialog.Title>
			<AlertDialog.Description>
				取引 #{deleteTarget?.id}（{deleteTarget?.trade_date}）を削除します。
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
