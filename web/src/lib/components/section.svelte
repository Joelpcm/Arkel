<script lang="ts">
	import type { Component, Snippet } from 'svelte';
	import * as Card from '$lib/components/ui/card';

	let {
		icon: Icon,
		title,
		text,
		actions,
		children
	}: {
		icon?: Component;
		title: string;
		text?: string;
		actions?: Snippet;
		children: Snippet;
	} = $props();
</script>

<Card.Root class="shadow-md">
	<Card.Header>
		<Card.Title class="flex items-center gap-2 text-lg">
			{#if Icon}<Icon class="h-5 w-5 text-teal-600 dark:text-teal-400" />{/if}
			{title}
		</Card.Title>
		{#if text}<Card.Description>{text}</Card.Description>{/if}
		{#if actions}<Card.Action>{@render actions()}</Card.Action>{/if}
	</Card.Header>
	<Card.Content>{@render children()}</Card.Content>
</Card.Root>
