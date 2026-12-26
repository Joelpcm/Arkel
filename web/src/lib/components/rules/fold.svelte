<!-- A row that opens to show its fields. -->
<script lang="ts">
	import { ChevronDown, Undo2 } from '@lucide/svelte';
	import type { Snippet } from 'svelte';
	import type { GameClass } from '$lib/api/types';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import { label } from '$lib/classes';
	import { t } from '$lib/i18n';
	import ClassName from './class-name.svelte';

	let {
		item,
		notes,
		changed,
		disabled,
		start = false,
		resetLabel = t('settings.reset'),
		onreset,
		children
	}: {
		item: GameClass;
		/** What is different, in a few words. */
		notes: string[];
		changed: boolean;
		disabled: boolean;
		start?: boolean;
		resetLabel?: string;
		onreset: () => void;
		children: Snippet;
	} = $props();
	// svelte-ignore state_referenced_locally
	let open = $state(start);
</script>

<div class="flex items-center gap-2">
	<button
		type="button"
		class="flex min-w-0 flex-1 flex-wrap items-center gap-x-4 gap-y-1 rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring"
		aria-expanded={open}
		onclick={() => (open = !open)}
	>
		<ChevronDown class="h-4 w-4 shrink-0 transition-transform {open ? '' : '-rotate-90'}" />
		<span class="min-w-0 flex-1 basis-40"><ClassName {item} {changed} /></span>
		<span class="flex flex-wrap gap-1">
			{#each notes as note (note)}<Badge variant="secondary">{note}</Badge>{/each}
		</span>
	</button>
	{#if changed && !disabled}
		<Button
			variant="ghost"
			size="icon"
			class="h-8 w-8"
			onclick={onreset}
			title={resetLabel}
			aria-label="{resetLabel}: {label(item)}"
		>
			<Undo2 />
		</Button>
	{/if}
</div>
{#if open}<div class="mt-3 space-y-5 rounded-lg border bg-muted/20 p-4">
		{@render children()}
	</div>{/if}
