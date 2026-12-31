<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { ModeWatcher, mode, toggleMode } from 'mode-watcher';
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import {
		CircleArrowUp,
		CircleUser,
		HardDrive,
		House,
		Lock,
		LogOut,
		Moon,
		Network,
		Plus,
		Route,
		Search,
		Server,
		Settings,
		Sun,
		ScrollText,
		TriangleAlert,
		Users,
		WifiOff
	} from '@lucide/svelte';
	import * as Sidebar from '$lib/components/ui/sidebar';
	import { Separator } from '$lib/components/ui/separator';
	import { Button } from '$lib/components/ui/button';
	import { Toaster } from '$lib/components/ui/sonner';
	import Confirm from '$lib/components/confirm.svelte';
	import Empty from '$lib/components/empty.svelte';
	import Page from '$lib/components/page.svelte';
	import NavItem from '$lib/components/nav-item.svelte';
	import CommandPalette from '$lib/components/command-palette.svelte';
	import MapArt from '$lib/components/map-art.svelte';
	import { PHASE_COLOR } from '$lib/components/status';
	import { can, loadSession, logout, session } from '$lib/auth.svelte';
	import { connect, disconnect, live } from '$lib/live.svelte';
	import { bytes } from '$lib/format';
	import { t, type Key } from '$lib/i18n';

	let { children } = $props();
	/** Pages that need a permission, for whoever follows an old link. */
	const NEEDS: Record<string, string> = {
		'/users': 'users.manage',
		'/audit': 'audit.view',
		'/settings': 'settings.manage',
		'/servers/new': 'servers.create'
	};
	let allowed = $derived.by(() => {
		const needed = NEEDS[page.url.pathname.replace(/\/$/, '')];
		return !needed || can(needed);
	});

	let searching = $state(false);
	let path = $derived(page.url.pathname.replace(/(.)\/$/, '$1'));
	let current = $derived(live.servers.find((server) => path === `/servers/${server.id}`));
	const NAMES: Record<string, Key> = {
		'/': 'nav.dashboard',
		'/servers': 'nav.servers',
		'/servers/new': 'nav.new_server',
		'/clusters': 'nav.clusters',
		'/network': 'nav.network',
		'/users': 'nav.users',
		'/audit': 'nav.audit',
		'/settings': 'nav.settings',
		'/account': 'account.title'
	};
	let where = $derived(NAMES[path] ? t(NAMES[path]) : 'Arkel');

	let phase = $state<'loading' | 'ready' | 'failed'>('loading');
	let message = $state('');

	/** For anybody with the link, without an account. */
	let open = $derived(
		page.url.pathname.startsWith('/status/') || page.url.pathname.replace(/\/$/, '') === '/join'
	);

	async function start() {
		if (open) {
			phase = 'ready';
			return;
		}
		phase = 'loading';
		try {
			const signed = await loadSession();
			if (!signed && page.url.pathname !== '/login') await goto('/login');
			phase = 'ready';
		} catch (error) {
			message = (error as Error).message;
			phase = 'failed';
		}
	}

	onMount(start);

	// One connection for as long as somebody is signed in.
	$effect(() => {
		if (session.user?.id) connect();
		else disconnect();
	});
</script>

<svelte:head><title>Arkel</title></svelte:head>
<ModeWatcher defaultMode="dark" />
<Confirm />
<Toaster position="top-center" richColors />

