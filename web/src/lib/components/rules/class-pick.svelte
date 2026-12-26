<!-- Choose something of the game by typing part of its name. -->
<script lang="ts">
	import { ChevronsUpDown } from '@lucide/svelte';
	import type { GameClass } from '$lib/api/types';
	import { Button, type ButtonVariant } from '$lib/components/ui/button';
	import * as Command from '$lib/components/ui/command';
	import * as Popover from '$lib/components/ui/popover';
	import { find, label, search } from '$lib/classes';
	import { t } from '$lib/i18n';
	import { className } from '$lib/rules';
	import type { Snippet } from 'svelte';

	let {
		value = '',
		classes = [],
		title,
		id,
		disabled = false,
		variant = 'outline',
		class: width = 'w-full',
		children,
		onpick
	}: {
		value?: string;
		classes?: GameClass[];
		/** For screen readers, and when nothing is chosen. */
		title: string;
		id?: string;
		disabled?: boolean;
		variant?: ButtonVariant;
		class?: string;
		children?: Snippet;
		onpick: (name: string) => void;
	} = $props();

	const MOST = 60;
	let open = $state(false);
	let query = $state('');
	let found = $derived(open ? search(classes, query) : []);
	/** A class that is not in the list, for those who know it. */
	let own = $derived(/^\w{3,}$/.test(query.trim()) ? className(query) : '');

	function pick(name: string) {
		open = false;
		query = '';
		onpick(name);
	}
</script>

<Popover.Root bind:open>
	<Popover.Trigger {disabled}>
		{#snippet child({ props })}
			<Button
				{variant}
				{disabled}
				aria-label={value ? `${title}: ${label(find(classes, value))}` : title}
				{...props}
				class="justify-between font-normal {width}"
				{id}
			>
				{#if children}{@render children()}{:else}
					<span class="truncate">{value ? label(find(classes, value)) : title}</span>
					<ChevronsUpDown class="text-muted-foreground" />
				{/if}
			</Button>
		{/snippet}
	</Popover.Trigger>
	<Popover.Content class="w-80 max-w-[90vw] p-0" align="start">
		<Command.Root shouldFilter={false}>
			<Command.Input bind:value={query} placeholder={t('rules.search')} />
			<Command.List>
				{#each found.slice(0, MOST) as item (item.class)}
					<Command.Item value={item.class} onSelect={() => pick(item.class)}>
						<span class="min-w-0 flex-1">
							<span class="block truncate">{label(item)}</span>
							<span class="block truncate font-mono text-[11px] text-muted-foreground">
								{item.class}
							</span>
						</span>
						<span class="shrink-0 text-xs text-muted-foreground">{item.from}</span>
					</Command.Item>
				{/each}
				{#if found.length > MOST}
					<p class="p-3 text-center text-xs text-muted-foreground">
						{t('rules.more_found', { count: found.length - MOST })}
					</p>
				{:else if found.length === 0}
					{#if own}
						<Command.Item value={own} onSelect={() => pick(own)}>
							{t('rules.use', { name: own })}
						</Command.Item>
					{/if}
					<p class="p-3 text-center text-xs text-muted-foreground">{t('rules.nothing')}</p>
				{/if}
			</Command.List>
		</Command.Root>
	</Popover.Content>
</Popover.Root>
