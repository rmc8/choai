<script lang="ts">
	import { untrack } from 'svelte';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import { errorMessage } from '#lib/api/errors';
	import type { Account, JournalInput } from '#lib/api/types';
	import { TAX_CATEGORIES, formatAccountLabel } from '#lib/format';
	import {
		buildJournalInput,
		defaultLine,
		type JournalDraft,
		type JournalLineDraft
	} from '#lib/journal';

	let {
		accounts,
		initial = null,
		submitLabel,
		includeReason = false,
		onSubmit
	}: {
		accounts: Account[];
		initial?: JournalDraft | null;
		submitLabel: string;
		includeReason?: boolean;
		onSubmit: (input: JournalInput, reason: string) => Promise<void>;
	} = $props();

	let date = $state(untrack(() => initial?.date ?? ''));
	let description = $state(untrack(() => initial?.description ?? ''));
	let counterparty = $state(untrack(() => initial?.counterparty ?? ''));
	let source = $state(untrack(() => initial?.source ?? 'manual'));
	let lines = $state<JournalLineDraft[]>(
		untrack(() =>
			initial === null
				? [defaultLine('debit'), defaultLine('credit')]
				: initial.lines.map((line) => ({ ...line }))
		)
	);
	let reason = $state('');
	let error = $state<string | null>(null);
	let pending = $state(false);

	function addLine(): void {
		lines.push(defaultLine('debit'));
	}

	function removeLine(index: number): void {
		if (lines.length <= 2) return;
		lines.splice(index, 1);
	}

	function setSide(index: number, value: string): void {
		const line = lines[index];
		if (line !== undefined && (value === 'debit' || value === 'credit')) {
			line.side = value;
		}
	}

	function setTaxCategory(index: number, value: string): void {
		const line = lines[index];
		const match = TAX_CATEGORIES.find((item) => item.value === value);
		if (line !== undefined && match !== undefined) {
			line.tax_category = match.value;
		}
	}

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (pending) return;
		const built = buildJournalInput({ date, description, counterparty, source, lines });
		if (!built.ok) {
			error = built.message;
			return;
		}
		pending = true;
		error = null;
		try {
			await onSubmit(built.input, reason);
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			pending = false;
		}
	}
</script>

<form onsubmit={submit} class="flex flex-col gap-6">
	<Field.FieldGroup>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field.Field>
				<Field.FieldLabel for="journal-date">日付</Field.FieldLabel>
				<Input id="journal-date" type="date" bind:value={date} />
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="journal-source">出所</Field.FieldLabel>
				<Input id="journal-source" placeholder="manual" bind:value={source} />
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="journal-description">摘要</Field.FieldLabel>
				<Input id="journal-description" placeholder="売上" bind:value={description} />
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="journal-counterparty">相手先（任意）</Field.FieldLabel>
				<Input id="journal-counterparty" placeholder="株式会社A" bind:value={counterparty} />
			</Field.Field>
		</div>
	</Field.FieldGroup>

	<div class="flex flex-col gap-3">
		<div class="flex items-center justify-between">
			<h2 class="text-sm font-medium">明細</h2>
			<Button type="button" variant="outline" size="sm" onclick={addLine}>
				<PlusIcon data-icon="inline-start" />
				行を追加
			</Button>
		</div>
		<div class="flex flex-col gap-3">
			{#each lines as line, index (index)}
				<div class="grid gap-3 rounded-md border p-3 sm:grid-cols-[7rem_minmax(0,1fr)_9rem_10rem_auto] sm:items-end">
					<Field.Field>
						<Field.FieldLabel for="line-side-{index}">貸借</Field.FieldLabel>
						<Select.Root
							type="single"
							value={line.side}
							items={[
								{ value: 'debit', label: '借方' },
								{ value: 'credit', label: '貸方' }
							]}
							onValueChange={(value) => setSide(index, value)}
						>
							<Select.Trigger id="line-side-{index}" class="w-full">
								<Select.Value placeholder="貸借" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									<Select.Item value="debit" label="借方">借方</Select.Item>
									<Select.Item value="credit" label="貸方">貸方</Select.Item>
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="line-account-{index}">科目</Field.FieldLabel>
						<Select.Root
							type="single"
							bind:value={line.account_code}
							items={accounts.map((account) => ({
								value: account.code,
								label: formatAccountLabel(account)
							}))}
						>
							<Select.Trigger id="line-account-{index}" class="w-full">
								<Select.Value placeholder="科目を選択" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each accounts as account (account.code)}
										<Select.Item
											value={account.code}
											label={formatAccountLabel(account)}
										/>
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="line-amount-{index}">金額</Field.FieldLabel>
						<Input
							id="line-amount-{index}"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="0"
							bind:value={line.amount}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="line-tax-{index}">税区分</Field.FieldLabel>
						<Select.Root
							type="single"
							value={line.tax_category}
							items={[...TAX_CATEGORIES]}
							onValueChange={(value) => setTaxCategory(index, value)}
						>
							<Select.Trigger id="line-tax-{index}" class="w-full">
								<Select.Value placeholder="税区分" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each TAX_CATEGORIES as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Button
						type="button"
						variant="outline"
						size="icon"
						aria-label="{index + 1} 行目を削除"
						disabled={lines.length <= 2}
						onclick={() => removeLine(index)}
					>
						<Trash2Icon data-icon="inline-start" />
					</Button>
				</div>
			{/each}
		</div>
	</div>

	{#if includeReason}
		<Field.FieldGroup>
			<Field.Field>
				<Field.FieldLabel for="journal-reason">訂正理由（任意）</Field.FieldLabel>
				<Input id="journal-reason" placeholder="勘定科目の誤り" bind:value={reason} />
			</Field.Field>
		</Field.FieldGroup>
	{/if}

	{#if error !== null}
		<Alert variant="destructive">
			<AlertDescription>{error}</AlertDescription>
		</Alert>
	{/if}

	<div class="flex justify-end">
		<Button type="submit" disabled={pending}>
			{#if pending}
				<Spinner data-icon="inline-start" />
			{/if}
			{submitLabel}
		</Button>
	</div>
</form>
