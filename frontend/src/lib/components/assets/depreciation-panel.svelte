<script lang="ts">
	import { goto, invalidateAll } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import * as Card from '#lib/components/ui/card';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import * as Table from '#lib/components/ui/table';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Spinner } from '#lib/components/ui/spinner';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import Amount from '#lib/components/reports/amount.svelte';
	import { postDepreciation } from '#lib/api/assets';
	import { errorMessage } from '#lib/api/errors';
	import type {
		DepreciationPost,
		DepreciationPostSummary,
		FiscalYear,
		FixedAsset
	} from '#lib/api/types';
	import { formatYen } from '#lib/format';

	let {
		fiscalYears,
		selectedYear,
		assets,
		posts
	}: {
		fiscalYears: FiscalYear[];
		selectedYear: number | null;
		assets: FixedAsset[];
		posts: DepreciationPost[];
	} = $props();

	let pending = $state(false);
	let error = $state<string | null>(null);
	let summary = $state<DepreciationPostSummary | null>(null);

	const yearItems = $derived(
		fiscalYears.map((fy) => ({
			value: String(fy.year),
			label: `${fy.year} 年度（${fy.status === 'open' ? '入力可' : '締め切り済み'}）`
		}))
	);

	const assetNameById = $derived(new Map(assets.map((asset) => [asset.id, asset.name])));

	function changeYear(value: string): void {
		summary = null;
		error = null;
		void goto(`/assets?tab=depreciation&year=${value}`, { replaceState: true });
	}

	async function runPost(): Promise<void> {
		if (pending || selectedYear === null) return;
		pending = true;
		error = null;
		try {
			const result = await postDepreciation(selectedYear);
			summary = result;
			toast.success(
				`記帳 ${result.posted.length} 件・スキップ ${result.skipped} 件（合計 ${formatYen(result.total_depreciation)} 円）`
			);
			await invalidateAll();
		} catch (cause) {
			error = errorMessage(cause);
		} finally {
			pending = false;
		}
	}
</script>

<div class="flex flex-col gap-6">
	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">減価償却費の記帳</Card.Title>
			<Card.Description>
				指定年度の未記帳の減価償却費を資産ごとに仕訳化します（再実行時は既記帳分をスキップ）。
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-4">
			{#if fiscalYears.length === 0 || selectedYear === null}
				<p class="text-muted-foreground text-sm">
					会計年度が登録されていません。先に会計年度を作成してください。
				</p>
			{:else}
				<div class="flex flex-wrap items-end gap-4">
					<Field.Field class="w-60">
						<Field.FieldLabel for="depreciation-year">対象年度</Field.FieldLabel>
						<Select.Root
							type="single"
							value={String(selectedYear)}
							items={yearItems}
							onValueChange={changeYear}
						>
							<Select.Trigger id="depreciation-year" class="w-full">
								<Select.Value placeholder="年度を選択" />
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									{#each yearItems as item (item.value)}
										<Select.Item value={item.value} label={item.label} />
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Button type="button" disabled={pending} onclick={() => void runPost()}>
						{#if pending}
							<Spinner data-icon="inline-start" />
						{/if}
						減価償却費を記帳
					</Button>
				</div>
			{/if}

			{#if error !== null}
				<Alert variant="destructive">
					<AlertDescription>{error}</AlertDescription>
				</Alert>
			{/if}

			{#if summary !== null}
				<dl class="grid grid-cols-3 gap-x-6 gap-y-3 border-t pt-4">
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">新規記帳</dt>
						<dd class="text-sm tabular-nums">{summary.posted.length} 件</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">スキップ</dt>
						<dd class="text-sm tabular-nums">{summary.skipped} 件</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">合計償却費</dt>
						<dd class="text-sm tabular-nums">{formatYen(summary.total_depreciation)} 円</dd>
					</div>
				</dl>
			{/if}
		</Card.Content>
	</Card.Root>

	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">
				{selectedYear === null ? '記帳済み償却費' : `${selectedYear} 年度 記帳済み償却費`}
			</Card.Title>
			<Card.Description>仕訳として記帳済みの減価償却費一覧</Card.Description>
		</Card.Header>
		<Card.Content>
			{#if posts.length === 0}
				<Empty>
					<EmptyHeader>
						<EmptyTitle>記帳済みの償却費はありません</EmptyTitle>
						<EmptyDescription>「減価償却費を記帳」を実行するとここに表示されます。</EmptyDescription>
					</EmptyHeader>
				</Empty>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head class="text-right">資産 ID</Table.Head>
							<Table.Head>資産名</Table.Head>
							<Table.Head class="text-right">期首帳簿価額</Table.Head>
							<Table.Head class="text-right">償却費</Table.Head>
							<Table.Head class="text-right">期末帳簿価額</Table.Head>
							<Table.Head class="text-right">月数</Table.Head>
							<Table.Head class="text-right">仕訳</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each posts as post (`${post.entry.asset_id}-${post.entry.fiscal_year}`)}
							<Table.Row>
								<Table.Cell class="text-right font-mono text-xs tabular-nums">
									{post.entry.asset_id}
								</Table.Cell>
								<Table.Cell>{assetNameById.get(post.entry.asset_id) ?? '—'}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									<Amount value={post.entry.opening_book_value} />
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									<Amount value={post.entry.depreciation} />
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									<Amount value={post.entry.closing_book_value} />
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{post.entry.months_used}</Table.Cell>
								<Table.Cell class="text-right font-mono text-xs">
									{#if post.journal_id !== null}
										<a href="/journals/{post.journal_id}" class="underline underline-offset-4">
											#{post.journal_id}
										</a>
									{:else}
										—
									{/if}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			{/if}
		</Card.Content>
	</Card.Root>
</div>
