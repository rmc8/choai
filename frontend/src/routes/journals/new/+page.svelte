<script lang="ts">
	import { goto } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import PageHeader from '#lib/components/page-header.svelte';
	import JournalForm from '#lib/components/journal-form.svelte';
	import * as Card from '#lib/components/ui/card';
	import { buttonVariants } from '#lib/components/ui/button';
	import { createJournal } from '#lib/api/ledger';
	import type { JournalInput } from '#lib/api/types';
	import { defaultLine, type JournalDraft } from '#lib/journal';

	let { data } = $props();

	const initial: JournalDraft = $derived({
		date: data.year === null ? '' : `${data.year}-01-01`,
		description: '',
		counterparty: '',
		source: 'manual',
		lines: [defaultLine('debit'), defaultLine('credit')]
	});

	async function submit(input: JournalInput, _reason: string): Promise<void> {
		const created = await createJournal(input);
		toast.success(`仕訳 #${created.id} を登録しました`);
		await goto(`/journals?year=${created.fiscal_year}`);
	}
</script>

<PageHeader title="仕訳を登録" description="複合仕訳を入力します。貸借一致などの検証は保存時にサーバーが行います。">
	{#snippet actions()}
		<a
			href="/journals{data.year === null ? '' : `?year=${data.year}`}"
			class={buttonVariants({ variant: 'outline' })}
		>
			一覧へ戻る
		</a>
	{/snippet}
</PageHeader>

<Card.Root>
	<Card.Content>
		<JournalForm accounts={data.accounts} {initial} submitLabel="登録" onSubmit={submit} />
	</Card.Content>
</Card.Root>
