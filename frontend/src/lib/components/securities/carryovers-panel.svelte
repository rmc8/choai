<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import * as Card from '#lib/components/ui/card';
	import * as AlertDialog from '#lib/components/ui/alert-dialog';
	import * as Field from '#lib/components/ui/field';
	import * as Table from '#lib/components/ui/table';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import { errorMessage } from '#lib/api/errors';
	import {
		deleteForeignTaxCarryover,
		deleteLossCarryover,
		putForeignTaxCarryover,
		putLossCarryover,
	} from '#lib/api/securities';
	import type { CarryoverLoss, ForeignTaxCarryover } from '#lib/api/types';
	import { formatYen } from '#lib/format';
	import {
		buildForeignTaxCarryover,
		buildLossCarryover,
		defaultForeignTaxCarryoverDraft,
		defaultLossCarryoverDraft,
		type ForeignTaxCarryoverDraft,
		type LossCarryoverDraft,
	} from '#lib/securities';

	let {
		lossCarryovers,
		foreignTaxCarryovers,
	}: { lossCarryovers: CarryoverLoss[]; foreignTaxCarryovers: ForeignTaxCarryover[] } = $props();

	let lossDraft = $state<LossCarryoverDraft>(defaultLossCarryoverDraft());
	let lossError = $state<string | null>(null);
	let lossPending = $state(false);

	let foreignDraft = $state<ForeignTaxCarryoverDraft>(defaultForeignTaxCarryoverDraft());
	let foreignError = $state<string | null>(null);
	let foreignPending = $state(false);

	type DeleteTarget = { kind: 'loss' | 'foreign'; year: number };
	let deleteTarget = $state<DeleteTarget | null>(null);
	let deleteError = $state<string | null>(null);
	let deletePending = $state(false);

	async function submitLoss(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (lossPending) return;
		const built = buildLossCarryover(lossDraft);
		if (!built.ok) {
			lossError = built.message;
			return;
		}
		lossPending = true;
		lossError = null;
		try {
			await putLossCarryover(built.year, built.input);
			toast.success(`譲渡損失の繰越（${built.year} 年分）を登録しました`);
			lossDraft = defaultLossCarryoverDraft();
			await invalidateAll();
		} catch (cause) {
			lossError = errorMessage(cause);
		} finally {
			lossPending = false;
		}
	}

	async function submitForeign(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (foreignPending) return;
		const built = buildForeignTaxCarryover(foreignDraft);
		if (!built.ok) {
			foreignError = built.message;
			return;
		}
		foreignPending = true;
		foreignError = null;
		try {
			await putForeignTaxCarryover(built.year, built.input);
			toast.success(`外国税額控除の繰越（${built.year} 年分）を登録しました`);
			foreignDraft = defaultForeignTaxCarryoverDraft();
			await invalidateAll();
		} catch (cause) {
			foreignError = errorMessage(cause);
		} finally {
			foreignPending = false;
		}
	}

	async function confirmDelete(): Promise<void> {
		if (deletePending || deleteTarget === null) return;
		const target = deleteTarget;
		deletePending = true;
		deleteError = null;
		try {
			if (target.kind === 'loss') {
				await deleteLossCarryover(target.year);
				toast.success(`譲渡損失の繰越（${target.year} 年分）を削除しました`);
			} else {
				await deleteForeignTaxCarryover(target.year);
				toast.success(`外国税額控除の繰越（${target.year} 年分）を削除しました`);
			}
			deleteTarget = null;
			await invalidateAll();
		} catch (cause) {
			deleteError = errorMessage(cause);
		} finally {
			deletePending = false;
		}
	}

	function openDelete(kind: 'loss' | 'foreign', year: number): void {
		deleteError = null;
		deleteTarget = { kind, year };
	}
</script>

