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
	import { Checkbox } from '#lib/components/ui/checkbox';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import Amount from '#lib/components/reports/amount.svelte';
	import {
		createAsset,
		deleteAsset,
		getAssetSchedule,
		updateAsset
	} from '#lib/api/assets';
	import { errorMessage } from '#lib/api/errors';
	import type {
		Account,
		AssetClass,
		DepreciationEntry,
		DepreciationMethod,
		ExpensePolicy,
		FixedAsset
	} from '#lib/api/types';
	import {
		ASSET_CLASS_OPTIONS,
		buildFixedAssetRequest,
		DEPRECIATION_METHOD_OPTIONS,
		EXPENSE_POLICY_OPTIONS,
		formatAssetClass,
		formatDepreciationMethod,
		formatExpensePolicy,
		toFixedAssetDraft
	} from '#lib/assets';
	import { parseIntegerField } from '#lib/amounts';
	import { formatAccountLabel } from '#lib/format';

	let {
		assets,
		accounts,
		defaultThroughYear
	}: {
		assets: FixedAsset[];
		accounts: Account[];
		defaultThroughYear: number;
	} = $props();

	const NONE_ACCOUNT = '__none__';

	const accountItems = $derived(
		accounts.map((account) => ({ value: account.code, label: formatAccountLabel(account) }))
	);

	const accumulatedItems = $derived([
		{ value: NONE_ACCOUNT, label: 'なし（直接法）' },
		...accountItems
	]);

	// ---- 登録・編集ダイアログ ----
	let formOpen = $state(false);
	let editingAsset = $state<FixedAsset | null>(null);
	let name = $state('');
	let assetClass = $state<AssetClass>('tools_fixtures');
	let acquisitionDate = $state('');
	let serviceStartDate = $state('');
	let acquisitionCost = $state('');
	let policy = $state<ExpensePolicy>('depreciable');
	let usefulLifeYears = $state('');
	let method = $state<DepreciationMethod>('straight_line');
	let isShortLife = $state(false);
	let isForLeasing = $state(false);
	let assetAccountCode = $state('');
	let accumulatedAccountCode = $state(NONE_ACCOUNT);
	let expenseAccountCode = $state('');
	let formError = $state<string | null>(null);
	let formPending = $state(false);

	// ---- 削除ダイアログ ----
	let deleteTarget = $state<FixedAsset | null>(null);
	let deleteError = $state<string | null>(null);
	let deletePending = $state(false);

	// ---- スケジュールダイアログ ----
	let scheduleTarget = $state<FixedAsset | null>(null);
	let throughYear = $state('');
	let scheduleEntries = $state<DepreciationEntry[] | null>(null);
	let scheduleError = $state<string | null>(null);
	let schedulePending = $state(false);

	function setAssetClass(value: string): void {
		const match = ASSET_CLASS_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) assetClass = match.value;
	}

	function setPolicy(value: string): void {
		const match = EXPENSE_POLICY_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) policy = match.value;
	}

	function setMethod(value: string): void {
		const match = DEPRECIATION_METHOD_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) method = match.value;
	}

	function openCreate(): void {
		editingAsset = null;
		name = '';
		assetClass = 'tools_fixtures';
		acquisitionDate = '';
		serviceStartDate = '';
		acquisitionCost = '';
		policy = 'depreciable';
		usefulLifeYears = '';
		method = 'straight_line';
		isShortLife = false;
		isForLeasing = false;
		assetAccountCode = '';
		accumulatedAccountCode = NONE_ACCOUNT;
		expenseAccountCode = '';
		formError = null;
		formOpen = true;
	}

	function openEdit(asset: FixedAsset): void {
		const draft = toFixedAssetDraft(asset);
		editingAsset = asset;
		name = draft.name;
		assetClass = draft.class;
		acquisitionDate = draft.acquisition_date;
		serviceStartDate = draft.service_start_date;
		acquisitionCost = draft.acquisition_cost;
		policy = draft.policy;
		usefulLifeYears = draft.useful_life_years;
		method = draft.method;
		isShortLife = draft.is_short_life;
		isForLeasing = draft.is_for_leasing;
		assetAccountCode = draft.asset_account_code;
		accumulatedAccountCode =
			draft.accumulated_depreciation_account_code === ''
				? NONE_ACCOUNT
				: draft.accumulated_depreciation_account_code;
		expenseAccountCode = draft.depreciation_expense_account_code;
		formError = null;
		formOpen = true;
	}

	async function submitForm(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (formPending) return;
		const built = buildFixedAssetRequest({
			name,
			class: assetClass,
			acquisition_date: acquisitionDate,
			service_start_date: serviceStartDate,
			acquisition_cost: acquisitionCost,
			useful_life_years: usefulLifeYears,
			method,
			policy,
			is_short_life: isShortLife,
			is_for_leasing: isForLeasing,
			asset_account_code: assetAccountCode,
			accumulated_depreciation_account_code:
				accumulatedAccountCode === NONE_ACCOUNT ? '' : accumulatedAccountCode,
			depreciation_expense_account_code: expenseAccountCode
		});
		if (!built.ok) {
			formError = built.message;
			return;
		}
		formPending = true;
		formError = null;
		try {
			if (editingAsset === null) {
				const created = await createAsset(built.input);
				toast.success(`固定資産「${created.name}」を登録しました`);
			} else {
				const updated = await updateAsset(editingAsset.id, built.input);
				toast.success(`固定資産「${updated.name}」を更新しました`);
			}
			formOpen = false;
			await invalidateAll();
		} catch (cause) {
			formError = errorMessage(cause);
		} finally {
			formPending = false;
		}
	}

	async function confirmDelete(): Promise<void> {
		if (deletePending || deleteTarget === null) return;
		deletePending = true;
		deleteError = null;
		try {
			await deleteAsset(deleteTarget.id);
			toast.success(`固定資産「${deleteTarget.name}」を削除しました`);
			deleteTarget = null;
			await invalidateAll();
		} catch (cause) {
			deleteError = errorMessage(cause);
		} finally {
			deletePending = false;
		}
	}

	function openSchedule(asset: FixedAsset): void {
		scheduleTarget = asset;
		throughYear = String(defaultThroughYear);
		scheduleEntries = null;
		scheduleError = null;
		void loadSchedule();
	}

	async function loadSchedule(event?: SubmitEvent): Promise<void> {
		event?.preventDefault();
		if (schedulePending || scheduleTarget === null) return;
		const parsed = parseIntegerField('終了年度', throughYear);
		if (!parsed.ok) {
			scheduleError = parsed.message;
			return;
		}
		schedulePending = true;
		scheduleError = null;
		try {
			scheduleEntries = await getAssetSchedule(scheduleTarget.id, parsed.value);
		} catch (cause) {
			scheduleEntries = null;
			scheduleError = errorMessage(cause);
		} finally {
			schedulePending = false;
		}
	}
