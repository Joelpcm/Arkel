<script lang="ts">
	import type { Component, Snippet } from 'svelte';

	let {
		icon: Icon,
		title,
		subtitle,
		actions
	}: { icon: Component; title: string; subtitle?: string; actions?: Snippet } = $props();
</script>

<header
	class="flex flex-wrap items-center justify-between gap-4 border-b-2 border-border/50 pb-4 sm:pb-6"
>
	<div class="flex min-w-0 items-center gap-3 sm:gap-4">
		<div
			class="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl bg-linear-to-br from-teal-500/25 to-teal-600/10 shadow-lg sm:h-16 sm:w-16"
		>
			<Icon class="h-6 w-6 text-teal-600 sm:h-8 sm:w-8 dark:text-teal-400" />
		</div>
		<div class="min-w-0">
			<h1 class="truncate text-2xl font-bold tracking-tight sm:text-4xl">{title}</h1>
			{#if subtitle}
				<p class="text-sm text-muted-foreground sm:text-base">{subtitle}</p>
			{/if}
		</div>
	</div>
	{#if actions}
		<div class="flex flex-wrap items-center gap-2">{@render actions()}</div>
	{/if}
</header>
