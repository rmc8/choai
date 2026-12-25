<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import * as Card from '#lib/components/ui/card';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import * as Table from '#lib/components/ui/table';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import Amount from '#lib/components/reports/amount.svelte';
	import { ApiError, errorMessage } from '#lib/api/errors';
	import { applyCsvImport, previewCsvImport } from '#lib/api/imports';
	import type {
		Account,
		ImportApplyResult,
		ImportCsvRequest,
		ImportPreview,
		ImportRowError,
		ImportSource,
		PendingJournal,
		Side,
		SourceKind,
		TaxCategory
	} from '#lib/api/types';
	import {
		AMOUNT_LAYOUT_OPTIONS,
		BASE_SIDE_OPTIONS,
		buildCsvImportProfile,
		extractImportRowErrors,
		formatCandidateStatus,
		formatCsvEncoding,
		formatSourceKind,
		MAX_IMPORT_FILE_BYTES,
		SOURCE_KIND_OPTIONS,
		toBase64,
		type AmountLayoutKind
	} from '#lib/import';
	import {
		formatAccountLabel,
		formatSide,
		formatTaxCategory,
		formatYen,
		TAX_CATEGORIES
	} from '#lib/format';

	let { accounts, sources }: { accounts: Account[]; sources: ImportSource[] } = $props();

	let source = $state('');
	let kind = $state<SourceKind>('bank_csv');
	let baseAccount = $state('');
	let baseSideForPositive = $state<Side>('debit');
	let positiveCounterAccount = $state('');
	let negativeCounterAccount = $state('');
	let positiveTaxCategory = $state<TaxCategory>('out_of_scope');
	let negativeTaxCategory = $state<TaxCategory>('out_of_scope');
	let dateColumn = $state('');
	let amountLayout = $state<AmountLayoutKind>('signed');
	let amountColumn = $state('');
	let withdrawalColumn = $state('');
	let depositColumn = $state('');
	let descriptionColumn = $state('');
	let counterpartyColumn = $state('');
	let headerRows = $state('1');
	let footerRows = $state('0');

	let selectedFile = $state<File | null>(null);

	let preview = $state<ImportPreview | null>(null);
	let applyResult = $state<ImportApplyResult | null>(null);
	let error = $state<string | null>(null);
	let rowErrors = $state<ImportRowError[]>([]);
	let pendingAction = $state<'preview' | 'apply' | null>(null);

	const accountItems = $derived(
		accounts.map((account) => ({ value: account.code, label: formatAccountLabel(account) }))
	);

	const taxCategoryItems = TAX_CATEGORIES.map((item) => ({ value: item.value, label: item.label }));

	const sortedSources = $derived([...sources].sort((a, b) => a.id - b.id));

	function markDirty(): void {
		preview = null;
		applyResult = null;
	}

	function setKind(value: string): void {
		const match = SOURCE_KIND_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) {
			kind = match.value;
			markDirty();
		}
	}

	function setBaseSide(value: string): void {
		const match = BASE_SIDE_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) {
			baseSideForPositive = match.value;
			markDirty();
		}
	}

	function setAmountLayout(value: string): void {
		const match = AMOUNT_LAYOUT_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) {
			amountLayout = match.value;
			markDirty();
		}
	}

	function setPositiveTaxCategory(value: string): void {
		const match = TAX_CATEGORIES.find((item) => item.value === value);
		if (match !== undefined) {
			positiveTaxCategory = match.value;
			markDirty();
		}
	}

	function setNegativeTaxCategory(value: string): void {
		const match = TAX_CATEGORIES.find((item) => item.value === value);
		if (match !== undefined) {
			negativeTaxCategory = match.value;
			markDirty();
		}
	}

	function onFileChange(event: Event): void {
		const input = event.currentTarget;
		if (!(input instanceof HTMLInputElement)) return;
		selectedFile = input.files?.[0] ?? null;
		markDirty();
	}

	function formatFileSize(bytes: number): string {
		if (bytes < 1024) return `${bytes} B`;
		if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
		return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
	}

	function summarizePendingJournal(journal: PendingJournal | null): string {
		if (journal === null) return '—';
		const lines = journal.lines
			.map(
				(line) =>
					`${formatSide(line.side)} ${line.account_code} ${formatYen(line.amount)}（${formatTaxCategory(line.tax_category)}）`
			)
			.join(' / ');
		return `${journal.date} ${journal.description} | ${lines}`;
	}

	async function buildRequest(): Promise<ImportCsvRequest | null> {
		if (selectedFile === null) {
			error = 'CSV ファイルを選択してください';
			rowErrors = [];
			return null;
		}
		if (selectedFile.size > MAX_IMPORT_FILE_BYTES) {
			error = 'ファイルサイズが上限（16 MiB）を超えています';
			rowErrors = [];
			return null;
		}
		const built = buildCsvImportProfile({
			source,
			kind,
			base_account: baseAccount,
			base_side_for_positive: baseSideForPositive,
			positive_counter_account: positiveCounterAccount,
			negative_counter_account: negativeCounterAccount,
			positive_tax_category: positiveTaxCategory,
			negative_tax_category: negativeTaxCategory,
			date_column: dateColumn,
			amount_layout: amountLayout,
			amount_column: amountColumn,
			withdrawal_column: withdrawalColumn,
			deposit_column: depositColumn,
			description_column: descriptionColumn,
			counterparty_column: counterpartyColumn,
			header_rows: headerRows,
			footer_rows: footerRows
		});
		if (!built.ok) {
			error = built.message;
			rowErrors = [];
			return null;
		}
		const buffer = await selectedFile.arrayBuffer();
		return {
			profile: built.input,
			file_name: selectedFile.name,
			content_base64: toBase64(buffer)
		};
	}

	function handleFailure(cause: unknown): void {
		error = errorMessage(cause);
		rowErrors = cause instanceof ApiError ? extractImportRowErrors(cause.details) : [];
	}

	async function runPreview(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (pendingAction !== null) return;
		error = null;
		rowErrors = [];
		applyResult = null;
		const request = await buildRequest();
		if (request === null) return;
		pendingAction = 'preview';
		try {
			preview = await previewCsvImport(request);
		} catch (cause) {
			preview = null;
			handleFailure(cause);
		} finally {
			pendingAction = null;
		}
	}

	async function runApply(): Promise<void> {
		if (pendingAction !== null || preview === null) return;
		error = null;
		rowErrors = [];
		const request = await buildRequest();
		if (request === null) return;
		pendingAction = 'apply';
		try {
			const applied = await applyCsvImport(request);
			applyResult = applied;
			preview = applied.preview;
			toast.success(
				`${applied.rows_imported} 件の仕訳を取り込みました（重複 ${applied.rows_duplicate} 件）`
			);
			await invalidateAll();
		} catch (cause) {
			handleFailure(cause);
		} finally {
			pendingAction = null;
		}
	}
