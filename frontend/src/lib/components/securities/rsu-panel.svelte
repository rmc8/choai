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
	import { createRsuVest, deleteRsuVest } from '#lib/api/securities';
	import type { Currency, RsuVest, SecuritiesAccount, SecuritiesInstrument } from '#lib/api/types';
	import { formatYen } from '#lib/format';
	import {
		buildRsuVestRequest,
		defaultRsuDraft,
		formatMinorUnits,
		formatQuantity,
		type RsuDraft,
	} from '#lib/securities';

	let {
		accounts,
		instruments,
		rsuVests,
	}: {
		accounts: SecuritiesAccount[];
		instruments: SecuritiesInstrument[];
		rsuVests: RsuVest[];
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
	let draft = $state<RsuDraft>(defaultRsuDraft());
	let createError = $state<string | null>(null);
	let createPending = $state(false);

	const selectedCurrency = $derived(currencyOf(Number(draft.instrument_id)));
	const isUsd = $derived(selectedCurrency === 'USD');

	let deleteTarget = $state<RsuVest | null>(null);
	let deleteError = $state<string | null>(null);
	let deletePending = $state(false);

	function openCreate(): void {
		draft = defaultRsuDraft();
		createError = null;
		createOpen = true;
	}

	async function submitCreate(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (createPending) return;
		const built = buildRsuVestRequest(draft, selectedCurrency);
		if (!built.ok) {
			createError = built.message;
			return;
		}
		createPending = true;
		createError = null;
		try {
			const created = await createRsuVest(built.input);
			toast.success(`RSU 受給 #${created.id} を作成しました`);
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
			await deleteRsuVest(deleteTarget.id);
			toast.success(`RSU 受給 #${deleteTarget.id} を削除しました`);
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
			<Card.Title>RSU 受給</Card.Title>
			<Card.Description>
				権利確定日の時価総額を給与算入額（円）と取得費（円）に分けて記録します。
			</Card.Description>
		</div>
		<Button onclick={openCreate} disabled={!canCreate}>RSU を作成</Button>
	</Card.Header>
	<Card.Content>
		{#if !canCreate}
			<p class="text-muted-foreground mb-4 text-sm">口座と銘柄を先に作成してください。</p>
		{/if}
		{#if rsuVests.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>RSU 受給がありません</EmptyTitle>
					<EmptyDescription>口座と銘柄を作成すると RSU 受給を記録できます。</EmptyDescription>
				</EmptyHeader>
			</Empty>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>ID</Table.Head>
						<Table.Head>権利確定日</Table.Head>
						<Table.Head>口座</Table.Head>
						<Table.Head>銘柄</Table.Head>
						<Table.Head class="text-right">株数</Table.Head>
						<Table.Head class="text-right">時価総額</Table.Head>
						<Table.Head class="text-right">給与算入額</Table.Head>
						<Table.Head class="text-right">取得費</Table.Head>
						<Table.Head class="text-right">操作</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each rsuVests as vest (vest.id)}
						<Table.Row>
							<Table.Cell class="font-mono tabular-nums">{vest.id}</Table.Cell>
							<Table.Cell class="font-mono text-sm">{vest.vested_on}</Table.Cell>
							<Table.Cell>{accountLabel(vest.account_id)}</Table.Cell>
							<Table.Cell>{instrumentLabel(vest.instrument_id)}</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatQuantity(vest.shares)}
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatMinorUnits(vest.gross_amount, currencyOf(vest.instrument_id))}
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatYen(vest.yen_amount)} 円
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatYen(vest.yen_cost_amount)} 円
							</Table.Cell>
							<Table.Cell class="text-right">
								<Button
									variant="ghost"
									size="sm"
									class="text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
									onclick={() => {
										deleteError = null;
										deleteTarget = vest;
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
			<Dialog.Title>RSU 受給を作成</Dialog.Title>
			<Dialog.Description>
				権利確定日・株数・時価総額を入力します。外貨は給与算入額用と取得費用用の円換算レートも入力します。
			</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitCreate} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="securities-rsu-account">口座</Field.FieldLabel>
						<Select.Root
							type="single"
							value={draft.account_id === '' ? undefined : draft.account_id}
							items={accounts.map((account) => ({
								value: String(account.id),
								label: `${account.name}（${account.broker}）`,
							}))}
							onValueChange={(value) => (draft.account_id = value)}
						>
							<Select.Trigger id="securities-rsu-account" class="w-full">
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
						<Field.FieldLabel for="securities-rsu-instrument">銘柄</Field.FieldLabel>
						<Select.Root
							type="single"
							value={draft.instrument_id === '' ? undefined : draft.instrument_id}
							items={instruments.map((instrument) => ({
								value: String(instrument.id),
								label: `${instrument.symbol} ${instrument.name}（${instrument.currency}）`,
							}))}
							onValueChange={(value) => (draft.instrument_id = value)}
						>
							<Select.Trigger id="securities-rsu-instrument" class="w-full">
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
						<Field.FieldLabel for="securities-rsu-vested-on">権利確定日</Field.FieldLabel>
						<Input id="securities-rsu-vested-on" type="date" bind:value={draft.vested_on} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-rsu-shares">株数</Field.FieldLabel>
						<Input
							id="securities-rsu-shares"
							inputmode="numeric"
							placeholder="10"
							class="text-right tabular-nums"
							bind:value={draft.shares}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-rsu-fair-value"
							>時価（1 株当たり・任意）</Field.FieldLabel
						>
						<Input
							id="securities-rsu-fair-value"
							inputmode="numeric"
							placeholder={selectedCurrency === 'USD' ? 'セント単位' : '円'}
							class="text-right tabular-nums"
							bind:value={draft.fair_value}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-rsu-gross">時価総額</Field.FieldLabel>
						<Input
							id="securities-rsu-gross"
							inputmode="numeric"
							placeholder={selectedCurrency === 'USD' ? 'セント単位' : '円'}
							class="text-right tabular-nums"
							bind:value={draft.gross_amount}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-rsu-foreign-tax">外国源泉税（任意）</Field.FieldLabel>
						<Input
							id="securities-rsu-foreign-tax"
							inputmode="numeric"
							placeholder={selectedCurrency === 'USD' ? 'セント単位' : '円'}
							class="text-right tabular-nums"
							bind:value={draft.foreign_tax}
						/>
					</Field.Field>
				</div>
				<Field.Field>
					<Field.FieldLabel for="securities-rsu-memo">メモ（任意）</Field.FieldLabel>
					<Input id="securities-rsu-memo" placeholder="付与番号など" bind:value={draft.memo} />
				</Field.Field>
			</Field.FieldGroup>
			{#if isUsd}
				<FxSnapshotFields
					bind:value={draft.fx}
					idPrefix="securities-rsu-fx"
					title="給与算入額用の円換算レート"
				/>
				<FxSnapshotFields
					bind:value={draft.cost_fx}
					idPrefix="securities-rsu-cost-fx"
					title="取得費用用の円換算レート"
				/>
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
			<AlertDialog.Title>RSU 受給を削除</AlertDialog.Title>
			<AlertDialog.Description>
				RSU 受給 #{deleteTarget?.id}（{deleteTarget?.vested_on}）を削除します。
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
