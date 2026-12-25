<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Card from '#lib/components/ui/card';
	import * as Select from '#lib/components/ui/select';
	import * as Tabs from '#lib/components/ui/tabs';
	import { buttonVariants } from '#lib/components/ui/button';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import TrialBalanceTable from '#lib/components/reports/trial-balance-table.svelte';
	import ProfitLossTable from '#lib/components/reports/profit-loss-table.svelte';
	import BalanceSheetTable from '#lib/components/reports/balance-sheet-table.svelte';
	import GeneralLedgerTable from '#lib/components/reports/general-ledger-table.svelte';
	import JournalBookTable from '#lib/components/reports/journal-book-table.svelte';
	import { formatAccountLabel } from '#lib/format';

	let { data } = $props();

	let tab = $state(untrack(() => data.tab));
	let account = $state(untrack(() => data.selectedAccount ?? ''));

	function changeYear(value: string | undefined): void {
		if (value === undefined || value === '') return;
		void goto(`/reports?year=${value}&tab=${tab}`);
	}

	function changeAccount(value: string | undefined): void {
		if (value === undefined) return;
		account = value;
		if (data.selectedYear === null) return;
		const suffix = value === '' ? '' : `&account=${encodeURIComponent(value)}`;
		void goto(`/reports?year=${data.selectedYear}&tab=gl${suffix}`);
	}
</script>

<PageHeader title="決算書" description="会計年度の帳票（金額の単位は円）">
	{#snippet actions()}
		{#if data.years.length > 0}
			<Select.Root
				type="single"
				value={data.selectedYear === null ? undefined : String(data.selectedYear)}
				items={data.years.map((fiscalYear) => ({
					value: String(fiscalYear.year),
					label: `${fiscalYear.year} 年分`
				}))}
				onValueChange={changeYear}
			>
				<Select.Trigger class="w-36" aria-label="会計年度">
					<Select.Value placeholder="年度" />
				</Select.Trigger>
				<Select.Content>
					<Select.Group>
						{#each data.years as fiscalYear (fiscalYear.year)}
							<Select.Item value={String(fiscalYear.year)} label={`${fiscalYear.year} 年分`} />
						{/each}
					</Select.Group>
				</Select.Content>
			</Select.Root>
		{/if}
	{/snippet}
</PageHeader>

{#if data.selectedYear === null || data.trialBalance === null || data.profitAndLoss === null || data.balanceSheet === null || data.journalBook === null}
	<Card.Root>
		<Card.Content>
			<Empty>
				<EmptyHeader>
					<EmptyTitle>会計年度がありません</EmptyTitle>
					<EmptyDescription>会計年度を作成すると決算書を表示できます。</EmptyDescription>
				</EmptyHeader>
				<a href="/fiscal-years" class={buttonVariants()}>会計年度へ</a>
			</Empty>
		</Card.Content>
	</Card.Root>
{:else}
	<Tabs.Root bind:value={tab}>
		<Tabs.List>
			<Tabs.Trigger value="trial">残高試算表</Tabs.Trigger>
			<Tabs.Trigger value="pl">損益計算書</Tabs.Trigger>
			<Tabs.Trigger value="bs">貸借対照表</Tabs.Trigger>
			<Tabs.Trigger value="gl">総勘定元帳</Tabs.Trigger>
			<Tabs.Trigger value="book">仕訳帳</Tabs.Trigger>
		</Tabs.List>
		<Tabs.Content value="trial">
			<Card.Root>
				<Card.Header>
					<Card.Title class="font-serif text-lg font-semibold">{data.selectedYear} 年分 残高試算表</Card.Title>
				</Card.Header>
				<Card.Content>
					<TrialBalanceTable report={data.trialBalance} />
				</Card.Content>
			</Card.Root>
		</Tabs.Content>
		<Tabs.Content value="pl">
			<Card.Root>
				<Card.Header>
					<Card.Title class="font-serif text-lg font-semibold">{data.selectedYear} 年分 損益計算書</Card.Title>
				</Card.Header>
				<Card.Content>
					<ProfitLossTable report={data.profitAndLoss} />
				</Card.Content>
			</Card.Root>
		</Tabs.Content>
		<Tabs.Content value="bs">
			<Card.Root>
				<Card.Header>
					<Card.Title class="font-serif text-lg font-semibold">{data.selectedYear} 年分 貸借対照表</Card.Title>
				</Card.Header>
				<Card.Content>
					<BalanceSheetTable report={data.balanceSheet} />
				</Card.Content>
			</Card.Root>
		</Tabs.Content>
		<Tabs.Content value="gl">
			<Card.Root>
				<Card.Header class="flex flex-row flex-wrap items-center justify-between gap-4">
					<Card.Title class="font-serif text-lg font-semibold">{data.selectedYear} 年分 総勘定元帳</Card.Title>
					<Select.Root
						type="single"
						value={account}
						items={data.accounts.map((item) => ({
							value: item.code,
							label: formatAccountLabel(item)
						}))}
						onValueChange={changeAccount}
					>
						<Select.Trigger class="w-60" aria-label="勘定科目">
							<Select.Value placeholder="勘定科目を選択" />
						</Select.Trigger>
						<Select.Content>
							<Select.Group>
								{#each data.accounts as item (item.code)}
									<Select.Item value={item.code} label={formatAccountLabel(item)} />
								{/each}
							</Select.Group>
						</Select.Content>
					</Select.Root>
				</Card.Header>
				<Card.Content>
					{#if data.generalLedger === null}
						<Empty>
							<EmptyHeader>
								<EmptyTitle>勘定科目を選択</EmptyTitle>
								<EmptyDescription>上の選択欄から科目を選ぶと元帳の明細を表示します。</EmptyDescription>
							</EmptyHeader>
						</Empty>
					{:else}
						<GeneralLedgerTable report={data.generalLedger} />
					{/if}
				</Card.Content>
			</Card.Root>
		</Tabs.Content>
		<Tabs.Content value="book">
			<Card.Root>
				<Card.Header>
					<Card.Title class="font-serif text-lg font-semibold">{data.selectedYear} 年分 仕訳帳</Card.Title>
				</Card.Header>
				<Card.Content>
					<JournalBookTable report={data.journalBook} accounts={data.accounts} />
				</Card.Content>
			</Card.Root>
		</Tabs.Content>
	</Tabs.Root>
{/if}
