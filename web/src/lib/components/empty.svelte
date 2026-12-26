<script lang="ts">
	import type { Component, Snippet } from 'svelte';
	import * as Card from '$lib/components/ui/card';

	let {
		icon: Icon,
		title,
		text,
		children
	}: { icon: Component; title: string; text?: string; children?: Snippet } = $props();
</script>

<Card.Root class="border-border/50">
	<Card.Content class="py-14 text-center">
		<div
			class="mx-auto mb-4 flex h-16 w-16 items-center justify-center rounded-2xl bg-linear-to-br from-teal-500/20 to-teal-600/10"
		>
			<Icon class="h-8 w-8 text-teal-600 dark:text-teal-400" />
		</div>
		<h3 class="mb-1 text-lg font-semibold">{title}</h3>
		{#if text}<p class="mx-auto max-w-md text-sm text-muted-foreground">{text}</p>{/if}
		{#if children}<div class="mt-6 flex justify-center gap-2">{@render children()}</div>{/if}
	</Card.Content>
</Card.Root>
