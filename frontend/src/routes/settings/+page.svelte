<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Card from '#lib/components/ui/card';
	import { Button } from '#lib/components/ui/button';
	import { Separator } from '#lib/components/ui/separator';
	import { errorMessage } from '#lib/api/errors';
	import { getHealth } from '#lib/api/ledger';
	import { clearToken, getToken } from '#lib/auth';

	let hasToken = $state(false);
	let health = $state('確認中…');

	onMount(() => {
		hasToken = getToken() !== null;
		void getHealth()
			.then((value) => {
				health = `接続済み（${value.status}）`;
			})
			.catch((cause: unknown) => {
				health = `接続できません: ${errorMessage(cause)}`;
			});
	});

	function forgetToken(): void {
		clearToken();
		toast.success('トークンを削除しました');
		void goto('/setup');
	}
</script>

<PageHeader title="設定" description="接続とアクセストークンの状態を確認します" />

<div class="flex max-w-2xl flex-col gap-4">
	<Card.Root>
		<Card.Header>
			<Card.Title>接続</Card.Title>
			<Card.Description>API はこのページと同じオリジンの `/v1` です。</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-4">
			<div class="flex items-center justify-between gap-4">
				<span class="text-sm font-medium">API ベース URL</span>
				<code class="bg-muted rounded px-2 py-0.5 text-sm">/v1</code>
			</div>
			<Separator />
			<div class="flex items-center justify-between gap-4">
				<span class="text-sm font-medium">サーバー</span>
				<span class="text-muted-foreground text-sm">{health}</span>
			</div>
			<Separator />
			<div class="flex items-center justify-between gap-4">
				<span class="text-sm font-medium">アクセストークン</span>
				<span class="inline-flex items-center gap-2 text-sm">
					<span
						class="size-1.5 rounded-full {hasToken ? 'bg-seal' : 'bg-muted-foreground/50'}"
					></span>
					{hasToken ? '保存済み' : '未設定'}
				</span>
			</div>
		</Card.Content>
		<Card.Footer class="flex flex-wrap gap-2">
			<Button onclick={() => void goto('/setup')}>トークンを変更</Button>
			<Button
				variant="ghost"
				class="text-muted-foreground hover:text-foreground"
				onclick={forgetToken}
				disabled={!hasToken}
			>
				トークンを削除
			</Button>
		</Card.Footer>
	</Card.Root>
</div>