</script>

<div class="flex flex-col gap-6">
	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">CSV 取込</Card.Title>
			<Card.Description>
				列マッピングと CSV ファイルから仕訳候補をプレビューして取り込みます（設定は保存しません）
			</Card.Description>
		</Card.Header>
		<Card.Content>
			<form onsubmit={runPreview} class="flex flex-col gap-6">
				<section class="flex flex-col gap-4">
					<h2 class="text-sm font-medium">取込元</h2>
					<Field.FieldGroup>
						<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
							<Field.Field>
								<Field.FieldLabel for="import-source">取込元識別子</Field.FieldLabel>
								<Input
									id="import-source"
									placeholder="mufg-bank"
									bind:value={source}
									oninput={markDirty}
								/>
								<Field.FieldDescription>英小文字・数字・ハイフン・アンダースコア</Field.FieldDescription>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-kind">種別</Field.FieldLabel>
								<Select.Root
									type="single"
									value={kind}
									items={[...SOURCE_KIND_OPTIONS]}
									onValueChange={setKind}
								>
									<Select.Trigger id="import-kind" class="w-full">
										<Select.Value placeholder="種別" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each SOURCE_KIND_OPTIONS as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-base-side">正の金額の基準口座側</Field.FieldLabel>
								<Select.Root
									type="single"
									value={baseSideForPositive}
									items={[...BASE_SIDE_OPTIONS]}
									onValueChange={setBaseSide}
								>
									<Select.Trigger id="import-base-side" class="w-full">
										<Select.Value placeholder="借方 / 貸方" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each BASE_SIDE_OPTIONS as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
							</Field.Field>
						</div>
					</Field.FieldGroup>
				</section>

				<section class="flex flex-col gap-4">
					<h2 class="text-sm font-medium">勘定科目と税区分</h2>
					{#if accounts.length === 0}
						<p class="text-muted-foreground text-sm">
							勘定科目が登録されていません。先に勘定科目を作成してください。
						</p>
					{/if}
					<Field.FieldGroup>
						<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
							<Field.Field>
								<Field.FieldLabel for="import-base-account">基準口座</Field.FieldLabel>
								<Select.Root
									type="single"
									value={baseAccount}
									items={accountItems}
									onValueChange={(value) => {
										baseAccount = value;
										markDirty();
									}}
								>
									<Select.Trigger id="import-base-account" class="w-full">
										<Select.Value placeholder="科目を選択" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each accountItems as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-positive-counter-account">
									正の相手科目
								</Field.FieldLabel>
								<Select.Root
									type="single"
									value={positiveCounterAccount}
									items={accountItems}
									onValueChange={(value) => {
										positiveCounterAccount = value;
										markDirty();
									}}
								>
									<Select.Trigger id="import-positive-counter-account" class="w-full">
										<Select.Value placeholder="科目を選択" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each accountItems as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-negative-counter-account">
									負の相手科目
								</Field.FieldLabel>
								<Select.Root
									type="single"
									value={negativeCounterAccount}
									items={accountItems}
									onValueChange={(value) => {
										negativeCounterAccount = value;
										markDirty();
									}}
								>
									<Select.Trigger id="import-negative-counter-account" class="w-full">
										<Select.Value placeholder="科目を選択" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each accountItems as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-positive-tax-category">正の税区分</Field.FieldLabel>
								<Select.Root
									type="single"
									value={positiveTaxCategory}
									items={taxCategoryItems}
									onValueChange={setPositiveTaxCategory}
								>
									<Select.Trigger id="import-positive-tax-category" class="w-full">
										<Select.Value placeholder="税区分" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each taxCategoryItems as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-negative-tax-category">負の税区分</Field.FieldLabel>
								<Select.Root
									type="single"
									value={negativeTaxCategory}
									items={taxCategoryItems}
									onValueChange={setNegativeTaxCategory}
								>
									<Select.Trigger id="import-negative-tax-category" class="w-full">
										<Select.Value placeholder="税区分" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each taxCategoryItems as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
							</Field.Field>
						</div>
					</Field.FieldGroup>
				</section>

				<section class="flex flex-col gap-4">
					<h2 class="text-sm font-medium">列指定と行数</h2>
					<Field.FieldGroup>
						<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
							<Field.Field>
								<Field.FieldLabel for="import-date-column">日付列</Field.FieldLabel>
								<Input
									id="import-date-column"
									placeholder="日付 または 0"
									bind:value={dateColumn}
									oninput={markDirty}
								/>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-description-column">摘要列</Field.FieldLabel>
								<Input
									id="import-description-column"
									placeholder="摘要 または 2"
									bind:value={descriptionColumn}
									oninput={markDirty}
								/>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-counterparty-column">
									取引先列（任意）
								</Field.FieldLabel>
								<Input
									id="import-counterparty-column"
									placeholder="取引先 または 3"
									bind:value={counterpartyColumn}
									oninput={markDirty}
								/>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-amount-layout">金額レイアウト</Field.FieldLabel>
								<Select.Root
									type="single"
									value={amountLayout}
									items={[...AMOUNT_LAYOUT_OPTIONS]}
									onValueChange={setAmountLayout}
								>
									<Select.Trigger id="import-amount-layout" class="w-full">
										<Select.Value placeholder="レイアウト" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each AMOUNT_LAYOUT_OPTIONS as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
							</Field.Field>
							{#if amountLayout === 'signed'}
								<Field.Field>
									<Field.FieldLabel for="import-amount-column">金額列</Field.FieldLabel>
									<Input
										id="import-amount-column"
										placeholder="金額 または 1"
										bind:value={amountColumn}
										oninput={markDirty}
									/>
								</Field.Field>
							{:else}
								<Field.Field>
									<Field.FieldLabel for="import-withdrawal-column">出金列</Field.FieldLabel>
									<Input
										id="import-withdrawal-column"
										placeholder="出金 または 1"
										bind:value={withdrawalColumn}
										oninput={markDirty}
									/>
								</Field.Field>
								<Field.Field>
									<Field.FieldLabel for="import-deposit-column">入金列</Field.FieldLabel>
									<Input
										id="import-deposit-column"
										placeholder="入金 または 2"
										bind:value={depositColumn}
										oninput={markDirty}
									/>
								</Field.Field>
							{/if}
							<Field.Field>
								<Field.FieldLabel for="import-header-rows">先頭ヘッダ行数</Field.FieldLabel>
								<Input
									id="import-header-rows"
									type="number"
									inputmode="numeric"
									min="0"
									step="1"
									class="text-right tabular-nums"
									value={headerRows}
									oninput={(event) => {
										headerRows = event.currentTarget.value;
										markDirty();
									}}
								/>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="import-footer-rows">末尾除外行数</Field.FieldLabel>
								<Input
									id="import-footer-rows"
									type="number"
									inputmode="numeric"
									min="0"
									step="1"
									class="text-right tabular-nums"
									value={footerRows}
									oninput={(event) => {
										footerRows = event.currentTarget.value;
										markDirty();
									}}
								/>
							</Field.Field>
						</div>
					</Field.FieldGroup>
					<p class="text-muted-foreground text-xs">
						各列はヘッダ列名または 0 始まりの列番号で指定します。
					</p>
				</section>

				<section class="flex flex-col gap-3">
					<h2 class="text-sm font-medium">CSV ファイル</h2>
					<Field.Field>
						<Field.FieldLabel for="import-file">ファイルを選択（UTF-8 / Shift_JIS）</Field.FieldLabel>
						<input
							id="import-file"
							type="file"
							accept=".csv,text/csv"
							onchange={onFileChange}
							class="border-input bg-background text-sm file:border-0 file:bg-transparent file:pr-3 file:text-sm file:font-medium flex h-10 w-full rounded-md border px-3 py-2"
						/>
						{#if selectedFile !== null}
							<Field.FieldDescription>
								{selectedFile.name}（{formatFileSize(selectedFile.size)}）
							</Field.FieldDescription>
						{/if}
					</Field.Field>
				</section>

				{#if error !== null}
					<Alert variant="destructive">
						<AlertDescription class="flex flex-col gap-2">
							<span>{error}</span>
							{#if rowErrors.length > 0}
								<ul class="list-disc pl-5 text-xs">
									{#each rowErrors as item (`${item.row_number}-${item.message}`)}
										<li>{item.row_number} 行目: {item.message}</li>
									{/each}
								</ul>
							{/if}
						</AlertDescription>
					</Alert>
				{/if}

				<div class="flex flex-wrap justify-end gap-3">
					<Button type="submit" variant="outline" disabled={pendingAction !== null}>
						{#if pendingAction === 'preview'}
							<Spinner data-icon="inline-start" />
						{/if}
						プレビュー
					</Button>
					<Button
						type="button"
						disabled={pendingAction !== null || preview === null}
						onclick={() => void runApply()}
					>
						{#if pendingAction === 'apply'}
							<Spinner data-icon="inline-start" />
						{/if}
						適用する
					</Button>
				</div>
			</form>
		</Card.Content>
	</Card.Root>

	{#if applyResult !== null}
		<Card.Root class="min-w-0">
			<Card.Header>
				<Card.Title class="font-serif text-lg font-semibold">取込結果</Card.Title>
				<Card.Description>履歴 #{applyResult.import_id}</Card.Description>
			</Card.Header>
			<Card.Content>
				<dl class="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-3">
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">登録件数</dt>
						<dd class="text-sm tabular-nums">{applyResult.rows_imported} 件</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">重複スキップ</dt>
						<dd class="text-sm tabular-nums">{applyResult.rows_duplicate} 件</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">作成された仕訳 ID</dt>
						<dd class="font-mono text-xs tabular-nums">
							{applyResult.journal_ids.length > 0
								? applyResult.journal_ids.map((id) => `#${id}`).join(', ')
								: '—'}
						</dd>
					</div>
				</dl>
			</Card.Content>
		</Card.Root>
	{/if}

	{#if preview !== null}
		<Card.Root class="min-w-0">
			<Card.Header>
				<Card.Title class="font-serif text-lg font-semibold">プレビュー</Card.Title>
				<Card.Description>
					{preview.file_name ?? '（ファイル名なし）'}・{formatCsvEncoding(preview.encoding)}・全
					{preview.rows_total} 行
				</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-col gap-6">
				<dl class="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-5">
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">新規</dt>
						<dd class="text-sm tabular-nums">{preview.summary.new}</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">既存と重複</dt>
						<dd class="text-sm tabular-nums">{preview.summary.duplicate_existing}</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">ファイル内重複</dt>
						<dd class="text-sm tabular-nums">{preview.summary.duplicate_in_file}</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">不正</dt>
						<dd class="text-sm tabular-nums">{preview.summary.invalid}</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">SHA-256</dt>
						<dd class="truncate font-mono text-xs" title={preview.file_sha256}>
							{preview.file_sha256.slice(0, 12)}…
						</dd>
					</div>
				</dl>

				{#if preview.candidates.length === 0}
					<p class="text-muted-foreground text-sm">対象のデータ行はありません</p>
				{:else}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head class="text-right">行</Table.Head>
								<Table.Head>状態</Table.Head>
								<Table.Head>日付</Table.Head>
								<Table.Head class="text-right">金額</Table.Head>
								<Table.Head>摘要</Table.Head>
								<Table.Head>取引先</Table.Head>
								<Table.Head>仕訳内容</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each preview.candidates as candidate (candidate.row_number)}
								<Table.Row>
									<Table.Cell class="text-right font-mono text-xs tabular-nums">
										{candidate.row_number}
									</Table.Cell>
									<Table.Cell class="whitespace-nowrap text-xs">
										{formatCandidateStatus(candidate.status)}
									</Table.Cell>
									<Table.Cell class="font-mono text-xs whitespace-nowrap">
										{candidate.date ?? '—'}
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										{#if candidate.amount !== null}
											<Amount value={candidate.amount} />
										{:else}
											—
										{/if}
									</Table.Cell>
									<Table.Cell>{candidate.description ?? '—'}</Table.Cell>
									<Table.Cell class="text-muted-foreground">
										{candidate.counterparty ?? '—'}
									</Table.Cell>
									<Table.Cell class="text-muted-foreground text-xs">
										{summarizePendingJournal(candidate.journal)}
									</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				{/if}
			</Card.Content>
		</Card.Root>
	{/if}

	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">取込履歴</Card.Title>
			<Card.Description>適用済みの CSV 取込記録</Card.Description>
		</Card.Header>
		<Card.Content>
			{#if sortedSources.length === 0}
				<Empty>
					<EmptyHeader>
						<EmptyTitle>取込履歴はありません</EmptyTitle>
						<EmptyDescription>CSV 取込を適用するとここに記録されます。</EmptyDescription>
					</EmptyHeader>
				</Empty>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head class="text-right">ID</Table.Head>
							<Table.Head>取込日時</Table.Head>
							<Table.Head>取込元</Table.Head>
							<Table.Head>種別</Table.Head>
							<Table.Head>ファイル名</Table.Head>
							<Table.Head class="text-right">取込行</Table.Head>
							<Table.Head class="text-right">重複行</Table.Head>
							<Table.Head class="text-right">合計行</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each sortedSources as item (item.id)}
							<Table.Row>
								<Table.Cell class="text-right font-mono text-xs tabular-nums">{item.id}</Table.Cell>
								<Table.Cell class="font-mono text-xs whitespace-nowrap">{item.imported_at}</Table.Cell>
								<Table.Cell class="font-mono text-xs">{item.source}</Table.Cell>
								<Table.Cell class="whitespace-nowrap">{formatSourceKind(item.kind)}</Table.Cell>
								<Table.Cell class="text-muted-foreground">{item.file_name ?? '—'}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{item.rows_imported}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{item.rows_duplicate}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{item.rows_total}</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			{/if}
		</Card.Content>
	</Card.Root>
</div>
