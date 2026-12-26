<script lang="ts">
	import type { Server } from '$lib/api/types';
	import MapArt from '$lib/components/map-art.svelte';
	import PowerButtons from '$lib/components/power-buttons.svelte';
	import StatusBadge from '$lib/components/status-badge.svelte';
	import { mapName } from '$lib/live.svelte';

	let { server }: { server: Server } = $props();
</script>

<header class="overflow-hidden rounded-2xl border bg-card shadow-lg">
	<div class="relative h-36 sm:h-52">
		<MapArt map={server.map} />
		<div
			class="absolute inset-0 flex flex-col justify-end bg-linear-to-t from-black/80 via-black/30 to-transparent p-4 text-white sm:px-6"
		>
			<h1 class="truncate text-2xl font-bold tracking-tight sm:text-4xl">{server.name}</h1>
			<p class="text-sm text-white/85 sm:text-base">{mapName(server.map)}</p>
		</div>
	</div>
	<div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
		<StatusBadge phase={server.phase} />
		<PowerButtons {server} />
	</div>
</header>
