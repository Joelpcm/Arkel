<script lang="ts">
	import type { Component, Snippet } from 'svelte';

	let {
		icon: Icon,
		title,
		text,
		children
	}: { icon: Component; title: string; text?: string; children?: Snippet } = $props();
</script>

<div class="rounded-lg border border-dashed px-6 py-12 text-center">
	<Icon class="mx-auto mb-3 h-8 w-8 text-primary" />
	<h3 class="text-lg font-semibold">{title}</h3>
	{#if text}<p class="mx-auto mt-1 max-w-md text-sm text-muted-foreground">{text}</p>{/if}
	{#if children}<div class="mt-5 flex justify-center gap-2">{@render children()}</div>{/if}
</div>
