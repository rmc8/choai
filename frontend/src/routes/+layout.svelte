<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { toast } from 'svelte-sonner';
	import AppSidebar from '#lib/components/app-sidebar.svelte';
	import * as Sidebar from '#lib/components/ui/sidebar';
	import { Toaster } from '#lib/components/ui/sonner';
	import { getToken, onUnauthorized } from '#lib/auth';

	let { children } = $props();

	const isSetup = $derived(page.url.pathname === '/setup');

	onMount(() => {
		if (page.url.pathname !== '/setup' && getToken() === null) {
			toast.error('認証が無効になりました。トークンを再入力してください');
			void goto('/setup');
		}
		return onUnauthorized(() => {
			toast.error('認証が無効になりました。トークンを再入力してください');
			void goto('/setup');
		});
	});
</script>

{#if isSetup}
	<main class="bg-background text-foreground flex min-h-svh items-center justify-center p-6">
		{@render children()}
	</main>
{:else}
	<Sidebar.Provider>
		<AppSidebar />
		<Sidebar.Inset>
			<header class="flex h-12 items-center gap-2 border-b px-4">
				<Sidebar.Trigger />
				<span class="text-muted-foreground text-sm font-medium">choai</span>
			</header>
			<main class="flex-1 p-4 md:p-6">
				{@render children()}
			</main>
		</Sidebar.Inset>
	</Sidebar.Provider>
{/if}

<Toaster />
