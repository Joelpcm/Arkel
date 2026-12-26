<script lang="ts">
	import { Puzzle } from '@lucide/svelte';
	import type { ModInfo } from '$lib/api/types';

	let { mod }: { mod: ModInfo } = $props();
	let broken = $state(false);
</script>

{#if mod.logo && !broken}
	<img
		src={mod.logo}
		alt=""
		loading="lazy"
		referrerpolicy="no-referrer"
		class="h-11 w-11 shrink-0 rounded-lg object-cover"
		onerror={() => (broken = true)}
	/>
{:else}
	<span class="flex h-11 w-11 shrink-0 items-center justify-center rounded-lg bg-muted">
		<Puzzle class="h-5 w-5 text-muted-foreground" />
	</span>
{/if}
