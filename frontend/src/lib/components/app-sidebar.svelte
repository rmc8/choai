<script lang="ts">
	import { page } from '$app/state';
	import * as Sidebar from '#lib/components/ui/sidebar';
	import LayoutDashboardIcon from '@lucide/svelte/icons/layout-dashboard';
	import CalendarIcon from '@lucide/svelte/icons/calendar';
	import BookOpenIcon from '@lucide/svelte/icons/book-open';
	import ListTreeIcon from '@lucide/svelte/icons/list-tree';
	import LandmarkIcon from '@lucide/svelte/icons/landmark';
	import ChartColumnIcon from '@lucide/svelte/icons/chart-column';
	import ChartLineIcon from '@lucide/svelte/icons/chart-line';
	import ArrowLeftRightIcon from '@lucide/svelte/icons/arrow-left-right';
	import CalculatorIcon from '@lucide/svelte/icons/calculator';
	import DatabaseIcon from '@lucide/svelte/icons/database';
	import SettingsIcon from '@lucide/svelte/icons/settings';

	const pathname = $derived(page.url.pathname);

	function isActive(url: string): boolean {
		if (url === '/') return pathname === '/';
		return pathname === url || pathname.startsWith(`${url}/`);
	}
</script>

<Sidebar.Root collapsible="icon">
	<Sidebar.Header class="px-4 pt-4 pb-2 group-data-[collapsible=icon]:items-center group-data-[collapsible=icon]:px-2">
		<a href="/" class="flex items-center gap-3">
			<img src="/icon.svg" alt="" class="size-9 shrink-0" />
			<span class="flex flex-col leading-tight group-data-[collapsible=icon]:hidden">
				<span class="font-serif text-[17px] font-semibold tracking-wide">choai</span>
				<span class="text-muted-foreground text-xs">確定申告サポート</span>
			</span>
		</a>
	</Sidebar.Header>
	<Sidebar.Content>
		<Sidebar.Group class="mt-2">
			<Sidebar.GroupLabel class="text-muted-foreground h-8 px-2 text-xs font-normal">帳簿</Sidebar.GroupLabel>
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
						<Sidebar.MenuButton isActive={isActive('/assets')} tooltipContent="固定資産">
							{#snippet child({ props })}
								<a href="/assets" {...props}>
									<LandmarkIcon />
									<span>固定資産</span>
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
	<Sidebar.Group>
		<Sidebar.GroupLabel class="text-muted-foreground h-8 px-2 text-xs font-normal">証券</Sidebar.GroupLabel>
		<Sidebar.GroupContent>
			<Sidebar.Menu>
				<Sidebar.MenuItem>
					<Sidebar.MenuButton isActive={isActive('/securities')} tooltipContent="証券台帳">
						{#snippet child({ props })}
							<a href="/securities" {...props}>
								<ChartLineIcon />
								<span>証券台帳</span>
							</a>
						{/snippet}
					</Sidebar.MenuButton>
				</Sidebar.MenuItem>
				<Sidebar.MenuItem>
					<Sidebar.MenuButton isActive={isActive('/fx')} tooltipContent="為替レート">
						{#snippet child({ props })}
							<a href="/fx" {...props}>
								<ArrowLeftRightIcon />
								<span>為替レート</span>
							</a>
						{/snippet}
					</Sidebar.MenuButton>
				</Sidebar.MenuItem>
			</Sidebar.Menu>
		</Sidebar.GroupContent>
	</Sidebar.Group>
	<Sidebar.Group>
		<Sidebar.GroupLabel class="text-muted-foreground h-8 px-2 text-xs font-normal">税額</Sidebar.GroupLabel>
		<Sidebar.GroupContent>
			<Sidebar.Menu>
				<Sidebar.MenuItem>
					<Sidebar.MenuButton isActive={isActive('/tax')} tooltipContent="税額計算">
						{#snippet child({ props })}
							<a href="/tax" {...props}>
								<CalculatorIcon />
								<span>税額計算</span>
							</a>
						{/snippet}
					</Sidebar.MenuButton>
				</Sidebar.MenuItem>
			</Sidebar.Menu>
		</Sidebar.GroupContent>
	</Sidebar.Group>
	<Sidebar.Group>
		<Sidebar.GroupLabel class="text-muted-foreground h-8 px-2 text-xs font-normal">データ</Sidebar.GroupLabel>
		<Sidebar.GroupContent>
			<Sidebar.Menu>
				<Sidebar.MenuItem>
					<Sidebar.MenuButton isActive={isActive('/data')} tooltipContent="データ管理">
						{#snippet child({ props })}
							<a href="/data" {...props}>
								<DatabaseIcon />
								<span>データ管理</span>
							</a>
						{/snippet}
					</Sidebar.MenuButton>
				</Sidebar.MenuItem>
			</Sidebar.Menu>
		</Sidebar.GroupContent>
	</Sidebar.Group>
	<Sidebar.Group class="mt-auto border-t border-sidebar-border pt-2">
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
