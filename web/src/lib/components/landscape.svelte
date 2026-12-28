<!-- The map of a server with its obelisk. At night while it is stopped. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { Phase } from '$lib/api/types';
	import MapArt from './map-art.svelte';
	import Obelisk from './obelisk.svelte';

	let {
		map,
		phase,
		class: className = '',
		children
	}: { map: string; phase: Phase; class?: string; children?: Snippet } = $props();
	let night = $derived(phase === 'stopped' || phase === 'crashed');
</script>

<div class="relative isolate overflow-hidden bg-[#0b171d] text-white {className}">
	<div
		class="absolute inset-0 -z-10 transition-[filter] duration-1000 {night
			? 'brightness-[.42] saturate-[.35]'
			: ''}"
	>
		<MapArt {map} />
	</div>
	<Obelisk
		{phase}
		class="absolute right-[7%] -bottom-[4%] -z-10 h-full max-h-[30rem] {phase === 'stopped'
			? 'brightness-75 saturate-50'
			: ''}"
	/>
	<!-- What is written on it can be read over any map. -->
	<div
		class="absolute inset-0 -z-10 bg-linear-to-t from-[#07131a]/90 via-[#07131a]/35 to-transparent"
	></div>
	{@render children?.()}
</div>
