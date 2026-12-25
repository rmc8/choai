<script lang="ts">
	import { page } from '$app/state';
	import * as Sidebar from '#lib/components/ui/sidebar';
	import BookTextIcon from '@lucide/svelte/icons/book-text';
	import LayoutDashboardIcon from '@lucide/svelte/icons/layout-dashboard';
	import CalendarIcon from '@lucide/svelte/icons/calendar';
	import BookOpenIcon from '@lucide/svelte/icons/book-open';
	import ListTreeIcon from '@lucide/svelte/icons/list-tree';
	import ChartColumnIcon from '@lucide/svelte/icons/chart-column';
	import SettingsIcon from '@lucide/svelte/icons/settings';

	const pathname = $derived(page.url.pathname);

	function isActive(url: string): boolean {
		if (url === '/') return pathname === '/';
		return pathname === url || pathname.startsWith(`${url}/`);
	}
</script>

<Sidebar.Root collapsible="icon">
	<Sidebar.Header>
		<Sidebar.Menu>
			<Sidebar.MenuItem>
				<Sidebar.MenuButton size="lg">
					<div
						class="bg-sidebar-primary text-sidebar-primary-foreground flex aspect-square size-8 items-center justify-center rounded-lg"
					>
						<BookTextIcon />
					</div>
					<div class="flex flex-col gap-0.5 leading-none">
						<span class="font-semibold">choai</span>
						<span class="text-muted-foreground text-xs">確定申告サポート</span>
					</div>
				</Sidebar.MenuButton>
			</Sidebar.MenuItem>
		</Sidebar.Menu>
	</Sidebar.Header>
	<Sidebar.Content>
		<Sidebar.Group>
			<Sidebar.GroupLabel>帳簿</Sidebar.GroupLabel>
			<Sidebar.GroupContent>
				<Sidebar.Menu>
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={isActive('/')} tooltipContent="ダッシュボード">
							{#snippet child({ props })}
								<a href="/" {...props}>
									<LayoutDashboardIcon />
									<span>ダッシュボード</span>
								</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={isActive('/fiscal-years')} tooltipContent="会計年度">
							{#snippet child({ props })}
								<a href="/fiscal-years" {...props}>
									<CalendarIcon />
									<span>会計年度</span>
								</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={isActive('/journals')} tooltipContent="仕訳">
							{#snippet child({ props })}
								<a href="/journals" {...props}>
									<BookOpenIcon />
									<span>仕訳</span>
								</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={isActive('/accounts')} tooltipContent="勘定科目">
							{#snippet child({ props })}
								<a href="/accounts" {...props}>
									<ListTreeIcon />
									<span>勘定科目</span>
								</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={isActive('/reports')} tooltipContent="決算書">
							{#snippet child({ props })}
								<a href="/reports" {...props}>
									<ChartColumnIcon />
									<span>決算書</span>
								</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				</Sidebar.Menu>
			</Sidebar.GroupContent>
		</Sidebar.Group>
		<Sidebar.Group class="mt-auto">
			<Sidebar.GroupContent>
				<Sidebar.Menu>
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={isActive('/settings')} tooltipContent="設定">
							{#snippet child({ props })}
								<a href="/settings" {...props}>
									<SettingsIcon />
									<span>設定</span>
								</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				</Sidebar.Menu>
			</Sidebar.GroupContent>
		</Sidebar.Group>
	</Sidebar.Content>
	<Sidebar.Rail />
</Sidebar.Root>
