<script lang="ts">
	import type { Snippet } from 'svelte';

	let { title, subtitle, actions }: { title: string; subtitle?: string; actions?: Snippet } =
		$props();
</script>

<header class="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
	<div class="min-w-0">
		<h1 class="wide text-2xl font-semibold text-balance sm:text-3xl">{title}</h1>
		{#if subtitle}<p class="mt-1 max-w-prose text-sm text-muted-foreground">{subtitle}</p>{/if}
	</div>
	{#if actions}
		<div class="flex flex-wrap items-center gap-2">{@render actions()}</div>
	{/if}
</header>
