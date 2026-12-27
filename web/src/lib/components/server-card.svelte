<script lang="ts">
	import { Cpu, MemoryStick, Users, Wifi } from '@lucide/svelte';
	import type { Server } from '$lib/api/types';
	import * as Card from '$lib/components/ui/card';
	import { clock } from '$lib/clock.svelte';
	import { bytes, percent } from '$lib/format';
	import { t } from '$lib/i18n';
	import { share } from '$lib/cores';
	import { live, mapName, running } from '$lib/live.svelte';
	import MapArt from './map-art.svelte';
	import OperationBar from './operation-bar.svelte';
	import PowerButtons from './power-buttons.svelte';
	import StatusBadge from './status-badge.svelte';
	import { failureText, PHASE_COLOR } from './status';

	let { server }: { server: Server } = $props();
	let operation = $derived(running(server.id));
	let cpu = $derived(
		server.cpu === null ? '—' : percent(share(server.cpu, server.cpu_limit, live.game?.cpus ?? 1))
	);
</script>

<Card.Root
	class="group relative gap-0 overflow-hidden py-0 shadow-lg transition-all duration-300 hover:-translate-y-0.5 hover:shadow-xl"
>
	<div
		class="h-24 transition-[filter] duration-300 {server.phase === 'stopped' ? 'saturate-50' : ''}"
	>
		<MapArt map={server.map} />
	</div>
	<div
		class="h-1 bg-linear-to-r from-transparent {PHASE_COLOR[server.phase].line} to-transparent"
	></div>
	<Card.Content class="flex h-full flex-col gap-4 p-5">
		<div class="flex items-start gap-3">
			<div class="min-w-0 flex-1">
				<a href="/servers/{server.id}" class="block after:absolute after:inset-0">
					<h3 class="truncate text-lg leading-tight font-semibold">{server.name}</h3>
				</a>
				<p class="truncate text-sm text-muted-foreground">{mapName(server.map)}</p>
			</div>
			<div class="relative z-10"><PowerButtons {server} compact /></div>
		</div>
		<div class="flex items-center gap-2">
			<StatusBadge phase={server.phase} />
			{#if server.needs_restart}
				<span class="text-xs text-amber-600 dark:text-amber-500">{t('server.needs_restart')}</span>
			{/if}
		</div>
		{#if operation}
			<OperationBar {operation} compact />
		{:else if server.failure}
			<p class="text-xs text-red-600 dark:text-red-400">{failureText(server, clock.now)}</p>
		{/if}
		<dl class="mt-auto grid grid-cols-2 gap-x-4 gap-y-2 border-t pt-4 text-sm">
			{#each [{ icon: Users, label: t('server.players'), value: `${server.players.length} / ${server.max_players}` }, { icon: Wifi, label: t('server.port'), value: String(server.game_port) }, { icon: Cpu, label: t('server.cpu'), value: cpu }, { icon: MemoryStick, label: t('server.memory'), value: server.memory === null ? '—' : bytes(server.memory) }] as item (item.label)}
				<div class="flex items-center gap-2" title={item.label}>
					<item.icon class="h-4 w-4 shrink-0 text-muted-foreground" />
					<dt class="sr-only">{item.label}</dt>
					<dd class="truncate tabular-nums">{item.value}</dd>
				</div>
			{/each}
		</dl>
	</Card.Content>
</Card.Root>
