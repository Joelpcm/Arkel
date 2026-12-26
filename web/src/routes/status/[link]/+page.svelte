<!-- For anybody with the link: nothing here needs an account. -->
<script lang="ts">
	import { CalendarClock, Moon, Sparkles, Sun, Unlink, Users, WifiOff } from '@lucide/svelte';
	import { mode, toggleMode } from 'mode-watcher';
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { api, ApiError } from '$lib/api/client';
	import type { ShownServer } from '$lib/api/types';
	import { clock } from '$lib/clock.svelte';
	import Empty from '$lib/components/empty.svelte';
	import MapArt from '$lib/components/map-art.svelte';
	import StatusBadge from '$lib/components/status-badge.svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import { date, duration } from '$lib/format';
	import { language, setLanguage, t } from '$lib/i18n';
	import { mapName } from '$lib/live.svelte';

	const EVERY = 20_000;
	let servers = $state.raw<ShownServer[] | null>(null);
	let problem = $state<'gone' | 'offline' | null>(null);

	async function load() {
		try {
			servers = await api.get<ShownServer[]>(
				`/status/${encodeURIComponent(page.params.link ?? '')}`
			);
			problem = null;
		} catch (error) {
			problem = error instanceof ApiError && error.status === 404 ? 'gone' : 'offline';
		}
	}

	onMount(() => {
		void load();
		// Nobody is looking at a hidden tab.
		const look = () => !document.hidden && void load();
		const timer = setInterval(look, EVERY);
		document.addEventListener('visibilitychange', look);
		return () => {
			clearInterval(timer);
			document.removeEventListener('visibilitychange', look);
		};
	});
</script>

<svelte:head><title>{t('status.heading')}</title></svelte:head>

<div class="mx-auto flex min-h-screen max-w-5xl flex-col gap-6 p-4 sm:p-8">
	<header class="flex items-center gap-3">
		<img src="/icon.svg" alt="" class="h-8 w-8" />
		<h1 class="flex-1 text-xl font-bold tracking-tight">{t('status.heading')}</h1>
		<Button
			variant="ghost"
			size="sm"
			onclick={() => setLanguage(language.current === 'es' ? 'en' : 'es')}
		>
			{language.current === 'es' ? 'English' : 'Español'}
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
	</header>

	<main class="flex-1">
		{#if problem === 'gone'}
			<Empty icon={Unlink} title={t('status.gone')} text={t('status.gone_text')} />
		{:else}
			{#if problem === 'offline'}
				<p
					class="mb-4 flex items-center justify-center gap-2 rounded-lg bg-amber-500/15 p-2 text-sm text-amber-700 dark:text-amber-400"
					role="status"
				>
					<WifiOff class="h-4 w-4 shrink-0" />{t('status.offline')}
				</p>
			{/if}
			{#if servers?.length === 0}
				<Empty icon={Unlink} title={t('status.empty')} text={t('status.empty_text')} />
			{/if}
			<ul class="grid items-start gap-6 {(servers?.length ?? 0) > 1 ? 'md:grid-cols-2' : ''}">
				{#each servers ?? [] as server, index (index)}
					<li class="overflow-hidden rounded-2xl border bg-card shadow-lg">
						<div class="relative h-36 sm:h-44">
							<MapArt map={server.map} />
							<div
								class="absolute inset-0 flex flex-col justify-end bg-linear-to-t from-black/80 via-black/30 to-transparent p-4 text-white"
							>
								<h2 class="text-2xl font-bold tracking-tight wrap-break-word">{server.name}</h2>
								<p class="text-sm text-white/85">{mapName(server.map)}</p>
							</div>
						</div>
						<div class="space-y-4 p-4">
							<div class="flex flex-wrap items-center justify-between gap-2">
								<StatusBadge phase={server.phase} />
								{#if server.phase === 'running'}
									<span class="flex items-center gap-2 text-sm">
										<Users class="h-4 w-4 text-muted-foreground" />
										{t('status.online', { count: server.online, max: server.max_players })}
									</span>
								{/if}
							</div>
							{#if server.players.length > 0}
								<ul class="flex flex-wrap gap-1.5" aria-label={t('status.who')}>
									{#each server.players as name, position (position)}
										<li><Badge variant="secondary" class="max-w-full truncate">{name}</Badge></li>
									{/each}
								</ul>
							{:else if server.phase === 'running' && server.online === 0}
								<p class="text-sm text-muted-foreground">{t('status.nobody')}</p>
							{/if}
							{#if server.events.length > 0}
								<p class="flex items-start gap-2 text-sm">
									<Sparkles class="mt-0.5 h-4 w-4 shrink-0 text-primary" />
									{t('status.event', { name: server.events.join(', ') })}
								</p>
							{/if}
							{#if server.next}
								<p class="flex items-start gap-2 text-sm text-muted-foreground">
									<CalendarClock class="mt-0.5 h-4 w-4 shrink-0" />
									{t(`status.next_${server.next.kind}`, {
										date: date(server.next.at),
										time: duration(server.next.at - clock.now)
									})}
								</p>
							{/if}
						</div>
					</li>
				{/each}
			</ul>
		{/if}
	</main>
</div>
