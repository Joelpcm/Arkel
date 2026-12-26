<script lang="ts">
	import { scene } from '$lib/map-art';

	let { map, class: className = '' }: { map: string; class?: string } = $props();
	const id = $props.id();
	let art = $derived(scene(map));
</script>

<svg
	viewBox="0 0 400 160"
	preserveAspectRatio="xMidYMid slice"
	class="block h-full w-full {className}"
	aria-hidden="true"
>
	<linearGradient id="{id}-sky" x1="0" y1="0" x2="0" y2="1">
		<stop offset="0" stop-color={art.sky[0]} />
		<stop offset="1" stop-color={art.sky[1]} />
	</linearGradient>
	<rect width="400" height="160" fill="url(#{id}-sky)" />
	{#each art.shapes as { d, fill, opacity }, index (index)}
		<path {d} {fill} fill-opacity={opacity} />
	{/each}
</svg>
