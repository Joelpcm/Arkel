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
		children?: Snippet;
	} = $props();
</script>

<Card.Root class="gap-4 py-5">
	<Card.Header>
		<Card.Title class="flex items-center gap-2 text-base">
			{#if Icon}<Icon class="h-4 w-4 shrink-0 text-primary" />{/if}
			{title}
		</Card.Title>
		{#if text}
			<!-- Under the button too: beside it there is little room on a phone. -->
			<Card.Description class="max-sm:col-span-full">{text}</Card.Description>
		{/if}
		{#if actions}
			<Card.Action class="max-sm:row-end-2">{@render actions()}</Card.Action>
		{/if}
	</Card.Header>
	{#if children}<Card.Content>{@render children()}</Card.Content>{/if}
</Card.Root>
