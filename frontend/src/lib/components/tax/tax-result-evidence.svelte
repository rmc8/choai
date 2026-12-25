<script lang="ts">
	import * as Table from '#lib/components/ui/table';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import type { SourceRef } from '#lib/api/types';

	let {
		sources,
		assumptions,
		disclaimer
	}: {
		sources: SourceRef[];
		assumptions: string[];
		disclaimer: string;
	} = $props();
</script>

<div class="flex flex-col gap-4">
	<h3 class="text-sm font-medium">根拠</h3>
	{#if sources.length > 0}
		<div class="flex flex-col gap-2">
			<h4 class="text-muted-foreground text-xs font-medium">出典</h4>
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>法令</Table.Head>
						<Table.Head>確認日</Table.Head>
						<Table.Head class="text-right">一次情報</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each sources as source (source.law + source.url)}
						<Table.Row>
							<Table.Cell>{source.law}</Table.Cell>
							<Table.Cell class="font-mono text-xs whitespace-nowrap">{source.checked}</Table.Cell>
							<Table.Cell class="text-right">
								<a
									href={source.url}
									target="_blank"
									rel="noopener noreferrer"
									class="underline underline-offset-4"
								>
									開く
								</a>
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
	{/if}
	{#if assumptions.length > 0}
		<div class="flex flex-col gap-2">
			<h4 class="text-muted-foreground text-xs font-medium">前提</h4>
			<ul class="text-muted-foreground flex list-disc flex-col gap-1 pl-5 text-sm">
				{#each assumptions as item (item)}
					<li>{item}</li>
				{/each}
			</ul>
		</div>
	{/if}
	{#if disclaimer !== ''}
		<Alert>
			<AlertDescription>{disclaimer}</AlertDescription>
		</Alert>
	{/if}
</div>
