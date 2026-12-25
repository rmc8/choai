<script lang="ts">
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Card from '#lib/components/ui/card';
	import * as Table from '#lib/components/ui/table';
	import { buttonVariants } from '#lib/components/ui/button';
	import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '#lib/components/ui/empty';

	let { data } = $props();

	const years = $derived([...data.years].sort((left, right) => right.year - left.year));
	const latestYear = $derived(years[0]?.year ?? null);
	const issues = $derived(data.verify.issues);
</script>

<PageHeader title="ダッシュボード" />

<div class="flex flex-col gap-6">
	<Card.Root>
		<Card.Content class="flex-row items-center justify-between gap-6">
			<div class="flex min-w-0 flex-col gap-1.5">
				{#if issues.length === 0}
					<p class="font-serif text-lg font-semibold">帳簿は整っています</p>
					<p class="text-muted-foreground text-sm">
						帳簿・監査ログ・証券台帳の整合性チェックで不整合は見つかりませんでした
					</p>
				{:else}
					<p class="text-destructive font-serif text-lg font-semibold">整合性チェックで不整合があります</p>
					<ul class="text-muted-foreground list-disc pl-4 text-sm">
						{#each issues.slice(0, 10) as issue (issue.code + issue.subject)}
							<li>{issue.message}（{issue.subject}）</li>
						{/each}
					</ul>
					{#if issues.length > 10}
						<p class="text-muted-foreground text-sm">ほか {issues.length - 10} 件</p>
					{/if}
				{/if}
			</div>
			{#if issues.length === 0}
				<div class="seal seal-lg -rotate-3" role="img" aria-label="整合性チェック済み">済</div>
			{:else}
				<div class="seal seal-lg seal-alert" role="img" aria-label="要確認">要</div>
			{/if}
		</Card.Content>
	</Card.Root>

	<div class="grid items-start gap-6 lg:grid-cols-3">
		<Card.Root class="lg:col-span-2">
			<Card.Header>
				<Card.Title>会計年度</Card.Title>
				<Card.Description>年ごとの状態と仕訳への入口</Card.Description>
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
												仕訳
											</a>
											<a
												href="/reports?year={fiscalYear.year}"
												class={buttonVariants({
													variant: 'ghost',
													size: 'sm',
													class: 'text-muted-foreground hover:text-foreground'
												})}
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
				<Card.Title>よく使う操作</Card.Title>
				{#if latestYear !== null}
					<Card.Description>{latestYear} 年分</Card.Description>
				{/if}
			</Card.Header>
			<Card.Content class="gap-2">
				{#if latestYear !== null}
					<a href="/journals/new?year={latestYear}" class={buttonVariants({ class: 'w-full' })}>
						仕訳を登録
					</a>
					<a
						href="/reports?year={latestYear}"
						class={buttonVariants({ variant: 'outline', class: 'w-full bg-card' })}
					>
						決算書を見る
					</a>
				{:else}
					<p class="text-muted-foreground text-sm">会計年度を作成すると操作できます。</p>
				{/if}
			</Card.Content>
		</Card.Root>
	</div>
</div>