{#if phase === 'loading'}
	<div class="flex min-h-screen items-center justify-center" aria-label={t('common.loading')}>
		<div class="h-8 w-8 animate-spin rounded-full border-b-2 border-primary"></div>
	</div>
{:else if phase === 'failed'}
	<div class="flex min-h-screen flex-col items-center justify-center gap-4 p-6 text-center">
		<TriangleAlert class="h-10 w-10 text-warn" />
		<p class="max-w-md">{message}</p>
		<Button onclick={start}>{t('common.retry')}</Button>
	</div>
{:else if open || page.url.pathname === '/login'}
	{@render children()}
{:else if session.user}
	<CommandPalette bind:open={searching} />
	<Sidebar.Provider>
		<Sidebar.Root collapsible="icon">
			<Sidebar.Header>
				<a
					href="/"
					class="flex h-10 items-center gap-2 rounded-md px-1.5 group-data-[collapsible=icon]:justify-center group-data-[collapsible=icon]:px-0"
				>
					<img src="/icon.svg" alt="" class="h-7 w-7" />
					<span class="wide text-lg font-semibold group-data-[collapsible=icon]:hidden">Arkel</span>
				</a>
			</Sidebar.Header>
			<Sidebar.Content>
				<Sidebar.Group>
					<Sidebar.GroupContent>
						<Sidebar.Menu>
							<NavItem href="/" icon={House} label={t('nav.dashboard')} exact />
							<NavItem
								href="/servers"
								icon={Server}
								label={t('nav.servers')}
								badge={live.servers.length}
								exact
							/>
							{#if can('servers.create')}
								<NavItem href="/servers/new" icon={Plus} label={t('nav.new_server')} />
							{/if}
							{#if live.clusters.length > 0 || can('clusters.edit')}
								<NavItem href="/clusters" icon={Network} label={t('nav.clusters')} />
							{/if}
							{#if live.servers.length > 0}
								<NavItem href="/network" icon={Route} label={t('nav.network')} />
							{/if}
							{#if can('users.manage')}
								<NavItem href="/users" icon={Users} label={t('nav.users')} />
							{/if}
							{#if can('audit.view')}
								<NavItem href="/audit" icon={ScrollText} label={t('nav.audit')} />
							{/if}
							{#if can('settings.manage')}
								<NavItem href="/settings" icon={Settings} label={t('nav.settings')} />
							{/if}
						</Sidebar.Menu>
					</Sidebar.GroupContent>
				</Sidebar.Group>
				{#if live.servers.length > 0}
					<Sidebar.Group class="group-data-[collapsible=icon]:hidden">
						<Sidebar.GroupLabel>{t('nav.maps')}</Sidebar.GroupLabel>
						<Sidebar.GroupContent>
							<Sidebar.Menu>
								{#each live.servers as server (server.id)}
									<NavItem href="/servers/{server.id}" label={server.name}>
										<span class="relative -my-1 h-6 w-9 shrink-0">
											<span class="block h-full overflow-hidden rounded-sm">
												<MapArt map={server.map} />
											</span>
											<span
												class="absolute -right-1 -bottom-1 h-2.5 w-2.5 rounded-full border-2 border-sidebar {PHASE_COLOR[
													server.phase
												].dot}"
											></span>
										</span>
									</NavItem>
								{/each}
							</Sidebar.Menu>
						</Sidebar.GroupContent>
					</Sidebar.Group>
				{/if}
			</Sidebar.Content>
			<Sidebar.Footer>
				<Separator />
				<Sidebar.Menu>
					{#if live.game?.panel && can('settings.manage')}
						<NavItem
							href="/settings?view=version"
							icon={CircleArrowUp}
							label={t('version.nav_new', { version: live.game.panel })}
							highlight
						/>
					{/if}
					<NavItem href="/account" icon={CircleUser} label={session.user.username} />
					<Sidebar.MenuItem>
						<Sidebar.MenuButton onclick={logout}>
							<LogOut /><span>{t('nav.logout')}</span>
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				</Sidebar.Menu>
				<p class="px-2 pb-1 text-xs text-muted-foreground group-data-[collapsible=icon]:hidden">
					{#if can('settings.manage')}
						<a class="hover:underline" href="/settings?view=version" title={t('version.nav')}>
							{session.version}
						</a>
					{:else}
						{session.version}
					{/if}
				</p>
			</Sidebar.Footer>
		</Sidebar.Root>
		<Sidebar.Inset class="flex min-h-screen min-w-0 flex-col">
			<div
				class="sticky top-0 z-20 flex h-13 shrink-0 items-center gap-2 border-b bg-background/95 px-3 backdrop-blur-sm sm:px-4"
			>
				<Sidebar.Trigger aria-label={t('nav.menu')} />
				<nav class="flex min-w-0 flex-1 items-center gap-2 text-sm" aria-label={t('nav.where')}>
					{#if current}
						<a class="text-muted-foreground hover:text-foreground" href="/servers">
							{t('nav.servers')}
						</a>
						<span class="text-muted-foreground" aria-hidden="true">/</span>
						<span class="truncate font-medium">{current.name}</span>
					{:else}
						<span class="truncate font-medium">{where}</span>
					{/if}
				</nav>
				<Button
					variant="outline"
					class="h-9 justify-start gap-2 px-2.5 font-normal text-muted-foreground sm:w-56"
					onclick={() => (searching = true)}
					aria-label={t('search.open')}
				>
					<Search />
					<span class="hidden sm:inline">{t('search.open')}</span>
					<kbd class="ml-auto hidden rounded border bg-muted px-1.5 font-sans text-xs sm:inline">
						Ctrl K
					</kbd>
				</Button>
				<Button
					variant="ghost"
					size="icon"
					onclick={toggleMode}
					aria-label={t('nav.theme')}
					title={t('nav.theme')}
				>
					{#if mode.current === 'light'}<Moon />{:else}<Sun />{/if}
				</Button>
			</div>
			{#if live.ready && !live.connected}
				<p
					class="flex items-center justify-center gap-2 bg-warn/15 p-2 text-sm text-warn"
					role="status"
				>
					<WifiOff class="h-4 w-4" />{t('live.lost')}
				</p>
			{:else if live.game && !live.game.engine}
				<p
					class="flex items-center justify-center gap-2 bg-danger/15 p-2 text-sm text-danger"
					role="alert"
				>
					<TriangleAlert class="h-4 w-4 shrink-0" />{t('live.no_engine')}
				</p>
			{:else if live.game && live.game.disk !== 'fine' && can('settings.manage') && page.url.searchParams.get('view') !== 'disk'}
				<p
					class="flex flex-wrap items-center justify-center gap-x-2 p-2 text-sm {live.game.disk ===
					'critical'
						? 'bg-danger/15 text-danger'
						: 'bg-warn/15 text-warn'}"
					role="status"
				>
					<HardDrive class="h-4 w-4 shrink-0" />
					{t(`disk.${live.game.disk}`, { free: bytes(live.game.disk_free) })}
					<a class="font-medium underline" href="/settings?view=disk">{t('disk.see')}</a>
				</p>
			{/if}
			{#if allowed}
				{@render children()}
			{:else}
				<Page><Empty icon={Lock} title={t('error.forbidden')} text={t('nav.ask_admin')} /></Page>
			{/if}
		</Sidebar.Inset>
	</Sidebar.Provider>
{/if}
