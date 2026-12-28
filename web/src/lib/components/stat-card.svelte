<script lang="ts">
	import type { Component } from 'svelte';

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

	/** Only what needs a look has a color of its own. */
	const FILL = {
		teal: 'bg-primary',
		green: 'bg-primary',
		blue: 'bg-primary',
		gray: 'bg-idle',
		amber: 'bg-warn',
		red: 'bg-danger'
	};
	let alarm = $derived(tone === 'red' ? 'text-danger' : tone === 'amber' ? 'text-warn' : '');
</script>

<div
	class="relative rounded-lg border bg-card p-4 {href
		? 'transition-colors focus-within:border-ring hover:border-primary/60'
		: ''}"
>
	<p class="flex items-center gap-2 text-sm text-muted-foreground">
		<Icon class="h-4 w-4 shrink-0" />
		{#if href}
			<a class="truncate outline-none after:absolute after:inset-0" {href}>{label}</a>
		{:else}
			<span class="truncate">{label}</span>
		{/if}
	</p>
	<p class="mt-1 truncate text-2xl font-semibold tabular-nums {alarm}">{value}</p>
	{#if meter !== undefined}
		<div class="mt-2 h-1 overflow-hidden rounded-full bg-muted">
			<div
				class="h-full rounded-full transition-all duration-700 {FILL[tone]}"
				style="width: {Math.min(100, Math.max(0, meter))}%"
			></div>
		</div>
	{/if}
	{#if detail}<p class="mt-2 text-xs text-muted-foreground">{detail}</p>{/if}
</div>
