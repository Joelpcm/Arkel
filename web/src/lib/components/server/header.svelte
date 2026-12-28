<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { Server } from '$lib/api/types';
	import Landscape from '$lib/components/landscape.svelte';
	import PowerButtons from '$lib/components/power-buttons.svelte';
	import StatusBadge from '$lib/components/status-badge.svelte';
	import { t } from '$lib/i18n';
	import { mapName } from '$lib/live.svelte';

	/** The tabs go under it. */
	let {
		server,
		compact = false,
		children
	}: { server: Server; compact?: boolean; children?: Snippet } = $props();
</script>

<header class="border-b bg-card">
	<Landscape
		map={server.map}
		phase={server.phase}
		class="flex transition-[height] duration-300 motion-reduce:transition-none {compact
			? 'h-24 sm:h-28'
			: 'h-52 sm:h-72'}"
	>
		<div class="mx-auto flex w-full max-w-[90rem] flex-col justify-end p-4 sm:px-6 sm:pb-5 lg:px-8">
			<h1
				class="wide max-w-[78%] truncate font-semibold {compact
					? 'text-xl sm:text-2xl'
					: 'text-2xl sm:text-5xl'}"
			>
				{server.name}
			</h1>
			<p class="text-sm text-white/80 {compact ? '' : 'sm:mt-1 sm:text-base'}">
				{mapName(server.map)}{#if server.phase === 'running'}, {t('status.online', {
						count: server.players.length,
						max: server.max_players
					})}{/if}
			</p>
		</div>
	</Landscape>
	<div class="mx-auto w-full max-w-[90rem] px-4 sm:px-6 lg:px-8">
		<div class="flex flex-wrap items-center justify-between gap-3 py-3">
			<StatusBadge phase={server.phase} />
			<PowerButtons {server} />
		</div>
		{@render children?.()}
	</div>
</header>
