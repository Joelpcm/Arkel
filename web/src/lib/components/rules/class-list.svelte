<!-- Everything of a kind there is in the game, with a search and filters. -->
<script lang="ts">
	import { ListFilter, Search } from '@lucide/svelte';
	import { getContext, untrack, type Snippet } from 'svelte';
	import type { GameClass } from '$lib/api/types';
	import Pick from '$lib/components/pick.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { arrange, search, unknown, type Kind } from '$lib/classes';
	import { maybe, t } from '$lib/i18n';

	let {
		kind,
		classes = [],
		used,
		by = 'from',
		start = '',
		row,
		tools
	}: {
		kind: Kind;
		classes?: GameClass[];
		/** Classes that are in the files. */
		used: Set<string>;
		/** What to filter by. */
		by?: 'from' | 'group';
		/** The filter chosen at first. */
		start?: string;
		row: Snippet<[GameClass]>;
		tools?: Snippet<[GameClass[]]>;
	} = $props();

	const PAGE = 40;
	let query = $state('');
	// svelte-ignore state_referenced_locally
	let group = $state(start);
	let mine = $state(false);
	let count = $state(PAGE);

	let all = $derived.by(() => {
		const known = new Set(classes.map((item) => item.class));
		return [...[...used].filter((name) => !known.has(name)).map(unknown), ...classes];
	});
	const groupOf = (item: GameClass) => item[by] ?? '';
	const named = (name: string) => (by === 'group' && maybe(`rules.group.${name}`)) || name;
	let groups = $derived(
		[...new Set(classes.map(groupOf))]
			.filter(Boolean)
			.map((name) => ({ value: name, label: named(name) }))
			.sort((a, b) => a.label.localeCompare(b.label))
	);
	let shown = $derived(
		search(
			all.filter((item) => (!group || groupOf(item) === group) && (!mine || used.has(item.class))),
			query
		)
	);
	const map = getContext<() => string>('map');
	// Those changed before, so that a row does not jump while it is being changed.
	let before = $derived.by(() => {
		void [query, group, mine];
		return untrack(() => new Set(used));
	});
	/** What fits, with a heading where each part starts. */
	let rows = $derived.by(() => {
		const parts = query.trim()
			? [{ part: null, items: shown }]
			: arrange(shown, kind, before, map());
		return parts
			.flatMap(({ part, items }) =>
				items.map((item, index) => ({ item, part: parts.length > 1 && index === 0 ? part : null }))
			)
			.slice(0, count);
	});
	$effect(() => {
		void [query, group, mine];
		count = PAGE;
	});
</script>

<div class="flex flex-col gap-3 sm:flex-row">
	<div class="relative flex-1">
		<Search class="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
		<Input
			type="search"
			class="pl-9"
			placeholder={t('rules.search')}
			aria-label={t('rules.search')}
			bind:value={query}
		/>
	</div>
	<Pick
		bind:value={group}
		options={[{ value: '', label: t('rules.all') }, ...groups]}
		label={t('rules.filter')}
		class="w-full sm:w-56"
	/>
	<Button
		variant={mine ? 'secondary' : 'outline'}
		aria-pressed={mine}
		onclick={() => (mine = !mine)}
	>
		<ListFilter />{t('settings.only_changed', { count: used.size })}
	</Button>
</div>
{#if tools}
	<div class="mt-3 flex flex-wrap items-center gap-2">
		<span class="mr-auto text-xs text-muted-foreground">
			{t('rules.shown', { count: shown.length })}
		</span>
		{@render tools(shown)}
	</div>
{/if}
<ul class="group/list mt-2 divide-y" data-search={query.trim() ? '' : undefined}>
	{#each rows as { item, part } (item.class)}
		{#if part}
			<li class="pt-5 pb-2 text-xs font-medium text-muted-foreground first:pt-2">
				{t(`rules.part.${part}`)}
			</li>
		{/if}
		<li class="group/row py-3">{@render row(item)}</li>
	{:else}
		<li class="py-10 text-center text-sm text-muted-foreground">
			{classes.length || mine ? t('settings.no_results') : t('rules.not_installed')}
		</li>
	{/each}
</ul>
{#if shown.length > count}
	<div class="flex justify-center pt-2">
		<Button variant="ghost" size="sm" onclick={() => (count += PAGE * 2)}>
			{t('rules.show_more', { count: shown.length - count })}
		</Button>
	</div>
{/if}
