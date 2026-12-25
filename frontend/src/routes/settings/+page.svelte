<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { toast } from 'svelte-sonner';
	import PageHeader from '#lib/components/page-header.svelte';
	import * as Card from '#lib/components/ui/card';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Separator } from '#lib/components/ui/separator';
	import { errorMessage } from '#lib/api/errors';
	import { createApiKey, getServerInfo, listApiKeys, revokeApiKey } from '#lib/api/keys';
	import { getHealth } from '#lib/api/ledger';
	import type { ApiKeyInfo, ServerInfo } from '#lib/api/types';
	import { clearToken, getToken } from '#lib/auth';

	let hasToken = $state(false);
	let health = $state('確認中…');
	let info = $state<ServerInfo | null>(null);
	let keys = $state<ApiKeyInfo[]>([]);
	let keysLoading = $state(true);
	let keysError = $state<string | null>(null);
	let keyName = $state('');
	let issuing = $state(false);
	let issuedKey = $state<string | null>(null);
	let revokingId = $state<number | null>(null);
	let origin = $state('');

	const mcpConfig = $derived(
		JSON.stringify(
			{
				mcpServers: {
					choai: {
						url: `${origin}/mcp`,
						headers: { Authorization: 'Bearer <APIキー>' }
					}
				}
			},
			null,
			2
		)
	);

	onMount(() => {
		hasToken = getToken() !== null;
		origin = window.location.origin;
		void loadHealth();
		void loadInfo();
		void loadKeys();
	});

	async function loadHealth(): Promise<void> {
		try {
			const value = await getHealth();
			health = `接続済み（${value.status}）`;
		} catch (cause) {
			health = `接続できません: ${errorMessage(cause)}`;
		}
	}

	async function loadInfo(): Promise<void> {
		try {
			info = await getServerInfo();
		} catch {
			info = null;
		}
	}

	async function loadKeys(): Promise<void> {
		keysLoading = true;
		try {
			keys = await listApiKeys();
			keysError = null;
		} catch (cause) {
			keysError = errorMessage(cause);
		} finally {
			keysLoading = false;
		}
	}

	function isCurrentKey(key: ApiKeyInfo): boolean {
		const token = getToken();
		return token !== null && key.revoked_at === null && token.startsWith(key.key_prefix);
	}

	function formatTimestamp(value: string): string {
		const date = new Date(value);
		if (Number.isNaN(date.getTime())) return value;
		return date.toLocaleString('ja-JP', { dateStyle: 'medium', timeStyle: 'short' });
	}

	function forgetToken(): void {
		clearToken();
		toast.success('トークンを削除しました');
		void goto('/setup');
	}

	async function issueKey(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (issuing) return;
		issuing = true;
		issuedKey = null;
		keysError = null;
		try {
			const created = await createApiKey(keyName);
			issuedKey = created.plaintext_key;
			keyName = '';
			toast.success('APIキーを発行しました');
			await loadKeys();
		} catch (cause) {
			keysError = errorMessage(cause);
		} finally {
			issuing = false;
		}
	}

	async function revokeKey(key: ApiKeyInfo): Promise<void> {
		if (revokingId !== null) return;
		revokingId = key.id;
		keysError = null;
		try {
			await revokeApiKey(key.id);
			toast.success('APIキーを失効しました');
			await loadKeys();
		} catch (cause) {
			keysError = errorMessage(cause);
			toast.error(errorMessage(cause));
		} finally {
			revokingId = null;
		}
	}

	function copyIssuedKey(): void {
		if (issuedKey !== null) void copyText(issuedKey);
	}

	async function copyText(value: string): Promise<void> {
		try {
			await navigator.clipboard.writeText(value);
			toast.success('コピーしました');
		} catch {
			toast.error('コピーできませんでした');
		}
	}
</script>

<PageHeader title="設定" description="接続・APIキー・MCPの状態を管理します" />

