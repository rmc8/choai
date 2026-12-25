<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Card from '#lib/components/ui/card';
	import * as Dialog from '#lib/components/ui/dialog';
	import * as Field from '#lib/components/ui/field';
	import * as Table from '#lib/components/ui/table';
	import { Button, buttonVariants } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import { errorMessage } from '#lib/api/errors';
	import { createFiscalYear, updateFiscalYear } from '#lib/api/ledger';
	import type { FiscalYear } from '#lib/api/types';

	let { data } = $props();

	let createOpen = $state(false);
	let yearInput = $state('');
	let createError = $state<string | null>(null);
	let createPending = $state(false);
	let togglingYear = $state<number | null>(null);

	async function submitCreate(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (createPending) return;
		const year = Number(yearInput);
		if (!Number.isInteger(year)) {
			createError = '年を整数で入力してください';
			return;
		}
		createPending = true;
		createError = null;
		try {
			const created = await createFiscalYear(year);
			toast.success(`${created.year} 年分を作成しました`);
			createOpen = false;
			yearInput = '';
			await invalidateAll();
		} catch (cause) {
			createError = errorMessage(cause);
		} finally {
			createPending = false;
		}
	}

	async function toggleStatus(fiscalYear: FiscalYear): Promise<void> {
		if (togglingYear !== null) return;
		togglingYear = fiscalYear.year;
		const next = fiscalYear.status === 'open' ? 'closed' : 'open';
		try {
			await updateFiscalYear(fiscalYear.year, next);
			toast.success(
				`${fiscalYear.year} 年分を${next === 'closed' ? '締め切りました' : '再開しました'}`
			);
			await invalidateAll();
		} catch (cause) {
			toast.error(errorMessage(cause));
		} finally {
			togglingYear = null;
		}
	}
</script>

<PageHeader title="会計年度" description="年ごとに帳簿を開閉します（締めた年度は仕訳を変更できません）">
	{#snippet actions()}
		<Button onclick={() => (createOpen = true)}>年度を作成</Button>
	{/snippet}
</PageHeader>

<Card.Root>
	<Card.Content>
		{#if data.years.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>会計年度がありません</EmptyTitle>
					<EmptyDescription>最初に申告対象の年分を作成してください。</EmptyDescription>
				</EmptyHeader>
			</Empty>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>年</Table.Head>
						<Table.Head>状態</Table.Head>
						<Table.Head class="text-right">操作</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each data.years as fiscalYear (fiscalYear.year)}
						<Table.Row>
							<Table.Cell class="font-medium">{fiscalYear.year} 年分</Table.Cell>
							<Table.Cell>
								<span class="text-muted-foreground inline-flex items-center gap-2 text-sm">
									<span
										class="size-1.5 rounded-full {fiscalYear.status === 'open'
											? 'bg-seal'
											: 'bg-muted-foreground/50'}"
									></span>
									{fiscalYear.status === 'open' ? '進行中' : '締め済み'}
								</span>
							</Table.Cell>
							<Table.Cell>
								<div class="flex justify-end gap-1">
									<a
										href="/journals?year={fiscalYear.year}"
										class={buttonVariants({
											variant: 'ghost',
											size: 'sm',
											class: 'text-muted-foreground hover:text-foreground'
										})}
									>
										仕訳を見る
									</a>
									<Button
										variant="ghost"
										size="sm"
										class="text-muted-foreground hover:text-foreground"
										disabled={togglingYear !== null}
										onclick={() => void toggleStatus(fiscalYear)}
									>
										{#if togglingYear === fiscalYear.year}
											<Spinner data-icon="inline-start" />
										{/if}
										{fiscalYear.status === 'open' ? '締め切る' : '再開する'}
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
			<Dialog.Title>会計年度を作成</Dialog.Title>
			<Dialog.Description>西暦年（例: 2025）で作成します。</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitCreate} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<Field.Field data-invalid={createError !== null}>
					<Field.FieldLabel for="year">年</Field.FieldLabel>
					<Input
						id="year"
						inputmode="numeric"
						placeholder="2025"
						bind:value={yearInput}
						aria-invalid={createError !== null}
					/>
					{#if createError !== null}
						<Field.FieldError>{createError}</Field.FieldError>
					{/if}
				</Field.Field>
			</Field.FieldGroup>
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={() => (createOpen = false)}>キャンセル</Button>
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
