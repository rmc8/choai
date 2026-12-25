<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { toast } from 'svelte-sonner';
	import AppSidebar from '#lib/components/app-sidebar.svelte';
	import * as Sidebar from '#lib/components/ui/sidebar';
	import { Toaster } from '#lib/components/ui/sonner';
	import { getToken, initDesktopToken, onUnauthorized } from '#lib/auth';

	let { children } = $props();

	const isSetup = $derived(page.url.pathname === '/setup');

	onMount(() => {
		initDesktopToken();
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
		<Sidebar.Inset class="min-w-0">
			<header class="flex h-14 shrink-0 items-center gap-2 border-b px-4 md:px-6">
				<Sidebar.Trigger />
			</header>
			<div class="mx-auto w-full max-w-[1440px] min-w-0 flex-1 px-4 py-6 md:px-8 md:py-8">
				{@render children()}
			</div>
		</Sidebar.Inset>
	</Sidebar.Provider>
{/if}

<Toaster />
