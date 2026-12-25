<script lang="ts">
	import { page } from '$app/state';
	import { Button, buttonVariants } from '#lib/components/ui/button';
</script>

<main class="flex min-h-svh flex-col items-center justify-center gap-4 p-6 text-center">
	<h1 class="text-2xl font-semibold">エラーが発生しました</h1>
	<p class="text-muted-foreground text-sm">{page.error?.message ?? '不明なエラーです'}</p>
	<div class="flex items-center gap-2">
		<Button onclick={() => history.back()}>戻る</Button>
		<a href="/" class={buttonVariants({ variant: 'outline' })}>ダッシュボードへ</a>
	</div>
</main>
