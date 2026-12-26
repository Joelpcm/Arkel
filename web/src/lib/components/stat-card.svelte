<script lang="ts">
	import type { Component } from 'svelte';
	import * as Card from '$lib/components/ui/card';

	let {
		icon: Icon,
		label,
		value,
		detail,
		meter,
		tone = 'teal',
		href
	}: {
		icon: Component;
		label: string;
		value: string;
		detail?: string;
		/** 0 to 100, draws a bar. */
		meter?: number;
		tone?: 'teal' | 'green' | 'amber' | 'red' | 'gray' | 'blue';
		/** Where to read more. */
		href?: string;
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

<Card.Root
	class="relative gap-0 py-4 shadow-md sm:py-5 {href
		? 'transition-colors hover:border-primary/50'
		: ''}"
>
	<Card.Content class="px-4 sm:px-5">
		<div class="flex items-start justify-between gap-2 sm:gap-3">
			<div class="min-w-0">
				<p
					class="text-[11px] font-semibold text-muted-foreground uppercase sm:text-xs sm:tracking-wider"
				>
					{#if href}
						<a class="after:absolute after:inset-0 after:rounded-xl" {href}>{label}</a>
					{:else}
						{label}
					{/if}
				</p>
				<p class="mt-1 truncate text-xl font-bold tabular-nums sm:text-2xl">{value}</p>
			</div>
			<div
				class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg sm:h-11 sm:w-11 sm:rounded-xl {tones[
					tone
				][0]}"
			>
				<Icon class="h-4 w-4 sm:h-5 sm:w-5" />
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
		{#if detail}<p class="mt-2 text-xs text-muted-foreground sm:truncate">{detail}</p>{/if}
	</Card.Content>
</Card.Root>
