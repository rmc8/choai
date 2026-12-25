<script lang="ts">
	import { formatYen } from '#lib/format';

	let { value }: { value: number } = $props();
</script>

<span class={value === 0 ? 'text-muted-foreground' : undefined}>{formatYen(value)}</span>
