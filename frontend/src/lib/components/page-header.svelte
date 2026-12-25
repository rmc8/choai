<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		title,
		description,
		actions
	}: { title: string; description?: string; actions?: Snippet } = $props();
</script>

<div class="mb-8 flex flex-wrap items-end justify-between gap-4">
	<div class="flex flex-col gap-1.5">
		<h1 class="font-serif text-[28px] leading-[1.2] font-semibold tracking-normal">{title}</h1>
		{#if description}
			<p class="text-muted-foreground text-sm">{description}</p>
		{/if}
	</div>
	{#if actions}
		<div class="flex items-center gap-2">{@render actions()}</div>
	{/if}
</div>
