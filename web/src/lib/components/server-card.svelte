<!-- A map as it is seen from the sea: how it is and who is on it. -->
<script lang="ts">
	import type { Server } from '$lib/api/types';
	import { clock } from '$lib/clock.svelte';
	import { share } from '$lib/cores';
	import { bytes, percent } from '$lib/format';
	import { t } from '$lib/i18n';
	import { live, mapName, running } from '$lib/live.svelte';
	import Landscape from './landscape.svelte';
	import OperationBar from './operation-bar.svelte';
	import PowerButtons from './power-buttons.svelte';
	import StatusBadge from './status-badge.svelte';
	import { failureText } from './status';

	/** `wide` for the only one of its row. */
	let { server, wide = false }: { server: Server; wide?: boolean } = $props();
	const MOST = 6;
	let operation = $derived(running(server.id));
	let inside = $derived(server.players.length);
	let use = $derived(
		[
			server.cpu !== null &&
				`${t('server.cpu')} ${percent(share(server.cpu, server.cpu_limit, live.game?.cpus ?? 1))}`,
			server.memory !== null && `${t('server.memory')} ${bytes(server.memory)}`
		].filter((part) => part !== false)
	);
</script>

<article
	class="relative flex flex-col overflow-hidden rounded-xl border bg-card transition-colors focus-within:border-ring hover:border-primary/60"
>
	<Landscape
		map={server.map}
		phase={server.phase}
		class="flex flex-col justify-end p-4 sm:p-5 {wide ? 'h-56 sm:h-72' : 'h-48'}"
	>
		<div class="absolute top-4 left-4 sm:left-5"><StatusBadge phase={server.phase} onmap /></div>
		<a
			href="/servers/{server.id}"
			class="block max-w-[75%] outline-none after:absolute after:inset-0"
		>
			<h2
				class="wide truncate font-semibold {wide ? 'text-2xl sm:text-4xl' : 'text-xl sm:text-2xl'}"
			>
				{server.name}
			</h2>
		</a>
		<p class="text-sm text-white/80">{mapName(server.map)}</p>
	</Landscape>
	<div class="flex flex-1 items-center gap-4 p-4 sm:px-5">
		<div class="min-w-0 flex-1 space-y-1">
			{#if operation}
				<OperationBar {operation} compact />
			{:else if server.failure}
				<p class="text-sm text-danger">{failureText(server, clock.now)}</p>
			{:else if server.phase === 'running'}
				<p class="text-sm">
					<span class="font-semibold tabular-nums">
						{t('status.online', { count: inside, max: server.max_players })}
					</span>
				</p>
				{#if inside > 0}
					<p class="truncate text-sm text-muted-foreground">
						{server.players
							.slice(0, MOST)
							.map(({ name }) => name)
							.join(', ')}{inside > MOST ? ` +${inside - MOST}` : ''}
					</p>
				{:else}
					<p class="text-sm text-muted-foreground">{t('status.nobody')}</p>
				{/if}
			{:else}
				<p class="text-sm text-muted-foreground">
					{t('dashboard.places', { count: server.max_players })}
				</p>
			{/if}
			{#if server.needs_restart}
				<p class="text-xs text-warn">{t('server.needs_restart')}</p>
			{:else if use.length && !operation}
				<p class="text-xs text-muted-foreground tabular-nums">{use.join(', ')}</p>
			{/if}
		</div>
		<div class="relative z-10"><PowerButtons {server} compact /></div>
	</div>
</article>
