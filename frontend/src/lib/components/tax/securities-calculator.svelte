<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import * as Card from '#lib/components/ui/card';
	import * as Table from '#lib/components/ui/table';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button, buttonVariants } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import Amount from '#lib/components/reports/amount.svelte';
	import TaxResultTable from '#lib/components/tax/tax-result-table.svelte';
	import TaxResultEvidence from '#lib/components/tax/tax-result-evidence.svelte';
	import { errorMessage } from '#lib/api/errors';
	import { calculateSecuritiesTax } from '#lib/api/tax';
	import type {
		DividendTaxationMethod,
		SecuritiesAccount,
		SecuritiesInstrument,
		SecuritiesTaxRequest,
		SecuritiesTaxResult
	} from '#lib/api/types';
	import {
		ACCOUNT_REPORTING_OPTIONS,
		DIVIDEND_METHOD_OPTIONS,
		DIVIDEND_TAXATION_OPTIONS,
		buildSecuritiesTaxRequest,
		defaultSecuritiesDraft,
		dividendRowLabel,
		formatAccountReporting,
		securitiesTaxEvidence,
		setSecuritiesTaxHandoff,
		type AccountTaxDraft
	} from '#lib/tax';
	import {
		formatAccountKind,
		formatIncomeKind,
		formatInstrumentKind,
		formatQuantity
	} from '#lib/securities';
	import { formatYen } from '#lib/format';

	let {
		initialYear,
		accounts,
		instruments
	}: {
		initialYear: number;
		accounts: SecuritiesAccount[];
		instruments: SecuritiesInstrument[];
	} = $props();

	let taxYear = $state(untrack(() => String(initialYear)));
	let settings = $state<AccountTaxDraft[]>(
		untrack(() => defaultSecuritiesDraft(initialYear, accounts).accounts)
	);
	let dividendMethod = $state<DividendTaxationMethod>('separate');
	let result = $state<SecuritiesTaxResult | null>(null);
	let lastRequest = $state<SecuritiesTaxRequest | null>(null);
	let error = $state<string | null>(null);
	let pending = $state(false);

	function setReporting(index: number, value: string): void {
		const setting = settings[index];
		if (setting === undefined) return;
		const match = ACCOUNT_REPORTING_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) setting.reporting = match.value;
	}

	function setDividendTaxation(index: number, value: string): void {
		const setting = settings[index];
		if (setting === undefined) return;
		const match = DIVIDEND_TAXATION_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) setting.dividend_taxation = match.value;
	}

	function setDividendMethod(value: string): void {
		const match = DIVIDEND_METHOD_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) dividendMethod = match.value;
	}

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (pending) return;
		const built = buildSecuritiesTaxRequest({
			tax_year: taxYear,
			accounts: settings.map((item) => ({ ...item })),
			dividend_method: dividendMethod
		});
		if (!built.ok) {
			error = built.message;
			return;
		}
		pending = true;
		error = null;
		try {
			result = await calculateSecuritiesTax(built.input);
			lastRequest = built.input;
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			pending = false;
		}
	}

	function handoffToIncome(): void {
		if (result === null || lastRequest === null) return;
		setSecuritiesTaxHandoff(result.securities_summary, lastRequest);
		void goto(`/tax?tab=income&year=${result.tax_year}`);
	}

	const accountById = $derived(new Map(accounts.map((account) => [account.id, account])));
	const instrumentById = $derived(new Map(instruments.map((instrument) => [instrument.id, instrument])));
	const accountRows = $derived(
		accounts.map((account, index) => ({ account, index, setting: settings[index] }))
	);

	const filingLabel = $derived(
		result === null
			? ''
			: result.filing_tax > 0
				? '申告納税額（納付）'
				: result.filing_tax < 0
					? '申告納税額（還付）'
					: '申告納税額'
	);

	const metaItems = $derived(
		result === null
			? []
			: [
					{ label: '課税標準', value: `${formatYen(result.taxable_base)} 円` },
					{ label: '所得税', value: `${formatYen(result.income_tax)} 円` },
					{ label: '復興特別所得税', value: `${formatYen(result.reconstruction_tax)} 円` },
					{ label: '所得税及び復興特別所得税', value: `${formatYen(result.total_tax)} 円` },
					{ label: '源泉徴収税額', value: `${formatYen(result.withholding_tax)} 円` }
				]
	);

	const taxRows = $derived(
		result === null
			? []
			: [
					{ label: '損益通算後の譲渡所得等', value: result.listed_gain_after_offset },
					{ label: '損益通算後の配当所得等', value: result.dividend_income_after_offset },
					{ label: '申告分離課税の譲渡所得等', value: result.listed_gain_after },
					{ label: '申告分離課税の配当所得等', value: result.dividend_income_after },
					{ label: '申告分離課税の利子所得等', value: result.interest_income_after },
					{ label: '課税標準', value: result.taxable_base },
					{ label: '所得税', value: result.income_tax },
					{ label: '復興特別所得税', value: result.reconstruction_tax },
					{ label: '源泉徴収税額', value: result.withholding_tax }
				]
	);

	const taxTotal = $derived(
		result === null ? null : { label: '所得税及び復興特別所得税', value: result.total_tax }
	);

	const dividendSummaryRows = $derived(
		result === null
			? []
			: [
					{ label: '総合課税（国内株式）', value: result.dividends.general_stock_dividends },
					{ label: '総合課税（投資信託）', value: result.dividends.general_fund_distributions },
					{ label: '総合課税（外国法人）', value: result.dividends.general_foreign_dividends },
					{ label: '総合課税の配当所得合計', value: result.dividends.general_dividend_income },
					{ label: '申告分離課税の配当所得', value: result.dividends.separate_dividend_income },
					{ label: '申告分離課税の利子所得', value: result.dividends.separate_interest_income },
					{ label: '申告不要', value: result.dividends.omitted_income },
					{ label: 'NISA（非課税）', value: result.dividends.nisa_income },
					{ label: '元本払戻金（特別分配金）', value: result.dividends.special_returns },
					{ label: '源泉徴収税額', value: result.dividends.withholding_tax },
					{ label: '外国源泉税額', value: result.dividends.foreign_tax },
					{ label: '損益通算で控除した配当等・利子等', value: result.disposal_loss_used_against_dividends }
				]
	);

	const disposalRows = $derived(
		result === null
			? []
			: result.disposal.groups.map((group, index) => {
					const account = group.account_id === null ? null : accountById.get(group.account_id);
					const instrument = instrumentById.get(group.instrument_id);
					return {
						key: `${index}-${group.account_id ?? 'general'}-${group.instrument_id}-${group.kind}`,
						account:
							group.account_id === null
								? '一般口座（合算）'
								: (account?.name ?? `口座 #${group.account_id}`),
						instrument:
							instrument === undefined
								? `銘柄 #${group.instrument_id}`
								: `${instrument.symbol} ${instrument.name}`,
						kind: formatInstrumentKind(group.kind),
						reporting: formatAccountReporting(group.reporting),
						proceeds: group.proceeds,
						acquisitionCost: group.acquisition_cost,
						transferFees: group.transfer_fees,
						gain: group.gain,
						withholdingTax: group.withholding_tax,
						remainingQuantity: formatQuantity(group.remaining_quantity)
					};
				})
	);

	const dividendRows = $derived(
		result === null
			? []
			: result.dividends.groups.map((group, index) => {
					const account = accountById.get(group.account_id);
					const instrument = instrumentById.get(group.instrument_id);
					return {
						key: `${index}-${group.account_id}-${group.instrument_id}-${group.kind}`,
						account: account?.name ?? `口座 #${group.account_id}`,
						instrument:
							instrument === undefined
								? `銘柄 #${group.instrument_id}`
								: `${instrument.symbol} ${instrument.name}`,
						kind: formatIncomeKind(group.kind),
						taxation: dividendRowLabel(group, account?.kind),
						grossAmount: group.gross_amount,
						withholdingTax: group.withholding_tax,
						foreignTax: group.foreign_tax
					};
				})
	);

	const evidence = $derived(result === null ? null : securitiesTaxEvidence(result));
