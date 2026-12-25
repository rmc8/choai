<script lang="ts">
	import * as Table from '#lib/components/ui/table';
	import Amount from '#lib/components/reports/amount.svelte';

	let {
		title,
		rows,
		total = null
	}: {
		title: string;
		rows: { label: string; value: number }[];
		total?: { label: string; value: number } | null;
	} = $props();
</script>

<div class="flex flex-col gap-2">
	<h3 class="text-sm font-medium">{title}</h3>
	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>項目</Table.Head>
				<Table.Head class="text-right">金額（円）</Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each rows as row (row.label)}
				<Table.Row>
					<Table.Cell>{row.label}</Table.Cell>
					<Table.Cell class="text-right tabular-nums"><Amount value={row.value} /></Table.Cell>
				</Table.Row>
			{/each}
		</Table.Body>
		{#if total !== null}
			<Table.Footer class="border-t-foreground/20">
				<Table.Row>
					<Table.Cell class="font-medium">{total.label}</Table.Cell>
					<Table.Cell class="text-right font-medium tabular-nums">
						<Amount value={total.value} />
					</Table.Cell>
				</Table.Row>
			</Table.Footer>
		{/if}
	</Table.Root>
</div>
