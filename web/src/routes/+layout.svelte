<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { ModeWatcher, mode, toggleMode } from 'mode-watcher';
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import { House, LogOut, Moon, Sun, CircleUser, TriangleAlert } from '@lucide/svelte';
	import * as Sidebar from '$lib/components/ui/sidebar';
	import { Separator } from '$lib/components/ui/separator';
	import { Button } from '$lib/components/ui/button';
	import { Toaster } from '$lib/components/ui/sonner';
	import NavItem from '$lib/components/nav-item.svelte';
	import { loadSession, logout, session } from '$lib/auth.svelte';
	import { t } from '$lib/i18n';

	let { children } = $props();
	let phase = $state<'loading' | 'ready' | 'failed'>('loading');
	let message = $state('');

	async function start() {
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
</script>

<svelte:head><title>Arkel</title></svelte:head>
<ModeWatcher defaultMode="dark" />
<Toaster position="bottom-center" expand richColors />

{#if phase === 'loading'}
	<div class="flex min-h-screen items-center justify-center" aria-label={t('common.loading')}>
		<div class="h-8 w-8 animate-spin rounded-full border-b-2 border-primary"></div>
	</div>
{:else if phase === 'failed'}
	<div class="flex min-h-screen flex-col items-center justify-center gap-4 p-6 text-center">
		<TriangleAlert class="h-10 w-10 text-amber-500" />
		<p class="max-w-md">{message}</p>
		<Button onclick={start}>{t('common.retry')}</Button>
	</div>
{:else if page.url.pathname === '/login'}
	{@render children()}
{:else if session.user}
	<Sidebar.Provider>
		<Sidebar.Root collapsible="icon">
			<Sidebar.Header class="my-2">
				<a href="/" class="m-auto flex items-center gap-2">
					<img src="/icon.svg" alt="" class="h-7 w-7" />
					<span class="text-lg font-bold group-data-[collapsible=icon]:hidden">Arkel</span>
				</a>
			</Sidebar.Header>
			<Sidebar.Content>
				<Sidebar.Group>
					<Sidebar.GroupLabel>{t('nav.main')}</Sidebar.GroupLabel>
					<Sidebar.GroupContent>
						<Sidebar.Menu>
							<NavItem href="/" icon={House} label={t('nav.dashboard')} exact />
						</Sidebar.Menu>
					</Sidebar.GroupContent>
				</Sidebar.Group>
			</Sidebar.Content>
			<Sidebar.Footer>
				<Separator />
				<Sidebar.Menu>
					<NavItem href="/account" icon={CircleUser} label={session.user.username} />
					<Sidebar.MenuItem>
						<Sidebar.MenuButton onclick={logout}>
							<LogOut /><span>{t('nav.logout')}</span>
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				</Sidebar.Menu>
				<Separator />
				<div class="flex items-center gap-2 group-data-[collapsible=icon]:flex-col">
					<span
						class="flex-1 pl-2 text-xs text-muted-foreground group-data-[collapsible=icon]:hidden"
					>
						{session.version}
					</span>
					<Button
						variant="ghost"
						size="icon"
						class="h-7 w-7"
						onclick={toggleMode}
						aria-label={t('nav.theme')}
						title={t('nav.theme')}
					>
						{#if mode.current === 'light'}<Moon />{:else}<Sun />{/if}
					</Button>
					<Sidebar.Trigger aria-label={t('nav.menu')} />
				</div>
			</Sidebar.Footer>
		</Sidebar.Root>
		<Sidebar.Inset class="flex min-h-screen min-w-0 flex-col">
			<div class="flex items-center gap-2 border-b p-2 md:hidden">
				<Sidebar.Trigger aria-label={t('nav.menu')} />
				<img src="/icon.svg" alt="" class="h-5 w-5" />
				<span class="font-semibold">Arkel</span>
			</div>
			{@render children()}
		</Sidebar.Inset>
	</Sidebar.Provider>
{/if}
