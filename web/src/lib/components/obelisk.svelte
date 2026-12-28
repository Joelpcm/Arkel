<!-- The light of a map: its obelisk says from afar how it is doing. -->
<script lang="ts">
	import type { Phase } from '$lib/api/types';

	let { phase, class: className = '' }: { phase: Phase; class?: string } = $props();
	const id = $props.id();

	const LIGHT: Record<Phase, string | null> = {
		running: '#5eead4',
		starting: '#fbbf24',
		stopping: '#fbbf24',
		crashed: '#f87171',
		stopped: null
	};
	let light = $derived(LIGHT[phase]);
	let changing = $derived(phase === 'starting' || phase === 'stopping');
</script>

<svg viewBox="0 0 80 240" class="block {className}" aria-hidden="true">
	<defs>
		<linearGradient id="{id}-beam" x1="0" y1="0" x2="0" y2="1">
			<stop offset="0" stop-color={light ?? '#000'} stop-opacity="0.15" />
			<stop offset="1" stop-color={light ?? '#000'} stop-opacity="0.95" />
		</linearGradient>
		<radialGradient id="{id}-halo">
			<stop stop-color={light ?? '#000'} stop-opacity="0.55" />
			<stop offset="1" stop-color={light ?? '#000'} stop-opacity="0" />
		</radialGradient>
	</defs>
	{#if light}
		<g class={changing ? 'animate-pulse motion-reduce:animate-none' : ''}>
			<ellipse cx="40" cy="96" rx="40" ry="60" fill="url(#{id}-halo)" />
			<rect x="38" width="4" height="86" fill="url(#{id}-beam)" />
			<rect x="35" width="10" height="86" fill="url(#{id}-beam)" opacity="0.3" />
		</g>
	{/if}
	<!-- Two sides, one in the shade, and the point that floats above the ground. -->
	<path d="M40 78 54 112 48 216 40 232Z" fill="#10222b" />
	<path d="M40 78 26 112 32 216 40 232Z" fill="#25404b" />
	<path d="M26 112 40 122 54 112 40 78Z" fill="#3b5d69" />
	<path
		d="M40 130 43 140 42 206 40 214 38 206 37 140Z"
		fill={light ?? '#0b171d'}
		class={changing ? 'animate-pulse motion-reduce:animate-none' : ''}
	/>
	<path
		d="M29 150 35 154M29.800 166 35.400 170M51 150 45 154M50.200 166 44.600 170"
		stroke={light ?? '#0b171d'}
		stroke-width="1.500"
		opacity="0.8"
	/>
</svg>