</script>

<Card.Root class="min-w-0">
	<Card.Header class="flex flex-row flex-wrap items-center justify-between gap-4">
		<div class="flex flex-col gap-1">
			<Card.Title class="font-serif text-lg font-semibold">資産一覧</Card.Title>
			<Card.Description>登録済みの固定資産（ID 昇順）</Card.Description>
		</div>
		<Button onclick={openCreate}>固定資産を登録</Button>
	</Card.Header>
	<Card.Content>
		{#if assets.length === 0}
			<Empty>
				<EmptyHeader>
					<EmptyTitle>登録された固定資産はありません</EmptyTitle>
					<EmptyDescription>固定資産を登録すると償却スケジュールと記帳が使えます。</EmptyDescription>
				</EmptyHeader>
			</Empty>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head class="text-right">ID</Table.Head>
						<Table.Head>資産名</Table.Head>
						<Table.Head>区分</Table.Head>
						<Table.Head>取得日</Table.Head>
						<Table.Head>供用開始日</Table.Head>
						<Table.Head class="text-right">取得価額</Table.Head>
						<Table.Head class="text-right">耐用年数</Table.Head>
						<Table.Head>償却方法</Table.Head>
						<Table.Head>扱い</Table.Head>
						<Table.Head class="text-right">操作</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each assets as asset (asset.id)}
						<Table.Row>
							<Table.Cell class="text-right font-mono text-xs tabular-nums">{asset.id}</Table.Cell>
							<Table.Cell>{asset.name}</Table.Cell>
							<Table.Cell class="whitespace-nowrap text-sm">{formatAssetClass(asset.class)}</Table.Cell>
							<Table.Cell class="font-mono text-xs whitespace-nowrap">{asset.acquisition_date}</Table.Cell>
							<Table.Cell class="font-mono text-xs whitespace-nowrap">{asset.service_start_date}</Table.Cell>
							<Table.Cell class="text-right tabular-nums"><Amount value={asset.acquisition_cost} /></Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{asset.useful_life_years === null ? '—' : `${asset.useful_life_years} 年`}
							</Table.Cell>
							<Table.Cell class="whitespace-nowrap text-sm">{formatDepreciationMethod(asset.method)}</Table.Cell>
							<Table.Cell class="text-muted-foreground whitespace-nowrap text-sm">
								{formatExpensePolicy(asset.policy)}
							</Table.Cell>
							<Table.Cell class="text-right whitespace-nowrap">
								<Button variant="ghost" size="sm" onclick={() => openSchedule(asset)}>
									スケジュール
								</Button>
								<Button variant="ghost" size="sm" onclick={() => openEdit(asset)}>
									編集
								</Button>
								<Button
									variant="ghost"
									size="sm"
									class="text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
									onclick={() => {
										deleteError = null;
										deleteTarget = asset;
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

<Dialog.Root bind:open={formOpen}>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
		<Dialog.Header>
			<Dialog.Title>{editingAsset === null ? '固定資産を登録' : '固定資産を編集'}</Dialog.Title>
			<Dialog.Description>
				償却方法・耐用年数・勘定科目の整合性はサーバーで検証します。
			</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={submitForm} class="flex flex-col gap-4">
			<Field.FieldGroup>
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field class="sm:col-span-2">
						<Field.FieldLabel for="asset-name">資産名</Field.FieldLabel>
						<Input id="asset-name" placeholder="ノート PC" bind:value={name} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="asset-class">資産区分</Field.FieldLabel>
						<Select.Root
							type="single"
							value={assetClass}
							items={[...ASSET_CLASS_OPTIONS]}
							onValueChange={setAssetClass}
						>
							<Select.Trigger id="asset-class" class="w-full">
								<Select.Value placeholder="区分" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each ASSET_CLASS_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="asset-policy">取得価額の扱い</Field.FieldLabel>
						<Select.Root
							type="single"
							value={policy}
							items={[...EXPENSE_POLICY_OPTIONS]}
							onValueChange={setPolicy}
						>
							<Select.Trigger id="asset-policy" class="w-full">
								<Select.Value placeholder="扱い" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each EXPENSE_POLICY_OPTIONS as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="asset-acquisition-date">取得日</Field.FieldLabel>
						<Input id="asset-acquisition-date" type="date" bind:value={acquisitionDate} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="asset-service-start-date">供用開始日</Field.FieldLabel>
						<Input id="asset-service-start-date" type="date" bind:value={serviceStartDate} />
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="asset-cost">取得価額（円）</Field.FieldLabel>
						<Input
							id="asset-cost"
							inputmode="numeric"
							class="text-right tabular-nums"
							placeholder="400000"
							bind:value={acquisitionCost}
						/>
					</Field.Field>
					{#if policy === 'depreciable'}
						<Field.Field>
							<Field.FieldLabel for="asset-useful-life">耐用年数（年）</Field.FieldLabel>
							<Input
								id="asset-useful-life"
								type="number"
								inputmode="numeric"
								min="2"
								max="50"
								step="1"
								class="text-right tabular-nums"
								placeholder="4"
								value={usefulLifeYears}
								oninput={(event) => (usefulLifeYears = event.currentTarget.value)}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="asset-method">償却方法</Field.FieldLabel>
							<Select.Root
								type="single"
								value={method}
								items={[...DEPRECIATION_METHOD_OPTIONS]}
								onValueChange={setMethod}
							>
								<Select.Trigger id="asset-method" class="w-full">
									<Select.Value placeholder="償却方法" />
								</Select.Trigger>
								<Select.Content>
									<Select.Group>
										{#each DEPRECIATION_METHOD_OPTIONS as item (item.value)}
											<Select.Item value={item.value} label={item.label} />
										{/each}
									</Select.Group>
								</Select.Content>
							</Select.Root>
						</Field.Field>
					{/if}
					<Field.Field>
						<Field.FieldLabel for="asset-account">資産勘定</Field.FieldLabel>
						<Select.Root
							type="single"
							value={assetAccountCode}
							items={accountItems}
							onValueChange={(value) => (assetAccountCode = value)}
						>
							<Select.Trigger id="asset-account" class="w-full">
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
						<Field.FieldLabel for="asset-accumulated-account">減価償却累計額（任意）</Field.FieldLabel>
						<Select.Root
							type="single"
							value={accumulatedAccountCode}
							items={accumulatedItems}
							onValueChange={(value) => (accumulatedAccountCode = value)}
						>
							<Select.Trigger id="asset-accumulated-account" class="w-full">
								<Select.Value placeholder="なし（直接法）" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each accumulatedItems as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="asset-expense-account">減価償却費</Field.FieldLabel>
						<Select.Root
							type="single"
							value={expenseAccountCode}
							items={accountItems}
							onValueChange={(value) => (expenseAccountCode = value)}
						>
							<Select.Trigger id="asset-expense-account" class="w-full">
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
					<Field.Field orientation="horizontal">
						<Checkbox id="asset-short-life" bind:checked={isShortLife} />
						<Field.FieldLabel for="asset-short-life">使用可能期間が 1 年未満</Field.FieldLabel>
					</Field.Field>
					<Field.Field orientation="horizontal">
						<Checkbox id="asset-for-leasing" bind:checked={isForLeasing} />
						<Field.FieldLabel for="asset-for-leasing">貸付けの用に供する資産</Field.FieldLabel>
					</Field.Field>
				</div>
			</Field.FieldGroup>
			{#if formError !== null}
				<Alert variant="destructive">
					<AlertDescription>{formError}</AlertDescription>
				</Alert>
			{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" onclick={() => (formOpen = false)}>
					キャンセル
				</Button>
				<Button type="submit" disabled={formPending}>
					{#if formPending}
						<Spinner data-icon="inline-start" />
					{/if}
					{editingAsset === null ? '登録' : '更新'}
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
			<AlertDialog.Title>固定資産を削除</AlertDialog.Title>
			<AlertDialog.Description>
				{deleteTarget?.name} を削除します。償却費が記帳済みの資産は削除できません。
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

<Dialog.Root
	open={scheduleTarget !== null}
	onOpenChange={(open) => {
		if (!open) scheduleTarget = null;
	}}
>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>償却スケジュール：{scheduleTarget?.name}</Dialog.Title>
			<Dialog.Description>指定年度までの年次償却スケジュールを表示します。</Dialog.Description>
		</Dialog.Header>
		<form onsubmit={loadSchedule} class="flex flex-wrap items-end gap-3">
			<Field.Field class="w-40">
				<Field.FieldLabel for="schedule-through-year">終了年度</Field.FieldLabel>
				<Input
					id="schedule-through-year"
					type="number"
					inputmode="numeric"
					step="1"
					value={throughYear}
					oninput={(event) => (throughYear = event.currentTarget.value)}
				/>
			</Field.Field>
			<Button type="submit" variant="outline" disabled={schedulePending}>
				{#if schedulePending}
					<Spinner data-icon="inline-start" />
				{/if}
				表示
			</Button>
		</form>
		{#if scheduleError !== null}
			<Alert variant="destructive">
				<AlertDescription>{scheduleError}</AlertDescription>
			</Alert>
		{/if}
		{#if scheduleEntries !== null}
			{#if scheduleEntries.length === 0}
				<p class="text-muted-foreground text-sm">対象年度の償却データはありません。</p>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>年度</Table.Head>
							<Table.Head class="text-right">期首帳簿価額</Table.Head>
							<Table.Head class="text-right">償却費</Table.Head>
							<Table.Head class="text-right">期末帳簿価額</Table.Head>
							<Table.Head class="text-right">月数</Table.Head>
							<Table.Head>方法</Table.Head>
							<Table.Head>改定率切替</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each scheduleEntries as entry (entry.fiscal_year)}
							<Table.Row>
								<Table.Cell class="font-mono text-xs tabular-nums">{entry.fiscal_year}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									<Amount value={entry.opening_book_value} />
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									<Amount value={entry.depreciation} />
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									<Amount value={entry.closing_book_value} />
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{entry.months_used}</Table.Cell>
								<Table.Cell class="whitespace-nowrap text-sm">
									{formatDepreciationMethod(entry.method_applied)}
								</Table.Cell>
								<Table.Cell class="text-sm">
									{entry.switched_to_revised ? 'あり' : 'なし'}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			{/if}
		{/if}
	</Dialog.Content>
</Dialog.Root>
