<!-- Several things of the game, to add and remove. -->
<script lang="ts">
	import { Plus, X } from '@lucide/svelte';
	import type { GameClass } from '$lib/api/types';
	import { find, label } from '$lib/classes';
	import { t } from '$lib/i18n';
	import ClassPick from './class-pick.svelte';

	let {
		names,
		classes,
		add,
		disabled,
		onadd,
		onremove
	}: {
		names: string[];
		classes?: GameClass[];
		/** What the button to add says. */
		add: string;
		disabled: boolean;
		onadd: (name: string) => void;
		onremove: (index: number) => void;
	} = $props();
</script>

<div class="flex flex-wrap items-center gap-2">
	{#each names as name, index (index)}
		{@const item = find(classes, name)}
		<span
			class="inline-flex h-8 max-w-full items-center gap-1 rounded-md border bg-background pr-1 pl-3 text-sm"
			title={name}
		>
			<span class="truncate">{label(item)}</span>
			{#if !disabled}
				<button
					type="button"
					class="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground"
					aria-label={t('rules.remove', { name: label(item) })}
					onclick={() => onremove(index)}
				>
					<X class="h-3.5 w-3.5" />
				</button>
			{/if}
		</span>
	{/each}
	{#if !disabled}
		<ClassPick class="h-8 w-fit" title={add} {classes} onpick={onadd}><Plus />{add}</ClassPick>
	{/if}
</div>