<div class="flex flex-col gap-6">
	<Card.Root>
		<Card.Header>
			<Card.Title>譲渡損失の繰越</Card.Title>
			<Card.Description>
				前年以前 3
				年内に生じた上場株式等の譲渡損失の未控除残高を年分ごとに登録します。同じ年は上書きされます。
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<form onsubmit={submitLoss} class="flex flex-col gap-4">
				<div class="grid gap-4 sm:grid-cols-[10rem_minmax(0,1fr)_auto] sm:items-end">
					<Field.Field>
						<Field.FieldLabel for="securities-loss-year">年</Field.FieldLabel>
						<Input
							id="securities-loss-year"
							inputmode="numeric"
							placeholder="2023"
							class="tabular-nums"
							bind:value={lossDraft.year}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-loss-amount">未控除残高（円）</Field.FieldLabel>
						<Input
							id="securities-loss-amount"
							inputmode="numeric"
							placeholder="0"
							class="text-right tabular-nums"
							bind:value={lossDraft.amount}
						/>
					</Field.Field>
					<Button type="submit" disabled={lossPending}>
						{#if lossPending}
							<Spinner data-icon="inline-start" />
						{/if}
						登録・更新
					</Button>
				</div>
				{#if lossError !== null}
					<Alert variant="destructive">
						<AlertDescription>{lossError}</AlertDescription>
					</Alert>
				{/if}
			</form>
			{#if lossCarryovers.length === 0}
				<Empty>
					<EmptyHeader>
						<EmptyTitle>譲渡損失の繰越がありません</EmptyTitle>
						<EmptyDescription>年と未控除残高を入力して登録します。</EmptyDescription>
					</EmptyHeader>
				</Empty>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>年分</Table.Head>
							<Table.Head class="text-right">未控除残高</Table.Head>
							<Table.Head class="text-right">操作</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each lossCarryovers as loss (loss.year)}
							<Table.Row>
								<Table.Cell class="font-mono tabular-nums">{loss.year} 年分</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{formatYen(loss.amount)} 円</Table.Cell>
								<Table.Cell class="text-right">
									<Button
										variant="ghost"
										size="sm"
										class="text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
										onclick={() => openDelete('loss', loss.year)}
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

	<Card.Root>
		<Card.Header>
			<Card.Title>外国税額控除の繰越</Card.Title>
			<Card.Description>
				控除限度超過額と控除余裕額（所得税・道府県民税・市町村民税）を年分ごとに登録します。同じ年は上書きされます。
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<form onsubmit={submitForeign} class="flex flex-col gap-4">
				<div class="grid gap-4 sm:grid-cols-[10rem_minmax(0,1fr)_minmax(0,1fr)_auto] sm:items-end">
					<Field.Field>
						<Field.FieldLabel for="securities-foreign-year">年</Field.FieldLabel>
						<Input
							id="securities-foreign-year"
							inputmode="numeric"
							placeholder="2024"
							class="tabular-nums"
							bind:value={foreignDraft.year}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-foreign-excess">控除限度超過額（円）</Field.FieldLabel
						>
						<Input
							id="securities-foreign-excess"
							inputmode="numeric"
							placeholder="0"
							class="text-right tabular-nums"
							bind:value={foreignDraft.excess}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-foreign-income-margin"
							>所得税の控除余裕額（円）</Field.FieldLabel
						>
						<Input
							id="securities-foreign-income-margin"
							inputmode="numeric"
							placeholder="0"
							class="text-right tabular-nums"
							bind:value={foreignDraft.income_margin}
						/>
					</Field.Field>
					<Button type="submit" disabled={foreignPending}>
						{#if foreignPending}
							<Spinner data-icon="inline-start" />
						{/if}
						登録・更新
					</Button>
				</div>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="securities-foreign-prefectural-margin"
							>道府県民税の控除余裕額（円）</Field.FieldLabel
						>
						<Input
							id="securities-foreign-prefectural-margin"
							inputmode="numeric"
							placeholder="0"
							class="text-right tabular-nums"
							bind:value={foreignDraft.prefectural_margin}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="securities-foreign-municipal-margin"
							>市町村民税の控除余裕額（円）</Field.FieldLabel
						>
						<Input
							id="securities-foreign-municipal-margin"
							inputmode="numeric"
							placeholder="0"
							class="text-right tabular-nums"
							bind:value={foreignDraft.municipal_margin}
						/>
					</Field.Field>
				</div>
				{#if foreignError !== null}
					<Alert variant="destructive">
						<AlertDescription>{foreignError}</AlertDescription>
					</Alert>
				{/if}
			</form>
			{#if foreignTaxCarryovers.length === 0}
				<Empty>
					<EmptyHeader>
						<EmptyTitle>外国税額控除の繰越がありません</EmptyTitle>
						<EmptyDescription>年と 4 つの金額を入力して登録します。</EmptyDescription>
					</EmptyHeader>
				</Empty>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>年分</Table.Head>
							<Table.Head class="text-right">控除限度超過額</Table.Head>
							<Table.Head class="text-right">所得税余裕額</Table.Head>
							<Table.Head class="text-right">道府県余裕額</Table.Head>
							<Table.Head class="text-right">市町村余裕額</Table.Head>
							<Table.Head class="text-right">操作</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each foreignTaxCarryovers as carryover (carryover.year)}
							<Table.Row>
								<Table.Cell class="font-mono tabular-nums">{carryover.year} 年分</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{formatYen(carryover.excess)} 円
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{formatYen(carryover.income_margin)} 円
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{formatYen(carryover.prefectural_margin)} 円
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{formatYen(carryover.municipal_margin)} 円
								</Table.Cell>
								<Table.Cell class="text-right">
									<Button
										variant="ghost"
										size="sm"
										class="text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
										onclick={() => openDelete('foreign', carryover.year)}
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
</div>

<AlertDialog.Root
	open={deleteTarget !== null}
	onOpenChange={(open) => (deleteTarget = open ? deleteTarget : null)}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{deleteTarget?.kind === 'foreign' ? '外国税額控除の繰越を削除' : '譲渡損失の繰越を削除'}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{deleteTarget?.year} 年分を削除します。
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
