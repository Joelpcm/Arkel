<!-- What to do on a panel without servers. -->
<script lang="ts">
	import {
		Check,
		Download,
		Gauge,
		LoaderCircle,
		Plus,
		Router,
		TriangleAlert,
		X
	} from '@lucide/svelte';
	import type { Component, Snippet } from 'svelte';
	import { api } from '$lib/api/client';
	import { can } from '$lib/auth.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import { bytes } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, live, running } from '$lib/live.svelte';

	/** The download plus what SteamCMD needs while it installs. */
	const DISK = 20 * 1024 ** 3;
	/** One map without players. */
	const MEMORY = 11 * 1024 ** 3;

	let game = $derived(live.game);
	let shared = $derived(running(null));
	let checks = $derived(
		game
			? [
					{
						level: game.engine ? 'good' : 'bad',
						text: game.engine
							? t('welcome.engine', { version: game.engine })
							: t('welcome.no_engine')
					},
					{
						level: game.installed || game.disk_free >= DISK ? 'good' : 'bad',
						text: t(
							game.installed || game.disk_free >= DISK ? 'welcome.disk' : 'welcome.low_disk',
							{ free: bytes(game.disk_free) }
						)
					},
					{
						level: game.memory_total >= MEMORY ? 'good' : 'warn',
						text: t(game.memory_total >= MEMORY ? 'welcome.memory' : 'welcome.low_memory', {
							total: bytes(game.memory_total)
						})
					}
				]
			: []
	);
	let ready = $derived(checks.length > 0 && !checks.some((check) => check.level === 'bad'));
</script>

{#snippet step(Icon: Component, done: boolean, title: string, text: string, children?: Snippet)}
	<li class="flex gap-4 p-5">
		<span
			class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl {done
				? 'bg-green-500/15 text-green-600 dark:text-green-400'
				: 'bg-teal-500/15 text-teal-600 dark:text-teal-400'}"
		>
			{#if done}<Check class="h-5 w-5" />{:else}<Icon
					class="h-5 w-5 {Icon === LoaderCircle ? 'animate-spin' : ''}"
				/>{/if}
		</span>
		<div class="min-w-0 flex-1 space-y-3">
			<div>
				<h3 class="font-semibold">{title}</h3>
				<p class="text-sm text-muted-foreground">{text}</p>
			</div>
			{@render children?.()}
		</div>
	</li>
{/snippet}

{#snippet machine()}
	<ul class="space-y-1.5 text-sm">
		{#each checks as check (check.text)}
			<li class="flex gap-2">
				{#if check.level === 'good'}
					<Check class="mt-0.5 h-4 w-4 shrink-0 text-green-500" />
				{:else if check.level === 'warn'}
					<TriangleAlert class="mt-0.5 h-4 w-4 shrink-0 text-amber-500" />
				{:else}
					<X class="mt-0.5 h-4 w-4 shrink-0 text-red-500" />
				{/if}
				<span>{check.text}</span>
			</li>
		{/each}
	</ul>
{/snippet}

{#snippet install()}
	{#if !shared && !game?.installed && can('game.update')}
		<Button
			variant="outline"
			disabled={!ready}
			onclick={() => attempt(() => api.post('/game/install'))}
		>
			<Download />{t('welcome.install_now')}
		</Button>
	{/if}
{/snippet}

{#snippet create()}
	<Button href="/servers/new"><Plus />{t('servers.create')}</Button>
{/snippet}

<Card.Root class="overflow-hidden py-0 shadow-md">
	<div class="border-b bg-linear-to-br from-teal-500/15 to-transparent p-6">
		<h2 class="text-xl font-semibold">{t('welcome.title')}</h2>
		<p class="text-sm text-muted-foreground">{t('welcome.text')}</p>
	</div>
	<ol class="divide-y">
		{@render step(
			ready ? Check : Gauge,
			ready && !checks.some((check) => check.level === 'warn'),
			t('welcome.machine'),
			t('welcome.machine_text'),
			machine
		)}
		{@render step(
			shared ? LoaderCircle : Download,
			!!game?.installed,
			t('welcome.install'),
			t(game?.installed ? 'welcome.installed' : 'welcome.install_text'),
			install
		)}
		{@render step(Plus, false, t('welcome.create'), t('welcome.create_text'), create)}
		{@render step(Router, false, t('welcome.ports'), t('welcome.ports_text'))}
	</ol>
</Card.Root>
