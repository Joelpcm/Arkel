<script lang="ts">
	import { Plus, Trash2 } from '@lucide/svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { find, label, type Editor } from '$lib/classes';
	import { t } from '$lib/i18n';
	import {
		byClass,
		change,
		creaturesOf,
		fromPercent,
		items,
		limitOf,
		list,
		make,
		put,
		putGroups,
		putLimit,
		quote,
		replaceAt,
		text,
		toPercent,
		unquote,
		write,
		type Node
	} from '$lib/rules';
	import Chips from './chips.svelte';
	import ClassList from './class-list.svelte';
	import ClassPick from './class-pick.svelte';
	import Fold from './fold.svelte';
	import Number from './number.svelte';

	let { rules, classes, disabled, onrules }: Editor = $props();

	const KEYS = {
		add: 'ConfigAddNPCSpawnEntriesContainer',
		remove: 'ConfigSubtractNPCSpawnEntriesContainer',
		replace: 'ConfigOverrideNPCSpawnEntriesContainer'
	};
	type Mode = keyof typeof KEYS;
	const MODES = Object.keys(KEYS) as Mode[];
	const AREA = 'NPCSpawnEntriesContainerClassString';
	const GROUPS = 'NPCSpawnEntries';
	const MEMBERS = 'NPCsToSpawnStrings';

	let areas = $derived({
		add: byClass(rules[KEYS.add], AREA),
		remove: byClass(rules[KEYS.remove], AREA),
		replace: byClass(rules[KEYS.replace], AREA)
	});
	let used = $derived(new Set(MODES.flatMap((mode) => [...areas[mode].keys()])));

	const areaOf = (mode: Mode, name: string) =>
		areas[mode].get(name) ?? make({ [AREA]: quote(name) });
	const set = (mode: Mode, name: string, node: Node | null) =>
		onrules(KEYS[mode], change(rules[KEYS[mode]], AREA, name, node));

	/** An area without groups says nothing, but to be left empty. */
	function setGroups(mode: Mode, name: string, groups: Node[]) {
		const node = putGroups(areaOf(mode, name), groups, mode !== 'remove');
		set(mode, name, groups.length > 0 || mode === 'replace' ? node : null);
	}
	const members = (group: Node) => items(group, MEMBERS).map((name) => unquote(write(name)));
	const newGroup = (name: string) =>
		make({
			AnEntryName: quote(name.replace(/_C$/, '')),
			EntryWeight: '1.0',
			[MEMBERS]: list([quote(name)])
		});

	function notes(name: string): string[] {
		const names = (mode: Mode) =>
			creaturesOf(areas[mode].get(name) ?? '').map((one) => label(find(classes.creatures, one)));
		const some = (mode: Mode) => {
			const found = names(mode);
			return found.length > 3 ? String(found.length) : found.join(', ');
		};
		return [
			areas.replace.has(name) && t('areas.replaced'),
			areas.add.has(name) && `+ ${some('add')}`,
			areas.remove.has(name) && `− ${some('remove')}`
		].filter((note) => typeof note === 'string');
	}
</script>

{#snippet groups(mode: Mode, name: string)}
	{@const area = areaOf(mode, name)}
	{@const all = items(area, GROUPS)}
	<ul class="space-y-3">
		{#each all as group, index (index)}
			{@const names = members(group)}
			{@const what = label(find(classes.creatures, names[0] ?? ''))}
			{@const update = (node: Node | null) => setGroups(mode, name, replaceAt(all, index, node))}
			<li class="flex flex-wrap items-end gap-3 rounded-md border border-dashed p-3">
				<div class="min-w-0 flex-1 basis-60">
					<Chips
						{names}
						classes={classes.creatures}
						add={t('areas.with')}
						{disabled}
						onadd={(value) => update(put(group, MEMBERS, list([...names, value].map(quote))))}
						onremove={(gone) =>
							update(
								names.length === 1
									? null
									: put(group, MEMBERS, list(names.filter((_, at) => at !== gone).map(quote)))
							)}
					/>
				</div>
				<Number
					class="w-24"
					label={t('creatures.weight')}
					about={what}
					placeholder="1"
					value={text(group, 'EntryWeight')}
					{disabled}
					onchange={(value) => update(put(group, 'EntryWeight', value || '1.0'))}
				/>
				{#if !disabled}
					<Button
						variant="ghost"
						size="icon"
						class="h-8 w-8"
						title={t('areas.remove_group')}
						aria-label="{t('areas.remove_group')}: {what}"
						onclick={() => update(null)}
					>
						<Trash2 />
					</Button>
				{/if}
			</li>
		{/each}
	</ul>
	{#if !disabled}
		<ClassPick
			class="h-8 w-fit"
			title={t('areas.add_group')}
			classes={classes.creatures}
			onpick={(value) => setGroups(mode, name, [...all, newGroup(value)])}
		>
			<Plus />{t('areas.add_group')}
		</ClassPick>
	{/if}
	{#if all.length > 0}
		<div>
			<p class="mb-2 text-xs text-muted-foreground">{t('areas.limits')}</p>
			<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
				{#each creaturesOf(area) as creature (creature)}
					<Number
						class="w-full"
						label={label(find(classes.creatures, creature))}
						about={t('creatures.limit')}
						max={100}
						value={toPercent(limitOf(area, creature))}
						{disabled}
						onchange={(value) =>
							set(mode, name, putLimit(area, creature, fromPercent(value) || '1.0'))}
					/>
				{/each}
			</div>
		</div>
	{/if}
{/snippet}

<ClassList kind="areas" classes={classes.areas} {used}>
	{#snippet row(item)}
		{@const name = item.class}
		{@const replaced = areas.replace.has(name)}
		<Fold
			{item}
			notes={notes(name)}
			changed={used.has(name)}
			{disabled}
			onreset={() => MODES.forEach((mode) => areas[mode].has(name) && set(mode, name, null))}
		>
			<ToggleRow
				label={t('areas.replace')}
				help={t('areas.replace_help')}
				{disabled}
				bind:checked={
					() => replaced, (on) => (on ? setGroups('replace', name, []) : set('replace', name, null))
				}
			/>
			{#if replaced}
				{#if items(areaOf('replace', name), GROUPS).length === 0}
					<p class="text-xs text-amber-600 dark:text-amber-400">{t('areas.empty')}</p>
				{/if}
				{@render groups('replace', name)}
			{:else}
				<div class="space-y-3">
					<p class="text-sm font-medium">{t('areas.add')}</p>
					{@render groups('add', name)}
				</div>
				<div class="space-y-3">
					<p class="text-sm font-medium">{t('areas.remove')}</p>
					<Chips
						names={creaturesOf(areaOf('remove', name))}
						classes={classes.creatures}
						add={t('areas.add_group')}
						{disabled}
						onadd={(value) => {
							const names = new Set([...creaturesOf(areaOf('remove', name)), value]);
							setGroups(
								'remove',
								name,
								[...names].map((one) => make({ [MEMBERS]: list([quote(one)]) }))
							);
						}}
						onremove={(gone) =>
							setGroups(
								'remove',
								name,
								creaturesOf(areaOf('remove', name))
									.filter((_, at) => at !== gone)
									.map((one) => make({ [MEMBERS]: list([quote(one)]) }))
							)}
					/>
				</div>
			{/if}
			<p class="text-xs text-muted-foreground">{t('areas.help')}</p>
		</Fold>
	{/snippet}
</ClassList>
