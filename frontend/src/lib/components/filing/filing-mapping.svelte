<script lang="ts">
	import * as Card from '#lib/components/ui/card';
	import * as Table from '#lib/components/ui/table';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import Amount from '#lib/components/reports/amount.svelte';
	import TaxResultEvidence from '#lib/components/tax/tax-result-evidence.svelte';
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import type { FilingField, FilingForm, FilingMapping } from '#lib/api/types';

	let { mapping }: { mapping: FilingMapping } = $props();

	function printSummary(): void {
		document.body.classList.add('printing-filing');
		const cleanup = () => {
			document.body.classList.remove('printing-filing');
		};
		window.addEventListener('afterprint', cleanup, { once: true });
		window.print();
		// afterprint が発火しない環境向けのフォールバック
		window.setTimeout(cleanup, 1000);
	}

	const FORM_ORDER: readonly { key: FilingForm; title: string }[] = [
		{ key: 'first', title: '第一表' },
		{ key: 'third', title: '第三表' },
		{ key: 'listed_loss_supplementary', title: '付表（上場株式等）' }
	];

	const sections = $derived.by(() => {
		const groups: { key: FilingForm; title: string; fields: FilingField[] }[] = [];
		for (const form of FORM_ORDER) {
			const fields = mapping.fields.filter((field) => field.form === form.key);
			if (fields.length > 0) {
				groups.push({ key: form.key, title: form.title, fields });
			}
		}
		return groups;
	});
</script>

<Card.Root class="filing-print-area min-w-0">
	<Card.Header class="flex flex-row flex-wrap items-start justify-between gap-4">
		<div class="flex flex-col gap-1">
			<Card.Title class="font-serif text-lg font-semibold">
				{mapping.tax_year} 年分 申告書の欄の割り当て
			</Card.Title>
			<Card.Description>
				確定申告書等作成コーナー・e-Tax への転記用サマリー（公式提出様式ではありません・入力/結果は保存していません）
			</Card.Description>
		</div>
		<Button type="button" variant="outline" size="sm" class="print:hidden" onclick={printSummary}>
			<PrinterIcon data-icon="inline-start" />
			印刷 / PDF で保存
		</Button>
	</Card.Header>
	<Card.Content class="flex flex-col gap-6">
		{#if mapping.requires_supplementary}
			<Alert>
				<AlertDescription>付表の提出が必要です</AlertDescription>
			</Alert>
		{/if}

		{#each sections as section (section.key)}
			<div class="flex flex-col gap-2">
				<h3 class="text-sm font-medium">{section.title}</h3>
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>項目名</Table.Head>
							<Table.Head>欄キー</Table.Head>
							<Table.Head class="text-right">金額（円）</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each section.fields as field (`${field.form}-${field.field}`)}
							<Table.Row>
								<Table.Cell>{field.label}</Table.Cell>
								<Table.Cell class="text-muted-foreground font-mono text-xs whitespace-nowrap">
									{field.field}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									<Amount value={field.amount} />
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		{/each}

		{#if mapping.attachments.length > 0}
			<div class="flex flex-col gap-2">
				<h3 class="text-sm font-medium">添付・保存の案内</h3>
				<ul class="text-muted-foreground flex list-disc flex-col gap-1 pl-5 text-sm">
					{#each mapping.attachments as item (item)}
						<li>{item}</li>
					{/each}
				</ul>
			</div>
		{/if}

		<TaxResultEvidence
			sources={mapping.sources}
			assumptions={mapping.notes}
			disclaimer={mapping.disclaimer}
		/>
	</Card.Content>
</Card.Root>