<div class="flex max-w-3xl flex-col gap-4">
	<Card.Root>
		<Card.Header>
			<Card.Title>接続</Card.Title>
			<Card.Description>APIはこのページと同じオリジンの/v1です。</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-4">
			<div class="flex items-center justify-between gap-4">
				<span class="text-sm font-medium">APIベースURL</span>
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

	<Card.Root>
		<Card.Header>
			<Card.Title>APIキー</Card.Title>
			<Card.Description>
				APIやMCPから接続するためのキーです。発行時に一度だけ全文を表示し、サーバーにはハッシュだけを保存します。
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-4">
			<form class="flex flex-col gap-2 sm:flex-row" onsubmit={issueKey}>
				<Input
					id="api-key-name"
					bind:value={keyName}
					placeholder="キーの名前（例: MCPクライアント）"
					maxlength={120}
					aria-label="APIキーの名前"
				/>
				<Button type="submit" disabled={issuing || keyName.trim() === ''}>
					{issuing ? '発行中…' : '発行'}
				</Button>
			</form>

			{#if issuedKey !== null}
				<div class="border-seal/60 bg-muted/40 flex flex-col gap-2 rounded-md border-s-2 px-3 py-2">
					<p class="text-muted-foreground text-xs">
						このキーは再表示できません。安全な場所に保存してください。
					</p>
					<div class="flex items-center gap-2">
						<code class="min-w-0 flex-1 font-mono text-xs break-all">{issuedKey}</code>
						<Button type="button" variant="outline" size="sm" onclick={copyIssuedKey}>
							コピー
						</Button>
					</div>
				</div>
			{/if}

			{#if keysError !== null}
				<p class="text-destructive text-sm">{keysError}</p>
			{/if}

			{#if keysLoading}
				<p class="text-muted-foreground text-sm">読み込み中…</p>
			{:else if keys.length === 0}
				<p class="text-muted-foreground text-sm">APIキーはまだありません。</p>
			{:else}
				<ul class="divide-border divide-y rounded-md border">
					{#each keys as key (key.id)}
						<li class="flex flex-wrap items-center justify-between gap-3 px-3 py-2">
							<div class="flex min-w-0 flex-col">
								<span class="truncate text-sm font-medium">{key.name}</span>
								<span class="text-muted-foreground font-mono text-xs">
									{key.key_prefix}…・作成{formatTimestamp(key.created_at)}
									{#if key.last_used_at !== null}
										・最終使用{formatTimestamp(key.last_used_at)}
									{/if}
								</span>
							</div>
							{#if key.revoked_at !== null}
								<span class="text-muted-foreground text-xs">失効済み</span>
							{:else if isCurrentKey(key)}
								<span class="inline-flex items-center gap-1.5 text-xs">
									<span class="bg-seal size-1.5 rounded-full"></span>
									使用中
								</span>
							{:else}
								<div class="flex items-center gap-2">
									<span class="text-muted-foreground text-xs">有効</span>
									<Button
										type="button"
										variant="ghost"
										size="sm"
										class="text-muted-foreground hover:text-foreground"
										disabled={revokingId === key.id}
										onclick={() => void revokeKey(key)}
									>
										失効
									</Button>
								</div>
							{/if}
						</li>
					{/each}
				</ul>
			{/if}
		</Card.Content>
	</Card.Root>

	<Card.Root>
		<Card.Header>
			<Card.Title>MCP</Card.Title>
			<Card.Description>
				MCPクライアントからHTTPで接続する設定です。認証にはAPIキーまたはトークンを使います。
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-3">
			{#if info === null}
				<p class="text-muted-foreground text-sm">MCPの状態を確認できません。</p>
			{:else if !info.mcp_http}
				<p class="text-muted-foreground text-sm">
					MCPのHTTPエンドポイントは無効です。サーバーを--mcp-http付きで起動すると/mcpで公開します。
				</p>
			{:else}
				<div class="flex flex-wrap items-center justify-between gap-2">
					<span class="text-sm font-medium">エンドポイント</span>
					<code class="bg-muted rounded px-2 py-0.5 font-mono text-xs">{origin}/mcp</code>
				</div>
				<Separator />
				<div class="flex flex-col gap-2">
					<div class="flex items-center justify-between gap-2">
						<span class="text-muted-foreground text-xs">MCPクライアント設定例</span>
						<Button
							type="button"
							variant="outline"
							size="sm"
							onclick={() => void copyText(mcpConfig)}
						>
							コピー
						</Button>
					</div>
					<pre
						class="bg-muted overflow-x-auto rounded-md border p-3 font-mono text-xs leading-relaxed">{mcpConfig}</pre>
				</div>
			{/if}
		</Card.Content>
	</Card.Root>
</div>
