<script lang="ts">
	import type { Component } from 'svelte';
	import * as Card from '$lib/components/ui/card';

	let {
		icon: Icon,
		label,
		value,
		detail,
		meter,
		tone = 'teal'
	}: {
		icon: Component;
		label: string;
		value: string;
		detail?: string;
		/** 0 to 100, draws a bar. */
		meter?: number;
		tone?: 'teal' | 'green' | 'amber' | 'red' | 'gray' | 'blue';
	} = $props();

	const tones = {
		teal: ['bg-teal-500/10 text-teal-600 dark:text-teal-400', 'bg-teal-500'],
		green: ['bg-green-500/10 text-green-600 dark:text-green-500', 'bg-green-500'],
		amber: ['bg-amber-500/10 text-amber-600 dark:text-amber-500', 'bg-amber-500'],
		red: ['bg-red-500/10 text-red-600 dark:text-red-500', 'bg-red-500'],
		gray: ['bg-muted text-muted-foreground', 'bg-gray-500'],
		blue: ['bg-blue-500/10 text-blue-600 dark:text-blue-400', 'bg-blue-500']
	};
</script>

<Card.Root class="gap-0 py-5 shadow-md">
	<Card.Content class="px-5">
		<div class="flex items-start justify-between gap-3">
			<div class="min-w-0">
				<p class="text-xs font-semibold tracking-wider text-muted-foreground uppercase">{label}</p>
				<p class="mt-1 truncate text-2xl font-bold tabular-nums">{value}</p>
			</div>
			<div class="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl {tones[tone][0]}">
				<Icon class="h-5 w-5" />
			</div>
		</div>
		{#if meter !== undefined}
			<div class="mt-3 h-1.5 overflow-hidden rounded-full bg-muted">
				<div
					class="h-full rounded-full transition-all duration-700 {tones[tone][1]}"
					style="width: {Math.min(100, Math.max(0, meter))}%"
				></div>
			</div>
		{/if}
		{#if detail}<p class="mt-2 truncate text-xs text-muted-foreground">{detail}</p>{/if}
	</Card.Content>
</Card.Root>
