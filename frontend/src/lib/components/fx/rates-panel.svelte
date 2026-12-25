<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import * as Card from '#lib/components/ui/card';
	import * as Dialog from '#lib/components/ui/dialog';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import * as Table from '#lib/components/ui/table';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import { errorMessage } from '#lib/api/errors';
	import { createFxRate, importFxRatesCsv } from '#lib/api/fx';
	import type { FxRate, RateKind, RateOrigin } from '#lib/api/types';
	import {
		buildNewFxRate,
		formatRateFraction,
		formatRateKind,
		formatRateOrigin,
		RATE_KIND_OPTIONS,
		RATE_ORIGIN_OPTIONS
	} from '#lib/fx';

	let { rates }: { rates: FxRate[] } = $props();

	let createOpen = $state(false);
	let rateDate = $state('');
	let kind = $state<RateKind>('ttm');
	let numerator = $state('');
	let denominator = $state('100');
	let source = $state('');
	let origin = $state<RateOrigin>('manual');
	let acquiredOn = $state('');
	let verifiedOn = $state('');
	let createError = $state<string | null>(null);
	let createPending = $state(false);

	let importOpen = $state(false);
	let importSource = $state('');
	let importOrigin = $state<RateOrigin>('csv');
	let importAcquiredOn = $state('');
	let importVerifiedOn = $state('');
	let importFile = $state<File | null>(null);
	let importError = $state<string | null>(null);
	let importPending = $state(false);

	function setKind(value: string): void {
		const match = RATE_KIND_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) kind = match.value;
	}

	function setOrigin(value: string): void {
		const match = RATE_ORIGIN_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) origin = match.value;
	}

	function setImportOrigin(value: string): void {
		const match = RATE_ORIGIN_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) importOrigin = match.value;
	}

	function openImport(): void {
		importSource = '';
		importOrigin = 'csv';
		importAcquiredOn = '';
		importVerifiedOn = '';
		importFile = null;
		importError = null;
		importOpen = true;
	}

	function onImportFileChange(event: Event): void {
		const input = event.currentTarget;
		if (!(input instanceof HTMLInputElement)) return;
		importFile = input.files?.[0] ?? null;
	}

	async function submitImport(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (importPending) return;
		if (importFile === null) {
			importError = 'CSV ファイルを選択してください';
			return;
		}
		importPending = true;
		importError = null;
		try {
			const csv = await importFile.text();
			const verified = importVerifiedOn.trim();
			const summary = await importFxRatesCsv({
				csv,
				source: importSource.trim(),
				origin: importOrigin,
				acquired_on: importAcquiredOn.trim(),
				...(verified === '' ? {} : { verified_on: verified })
			});
			toast.success(
				`CSV を取り込みました（新規 ${summary.inserted} 件・変更なし ${summary.unchanged} 件）`
			);
			importOpen = false;
			await invalidateAll();
		} catch (cause) {
			importError = errorMessage(cause);
		} finally {
			importPending = false;
		}
	}

	function openCreate(): void {
		rateDate = '';
		kind = 'ttm';
		numerator = '';
		denominator = '100';
		source = '';
		origin = 'manual';
		acquiredOn = '';
		verifiedOn = '';
		createError = null;
		createOpen = true;
	}

	async function submitCreate(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (createPending) return;
		const built = buildNewFxRate({
			rate_date: rateDate,
			kind,
			numerator,
			denominator,
			source,
			origin,
			acquired_on: acquiredOn,
			verified_on: verifiedOn
		});
		if (!built.ok) {
			createError = built.message;
			return;
		}
		createPending = true;
		createError = null;
		try {
			const created = await createFxRate(built.input);
			toast.success(
				`${created.rate_date} ${formatRateKind(created.kind)}（${created.source}）を登録しました`
			);
			createOpen = false;
			await invalidateAll();
		} catch (cause) {
			createError = errorMessage(cause);
		} finally {
			createPending = false;
		}
	}
</script>

