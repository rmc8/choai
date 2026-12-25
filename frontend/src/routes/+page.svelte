<script lang="ts">
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Card from '#lib/components/ui/card';
	import * as Table from '#lib/components/ui/table';
	import { Alert, AlertDescription, AlertTitle } from '#lib/components/ui/alert';
	import { Badge } from '#lib/components/ui/badge';
	import { buttonVariants } from '#lib/components/ui/button';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';
	import { Separator } from '#lib/components/ui/separator';
	import LayoutDashboardIcon from '@lucide/svelte/icons/layout-dashboard';
	import BookOpenIcon from '@lucide/svelte/icons/book-open';
	import ChartColumnIcon from '@lucide/svelte/icons/chart-column';
	import SettingsIcon from '@lucide/svelte/icons/settings';

	let { data } = $props();

	const years = $derived([...data.years].sort((left, right) => right.year - left.year));
	const latestYear = $derived(years[0]?.year ?? null);
</script>

<PageHeader title="ダッシュボード" description="帳簿の状態と主要画面への入口" />

<div class="flex flex-col gap-4">
	{#if data.verify.issues.length === 0}
		<Alert>
			<AlertTitle>整合性チェック: 問題ありません</AlertTitle>
			<AlertDescription>帳簿・監査ログ・証券台帳の検査で不整合は見つかりませんでした。</AlertDescription>
		</Alert>
	{:else}
		<Alert variant="destructive">
			<AlertTitle>整合性チェック: {data.verify.issues.length} 件の不整合</AlertTitle>
			<AlertDescription>
				<ul class="list-disc pl-4">
					{#each data.verify.issues.slice(0, 10) as issue (issue.code + issue.subject)}
						<li>{issue.message}（{issue.subject}）</li>
					{/each}
				</ul>
				{#if data.verify.issues.length > 10}
					<p class="mt-1">ほか {data.verify.issues.length - 10} 件</p>
				{/if}
			</AlertDescription>
		</Alert>
	{/if}

	<div class="grid gap-4 lg:grid-cols-3">
		<Card.Root class="lg:col-span-2">
			<Card.Header>
				<Card.Title>会計年度</Card.Title>
				<Card.Description>年ごとの状態と仕訳への入口です。</Card.Description>
			</Card.Header>
			<Card.Content>
				{#if years.length === 0}
					<Empty>
						<EmptyHeader>
							<EmptyTitle>会計年度がありません</EmptyTitle>
							<EmptyDescription>最初に申告対象の年分を作成してください。</EmptyDescription>
						</EmptyHeader>
						<a href="/fiscal-years" class={buttonVariants()}>会計年度を作成</a>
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
							{#each years as fiscalYear (fiscalYear.year)}
								<Table.Row>
									<Table.Cell class="font-medium">{fiscalYear.year} 年分</Table.Cell>
									<Table.Cell>
										{#if fiscalYear.status === 'open'}
											<Badge>進行中</Badge>
										{:else}
											<Badge variant="secondary">締め済み</Badge>
										{/if}
									</Table.Cell>
									<Table.Cell>
										<div class="flex justify-end gap-2">
											<a
												href="/journals?year={fiscalYear.year}"
												class={buttonVariants({ variant: 'outline', size: 'sm' })}
											>
												仕訳
											</a>
											<a
												href="/reports?year={fiscalYear.year}"
												class={buttonVariants({ variant: 'outline', size: 'sm' })}
											>
												決算書
											</a>
										</div>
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
				<Card.Title>ショートカット</Card.Title>
				<Card.Description>よく使う画面へ移動します。</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-col gap-2">
				{#if latestYear !== null}
					<a
						href="/journals/new?year={latestYear}"
						class={buttonVariants({ class: 'w-full justify-start' })}
					>
						<BookOpenIcon data-icon="inline-start" />
						仕訳を登録
					</a>
					<a
						href="/reports?year={latestYear}"
						class={buttonVariants({ variant: 'outline', class: 'w-full justify-start' })}
					>
						<ChartColumnIcon data-icon="inline-start" />
						決算書を見る
					</a>
				{/if}
				<a href="/journals" class={buttonVariants({ variant: 'outline', class: 'w-full justify-start' })}>
					<LayoutDashboardIcon data-icon="inline-start" />
					仕訳一覧
				</a>
				<a href="/accounts" class={buttonVariants({ variant: 'outline', class: 'w-full justify-start' })}>
					<LayoutDashboardIcon data-icon="inline-start" />
					勘定科目
				</a>
				<Separator />
				<a href="/settings" class={buttonVariants({ variant: 'ghost', class: 'w-full justify-start' })}>
					<SettingsIcon data-icon="inline-start" />
					接続設定
				</a>
			</Card.Content>
		</Card.Root>
	</div>
</div>
