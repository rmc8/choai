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
	import { createSecuritiesInstrument, deleteSecuritiesInstrument } from '#lib/api/securities';
	import type { Currency, InstrumentKind, SecuritiesInstrument } from '#lib/api/types';
	import {
		CURRENCY_OPTIONS,
		INSTRUMENT_KIND_OPTIONS,
		buildInstrumentInput,
		formatInstrumentKind,
		defaultInstrumentDraft,
	} from '#lib/securities';

	let { instruments }: { instruments: SecuritiesInstrument[] } = $props();

	let createOpen = $state(false);
	let symbol = $state('');
	let name = $state('');
	let kind = $state<InstrumentKind>('listed_stock');
	let currency = $state<Currency>('JPY');
	let createError = $state<string | null>(null);
	let createPending = $state(false);

	let deleteTarget = $state<SecuritiesInstrument | null>(null);
	let deleteError = $state<string | null>(null);
	let deletePending = $state(false);

	function setKind(value: string): void {
		const match = INSTRUMENT_KIND_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) kind = match.value;
	}

	function setCurrency(value: string): void {
		const match = CURRENCY_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) currency = match.value;
	}

	function openCreate(): void {
		const defaults = defaultInstrumentDraft();
		symbol = defaults.symbol;
		name = defaults.name;
		kind = defaults.kind;
		currency = defaults.currency;
		createError = null;
		createOpen = true;
	}

	async function submitCreate(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (createPending) return;
		const built = buildInstrumentInput({ symbol, name, kind, currency });
		if (!built.ok) {
			createError = built.message;
			return;
		}
		createPending = true;
		createError = null;
		try {
			const created = await createSecuritiesInstrument(built.input);
			toast.success(`銘柄 ${created.symbol} を作成しました`);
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
			await deleteSecuritiesInstrument(deleteTarget.id);
			toast.success(`銘柄 ${deleteTarget.symbol} を削除しました`);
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
			<Card.Title>銘柄</Card.Title>
			<Card.Description>通貨は円換算スナップショットの要否を決めます。</Card.Description>
		</div>
		<Button onclick={openCreate}>銘柄を作成</Button>
	</Card.Header>
	<Card.Content>
		{#if instruments.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>銘柄がありません</EmptyTitle>
					<EmptyDescription>銘柄を登録すると取引・収益・RSU を記録できます。</EmptyDescription>
				</EmptyHeader>
			</Empty>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>ID</Table.Head>
						<Table.Head>コード</Table.Head>
						<Table.Head>名称</Table.Head>
						<Table.Head>区分</Table.Head>
						<Table.Head>通貨</Table.Head>
						<Table.Head class="text-right">操作</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each instruments as instrument (instrument.id)}
						<Table.Row>
							<Table.Cell class="font-mono tabular-nums">{instrument.id}</Table.Cell>
							<Table.Cell class="font-mono">{instrument.symbol}</Table.Cell>
							<Table.Cell>{instrument.name}</Table.Cell>
							<Table.Cell class="text-muted-foreground text-sm">
								{formatInstrumentKind(instrument.kind)}
							</Table.Cell>
							<Table.Cell class="font-mono text-sm">{instrument.currency}</Table.Cell>
							<Table.Cell class="text-right">
								<Button
									variant="ghost"
									size="sm"
									class="text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
									onclick={() => {
										deleteError = null;
										deleteTarget = instrument;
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
			<Dialog.Title>銘柄を作成</Dialog.Title>
			<Dialog.Description>銘柄コード・名称・区分・通貨を入力します。</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitCreate} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="securities-instrument-symbol">銘柄コード</Field.FieldLabel>
						<Input id="securities-instrument-symbol" placeholder="VT" bind:value={symbol} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-instrument-currency">通貨</Field.FieldLabel>
						<Select.Root
							type="single"
							value={currency}
							items={[...CURRENCY_OPTIONS]}
							onValueChange={setCurrency}
						>
							<Select.Trigger id="securities-instrument-currency" class="w-full">
								<Select.Value placeholder="通貨" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each CURRENCY_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label}>
											{item.label}
										</Select.Item>
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
				</div>
				<Field.Field>
					<Field.FieldLabel for="securities-instrument-name">名称</Field.FieldLabel>
					<Input
						id="securities-instrument-name"
						placeholder="バンガード・トータル・ワールド・ストックETF"
						bind:value={name}
					/>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="securities-instrument-kind">銘柄区分</Field.FieldLabel>
					<Select.Root
						type="single"
						value={kind}
						items={[...INSTRUMENT_KIND_OPTIONS]}
						onValueChange={setKind}
					>
						<Select.Trigger id="securities-instrument-kind" class="w-full">
							<Select.Value placeholder="区分" />
						</Select.Trigger>
						<Select.Content>
							<Select.Group>
								{#each INSTRUMENT_KIND_OPTIONS as item (item.value)}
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
			<AlertDialog.Title>銘柄を削除</AlertDialog.Title>
			<AlertDialog.Description>
				{deleteTarget?.symbol}
				{deleteTarget?.name} を削除します。取引・収益が登録済みの銘柄は削除できません。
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