<Card.Root class="min-w-0">
	<Card.Header class="flex flex-row flex-wrap items-center justify-between gap-4">
		<div class="flex flex-col gap-1">
			<Card.Title class="font-serif text-lg font-semibold">為替レート一覧</Card.Title>
			<Card.Description>登録済みの USD / JPY レート（保存順）</Card.Description>
		</div>
		<div class="flex flex-wrap gap-2">
			<Button variant="outline" onclick={openImport}>CSV 取込</Button>
			<Button onclick={openCreate}>レートを登録</Button>
		</div>
	</Card.Header>
	<Card.Content>
		{#if rates.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>登録されたレートはありません</EmptyTitle>
					<EmptyDescription>レートを登録すると参照・円換算に使えます。</EmptyDescription>
				</EmptyHeader>
			</Empty>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>適用日</Table.Head>
						<Table.Head>種別</Table.Head>
						<Table.Head class="text-right">レート（分子 / 分母）</Table.Head>
						<Table.Head>出所</Table.Head>
						<Table.Head>取得区分</Table.Head>
						<Table.Head>取得日</Table.Head>
						<Table.Head>確認日</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each rates as rate (`${rate.rate_date}-${rate.kind}-${rate.source}`)}
						<Table.Row>
							<Table.Cell class="font-mono text-xs whitespace-nowrap">{rate.rate_date}</Table.Cell>
							<Table.Cell class="whitespace-nowrap">{formatRateKind(rate.kind)}</Table.Cell>
							<Table.Cell class="text-right font-mono text-xs whitespace-nowrap tabular-nums">
								{formatRateFraction(rate.numerator, rate.denominator)}
							</Table.Cell>
							<Table.Cell class="font-mono text-xs">{rate.source}</Table.Cell>
							<Table.Cell class="text-muted-foreground text-sm whitespace-nowrap">
								{formatRateOrigin(rate.origin)}
							</Table.Cell>
							<Table.Cell class="font-mono text-xs whitespace-nowrap">{rate.acquired_on}</Table.Cell>
							<Table.Cell class="text-muted-foreground font-mono text-xs whitespace-nowrap">
								{rate.verified_on ?? '—'}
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
			<Dialog.Title>為替レートを登録</Dialog.Title>
			<Dialog.Description>USD / JPY のみ対応。1 USD = 分子 / 分母 JPY で登録します。</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitCreate} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="fx-rate-date">適用日</Field.FieldLabel>
						<Input id="fx-rate-date" type="date" bind:value={rateDate} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-rate-kind">種別</Field.FieldLabel>
						<Select.Root
							type="single"
							value={kind}
							items={[...RATE_KIND_OPTIONS]}
							onValueChange={setKind}
						>
							<Select.Trigger id="fx-rate-kind" class="w-full">
								<Select.Value placeholder="種別" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each RATE_KIND_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-rate-numerator">分子</Field.FieldLabel>
						<Input
							id="fx-rate-numerator"
							type="number"
							inputmode="numeric"
							step="1"
							class="text-right tabular-nums"
							placeholder="15785"
							value={numerator}
							oninput={(event) => (numerator = event.currentTarget.value)}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-rate-denominator">分母</Field.FieldLabel>
						<Input
							id="fx-rate-denominator"
							type="number"
							inputmode="numeric"
							step="1"
							class="text-right tabular-nums"
							value={denominator}
							oninput={(event) => (denominator = event.currentTarget.value)}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-rate-source">出所</Field.FieldLabel>
						<Input id="fx-rate-source" placeholder="mufg-ttm" bind:value={source} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-rate-origin">取得区分</Field.FieldLabel>
						<Select.Root
							type="single"
							value={origin}
							items={[...RATE_ORIGIN_OPTIONS]}
							onValueChange={setOrigin}
						>
							<Select.Trigger id="fx-rate-origin" class="w-full">
								<Select.Value placeholder="取得区分" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each RATE_ORIGIN_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-rate-acquired-on">取得日</Field.FieldLabel>
						<Input id="fx-rate-acquired-on" type="date" bind:value={acquiredOn} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-rate-verified-on">確認日（任意）</Field.FieldLabel>
						<Input id="fx-rate-verified-on" type="date" bind:value={verifiedOn} />
					</Field.Field>
				</div>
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
					登録
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={importOpen}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>為替レート CSV 取込</Dialog.Title>
			<Dialog.Description>
				UTF-8・ヘッダ固定（date,base,quote,kind,numerator,denominator）。全行成功または全ロールバックで登録します。
			</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitImport} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.FieldLabel for="fx-import-source">出所</Field.FieldLabel>
						<Input id="fx-import-source" placeholder="mufg-ttm" bind:value={importSource} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-import-origin">取得区分</Field.FieldLabel>
						<Select.Root
							type="single"
							value={importOrigin}
							items={[...RATE_ORIGIN_OPTIONS]}
							onValueChange={setImportOrigin}
						>
							<Select.Trigger id="fx-import-origin" class="w-full">
								<Select.Value placeholder="取得区分" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each RATE_ORIGIN_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-import-acquired-on">取得日</Field.FieldLabel>
						<Input id="fx-import-acquired-on" type="date" bind:value={importAcquiredOn} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="fx-import-verified-on">確認日（任意）</Field.FieldLabel>
						<Input id="fx-import-verified-on" type="date" bind:value={importVerifiedOn} />
					</Field.Field>
					<Field.Field class="sm:col-span-2">
						<Field.FieldLabel for="fx-import-file">CSV ファイル</Field.FieldLabel>
						<input
							id="fx-import-file"
							type="file"
							accept=".csv,text/csv"
							onchange={onImportFileChange}
							class="border-input bg-background flex h-10 w-full rounded-md border px-3 py-2 text-sm file:border-0 file:bg-transparent file:pr-3 file:text-sm file:font-medium"
						/>
						{#if importFile !== null}
							<Field.FieldDescription>{importFile.name}</Field.FieldDescription>
						{/if}
					</Field.Field>
				</div>
			</Field.FieldGroup>
			{#if importError !== null}
				<Alert variant="destructive">
					<AlertDescription>{importError}</AlertDescription>
				</Alert>
			{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={() => (importOpen = false)}>
					キャンセル
				</Button>
				<Button type="submit" disabled={importPending}>
					{#if importPending}
						<Spinner data-icon="inline-start" />
					{/if}
					取り込む
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