</script>

{#if accounts.length === 0}
	<Card.Root>
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">証券税の計算</Card.Title>
			<Card.Description>
				証券台帳の記録から譲渡所得等・配当等・利子等の申告税額を計算します
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col items-start gap-4">
			<p class="text-muted-foreground text-sm">
				証券口座が登録されていません。証券台帳で口座と銘柄を先に作成してください。
			</p>
			<a href="/securities?tab=accounts" class={buttonVariants({ variant: 'outline' })}>
				証券台帳で口座を作成
			</a>
		</Card.Content>
	</Card.Root>
{:else}
	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">証券税の計算</Card.Title>
			<Card.Description>
				証券台帳の記録から譲渡所得等・配当等・利子等の申告税額を計算します（入力は保存しません）
			</Card.Description>
		</Card.Header>
		<Card.Content>
			<form onsubmit={submit} class="flex flex-col gap-6">
				<section class="flex flex-col gap-4">
					<h2 class="text-sm font-medium">年分</h2>
					<Field.FieldGroup>
						<div class="grid gap-4 sm:grid-cols-2">
							<Field.Field>
								<Field.FieldLabel for="securities-tax-year">対象年分</Field.FieldLabel>
								<Input
									id="securities-tax-year"
									type="number"
									inputmode="numeric"
									min="1"
									step="1"
									class="max-w-40"
									value={taxYear}
									oninput={(event) => (taxYear = event.currentTarget.value)}
								/>
								<Field.FieldDescription>令和7年分（2025）・令和8年分（2026）に対応</Field.FieldDescription>
							</Field.Field>
						</div>
					</Field.FieldGroup>
				</section>

				<section class="flex flex-col gap-4">
					<h2 class="text-sm font-medium">口座ごとの申告区分と配当・利子の課税方法</h2>
					<div class="flex flex-col gap-3">
						{#each accountRows as row (row.account.id)}
							<div class="flex flex-col gap-3 rounded-md border p-3 sm:flex-row sm:items-end">
								<div class="flex min-w-0 flex-1 flex-col gap-1">
									<span class="font-medium">{row.account.name}</span>
									<span class="text-muted-foreground text-xs">
										{row.account.broker}・{formatAccountKind(row.account.kind)}
									</span>
								</div>
								<Field.Field class="sm:w-44">
									<Field.FieldLabel for="securities-reporting-{row.account.id}">申告区分</Field.FieldLabel>
									<Select.Root
										type="single"
										value={row.setting?.reporting ?? 'report'}
										items={[...ACCOUNT_REPORTING_OPTIONS]}
										onValueChange={(value) => setReporting(row.index, value)}
									>
										<Select.Trigger id="securities-reporting-{row.account.id}" class="w-full">
											<Select.Value placeholder="区分を選択" />
										</Select.Trigger>
										<Select.Content>
											<Select.Group>
												{#each ACCOUNT_REPORTING_OPTIONS as item (item.value)}
													<Select.Item value={item.value} label={item.label} />
												{/each}
											</Select.Group>
										</Select.Content>
									</Select.Root>
								</Field.Field>
								<Field.Field class="sm:w-44">
									<Field.FieldLabel for="securities-dividend-taxation-{row.account.id}">
										配当・利子の課税方法
									</Field.FieldLabel>
									<Select.Root
										type="single"
										value={row.setting?.dividend_taxation ?? 'separate'}
										items={[...DIVIDEND_TAXATION_OPTIONS]}
										onValueChange={(value) => setDividendTaxation(row.index, value)}
									>
										<Select.Trigger
											id="securities-dividend-taxation-{row.account.id}"
											class="w-full"
										>
											<Select.Value placeholder="課税方法を選択" />
										</Select.Trigger>
										<Select.Content>
											<Select.Group>
												{#each DIVIDEND_TAXATION_OPTIONS as item (item.value)}
													<Select.Item value={item.value} label={item.label} />
												{/each}
											</Select.Group>
										</Select.Content>
									</Select.Root>
								</Field.Field>
							</div>
						{/each}
					</div>
					<p class="text-muted-foreground text-xs">
						申告不要を選択できるのは特定口座（源泉徴収あり）のみです。NISA 口座は申告対象外です。
					</p>
				</section>

				<section class="flex flex-col gap-4">
					<h2 class="text-sm font-medium">申告する配当等の課税方法</h2>
					<Field.FieldGroup>
						<div class="grid gap-4 sm:grid-cols-2">
							<Field.Field>
								<Field.FieldLabel for="securities-dividend-method">配当等の課税方法</Field.FieldLabel>
								<Select.Root
									type="single"
									value={dividendMethod}
									items={[...DIVIDEND_METHOD_OPTIONS]}
									onValueChange={setDividendMethod}
								>
									<Select.Trigger id="securities-dividend-method" class="w-full">
										<Select.Value placeholder="課税方法を選択" />
									</Select.Trigger>
									<Select.Content>
										<Select.Group>
											{#each DIVIDEND_METHOD_OPTIONS as item (item.value)}
												<Select.Item value={item.value} label={item.label} />
											{/each}
										</Select.Group>
									</Select.Content>
								</Select.Root>
								<Field.FieldDescription>
									申告する上場株式等の配当等の全額について一括で選択します。利子所得は申告分離課税のままです
								</Field.FieldDescription>
							</Field.Field>
						</div>
					</Field.FieldGroup>
				</section>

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
						計算する
					</Button>
				</div>
			</form>
		</Card.Content>
	</Card.Root>
{/if}

{#if result !== null && evidence !== null}
	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">
				{result.tax_year} 年分 証券税の計算結果
			</Card.Title>
			<Card.Description>
				申告分離課税・総合課税の証券税額（入力・結果は保存していません）
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<div class="flex flex-wrap items-end justify-between gap-4">
				<div class="flex flex-col gap-1">
					<span class="text-muted-foreground text-xs">{filingLabel}</span>
					<span class="font-serif text-4xl font-semibold tabular-nums">
						{formatYen(Math.abs(result.filing_tax))}
						<span class="text-muted-foreground ml-1 font-sans text-base font-normal">円</span>
					</span>
				</div>
				<Button type="button" variant="outline" onclick={handoffToIncome}>
					所得税の計算へ引き継ぐ
				</Button>
			</div>
			<dl class="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-3">
				{#each metaItems as item (item.label)}
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">{item.label}</dt>
						<dd class="text-sm tabular-nums">{item.value}</dd>
					</div>
				{/each}
			</dl>
			<TaxResultTable title="税額の内訳" rows={taxRows} total={taxTotal} />
			<TaxResultTable title="配当・利子の内訳" rows={dividendSummaryRows} />
			<div class="flex flex-col gap-2">
				<h3 class="text-sm font-medium">譲渡所得等の明細</h3>
				{#if disposalRows.length === 0}
					<p class="text-muted-foreground text-sm">明細はありません</p>
				{:else}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>口座</Table.Head>
								<Table.Head>銘柄</Table.Head>
								<Table.Head>区分</Table.Head>
								<Table.Head>申告区分</Table.Head>
								<Table.Head class="text-right">譲渡価額</Table.Head>
								<Table.Head class="text-right">取得費</Table.Head>
								<Table.Head class="text-right">譲渡費用</Table.Head>
								<Table.Head class="text-right">譲渡損益</Table.Head>
								<Table.Head class="text-right">源泉徴収税額</Table.Head>
								<Table.Head class="text-right">年末残数量</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each disposalRows as row (row.key)}
								<Table.Row>
									<Table.Cell>{row.account}</Table.Cell>
									<Table.Cell>{row.instrument}</Table.Cell>
									<Table.Cell class="whitespace-nowrap">{row.kind}</Table.Cell>
									<Table.Cell class="whitespace-nowrap">{row.reporting}</Table.Cell>
									<Table.Cell class="text-right tabular-nums"><Amount value={row.proceeds} /></Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										<Amount value={row.acquisitionCost} />
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										<Amount value={row.transferFees} />
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums"><Amount value={row.gain} /></Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										<Amount value={row.withholdingTax} />
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums">{row.remainingQuantity}</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				{/if}
			</div>
			<div class="flex flex-col gap-2">
				<h3 class="text-sm font-medium">配当・利子の明細</h3>
				{#if dividendRows.length === 0}
					<p class="text-muted-foreground text-sm">明細はありません</p>
				{:else}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>口座</Table.Head>
								<Table.Head>銘柄</Table.Head>
								<Table.Head>収益区分</Table.Head>
								<Table.Head>課税方法</Table.Head>
								<Table.Head class="text-right">収入金額</Table.Head>
								<Table.Head class="text-right">源泉徴収税額</Table.Head>
								<Table.Head class="text-right">外国源泉税額</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each dividendRows as row (row.key)}
								<Table.Row>
									<Table.Cell>{row.account}</Table.Cell>
									<Table.Cell>{row.instrument}</Table.Cell>
									<Table.Cell class="whitespace-nowrap">{row.kind}</Table.Cell>
									<Table.Cell class="whitespace-nowrap">{row.taxation}</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										<Amount value={row.grossAmount} />
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										<Amount value={row.withholdingTax} />
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										<Amount value={row.foreignTax} />
									</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				{/if}
			</div>
			{#if result.carryover_used.length > 0}
				<div class="flex flex-col gap-2">
					<h3 class="text-sm font-medium">繰越控除で控除した額</h3>
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>年分</Table.Head>
								<Table.Head class="text-right">控除額</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each result.carryover_used as row (row.year)}
								<Table.Row>
									<Table.Cell>{row.year} 年分</Table.Cell>
									<Table.Cell class="text-right tabular-nums"><Amount value={row.amount} /></Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				</div>
			{/if}
			{#if result.carryover_out.length > 0}
				<div class="flex flex-col gap-2">
					<h3 class="text-sm font-medium">翌年への繰越</h3>
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>年分</Table.Head>
								<Table.Head class="text-right">未控除残高</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each result.carryover_out as row (row.year)}
								<Table.Row>
									<Table.Cell>{row.year} 年分</Table.Cell>
									<Table.Cell class="text-right tabular-nums"><Amount value={row.amount} /></Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				</div>
			{/if}
			<TaxResultEvidence
				sources={evidence.sources}
				assumptions={evidence.assumptions}
				disclaimer={evidence.disclaimer}
			/>
		</Card.Content>
	</Card.Root>
{/if}
