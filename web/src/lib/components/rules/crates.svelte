<script lang="ts">
	import { Copy, PackagePlus, Pencil, Plus, Trash2 } from '@lucide/svelte';
	import { toast } from 'svelte-sonner';
	import Pick from '$lib/components/pick.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { find, label, type Editor } from '$lib/classes';
	import { t } from '$lib/i18n';
	import {
		byClass,
		change,
		flag,
		fromPercent,
		isTrue,
		items,
		list,
		make,
		put,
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

	const KEY = 'ConfigOverrideSupplyCrateItems';
	const CRATE = 'SupplyCrateClassString';

	let crates = $derived(byClass(rules[KEY], CRATE));
	let used = $derived(new Set(crates.keys()));

	const set = (name: string, node: Node | null) =>
		onrules(KEY, change(rules[KEY], CRATE, name, node));

	const newSet = () =>
		make({
			MinNumItems: '1',
			MaxNumItems: '1',
			NumItemsPower: '1.0',
			SetWeight: '1.0',
			bItemsRandomWithoutReplacement: 'True',
			ItemEntries: []
		});
	const newEntry = (item: string) =>
		make({
			EntryWeight: '1.0',
			ItemClassStrings: list([quote(item)]),
			ItemsWeights: list(['1.0']),
			MinQuantity: '1.0',
			MaxQuantity: '1.0',
			MinQuality: '1.0',
			MaxQuality: '1.0',
			bForceBlueprint: 'False',
			ChanceToBeBlueprintOverride: '0.0'
		});
	/** `append` keeps what the game puts in the crate. */
	const start = (name: string, append: boolean) =>
		set(
			name,
			make({
				[CRATE]: quote(name),
				MinItemSets: '1',
				MaxItemSets: '1',
				NumItemSetsPower: '1.0',
				bSetsRandomWithoutReplacement: 'True',
				...(append ? { bAppendItemSets: 'True' } : {}),
				ItemSets: list([newSet()])
			})
		);

	const appends = (crate: Node) => isTrue(text(crate, 'bAppendItemSets'));
	const setsOf = (crate: Node) => items(crate, 'ItemSets');
	const entriesOf = (group: Node) => items(group, 'ItemEntries');
	const namesOf = (entry: Node) =>
		items(entry, 'ItemClassStrings').map((name) => unquote(write(name)));
	/** The game wants as many weights as items. */
	function putItems(entry: Node, names: string[], weights: Node[]): Node {
		const next = put(entry, 'ItemClassStrings', list(names.map(quote)));
		return put(next, 'ItemsWeights', list(names.map((_, index) => weights[index] ?? '1.0')));
	}

	const notes = (crate: Node | undefined) =>
		crate
			? [t(appends(crate) ? 'crates.added' : 'crates.replaced', { count: setsOf(crate).length })]
			: [];

	function copy(from: string, to: string) {
		set(to, put(crates.get(from)!, CRATE, quote(to)));
		toast.info(t('crates.copied', { name: label(find(classes.crates, to)) }));
	}
	/** Pairs of least and most: moving one takes the other with it. */
	function range(node: Node, min: string, max: string, key: string, value: string): Node {
		const next = put(node, key, value || '1');
		const other = key === min ? max : min;
		const wrong = +text(next, min) > +text(next, max);
		return wrong ? put(next, other, value || '1') : next;
	}
</script>

{#snippet between(
	title: string,
	about: string,
	node: Node,
	min: string,
	max: string,
	update: (node: Node) => void,
	step = '1'
)}
	<div class="flex items-end gap-1">
		{#each [min, max] as key, index (key)}
			<Number
				class="w-20"
				label={index === 0 ? title : t('crates.to')}
				about={index === 0 ? about : `${title}, ${about}`}
				{step}
				value={text(node, key)}
				{disabled}
				onchange={(value) => update(range(node, min, max, key, value))}
			/>
		{/each}
	</div>
{/snippet}

<ClassList kind="crates" classes={classes.crates} {used}>
	{#snippet row(item)}
		{@const name = item.class}
		{@const crate = crates.get(name)}
		{@const about = label(item)}
		<Fold {item} notes={notes(crate)} changed={!!crate} {disabled} onreset={() => set(name, null)}>
			{#if !crate}
				<p class="text-sm text-muted-foreground">{t('crates.normal')}</p>
				{#if !disabled}
					<div class="flex flex-wrap gap-2">
						<Button variant="outline" onclick={() => start(name, true)}>
							<PackagePlus />{t('crates.add')}
						</Button>
						<Button variant="outline" onclick={() => start(name, false)}>
							<Pencil />{t('crates.replace')}
						</Button>
					</div>
				{/if}
			{:else}
				{@const sets = setsOf(crate)}
				{@const putSet = (index: number, node: Node | null) =>
					set(name, put(crate, 'ItemSets', list(replaceAt(sets, index, node))))}
				<div class="flex flex-wrap items-end gap-3">
					<div class="w-full space-y-1 sm:w-72">
						<span class="block text-xs text-muted-foreground">{t('crates.mode')}</span>
						<Pick
							label="{t('crates.mode')}, {about}"
							value={appends(crate) ? 'add' : 'replace'}
							{disabled}
							options={[
								{ value: 'add', label: t('crates.mode_add') },
								{ value: 'replace', label: t('crates.mode_replace') }
							]}
							onchange={(value) =>
								set(name, put(crate, 'bAppendItemSets', value === 'add' ? 'True' : ''))}
						/>
					</div>
					{@render between(t('crates.sets'), about, crate, 'MinItemSets', 'MaxItemSets', (node) =>
						set(name, node)
					)}
				</div>
				<p class="text-xs text-muted-foreground">{t('crates.sets_help')}</p>
				{#each sets as group, index (index)}
					{@const entries = entriesOf(group)}
					{@const title = text(group, 'SetName') || t('crates.set', { number: index + 1 })}
					{@const putEntry = (at: number, node: Node | null) =>
						putSet(index, put(group, 'ItemEntries', list(replaceAt(entries, at, node))))}
					<section class="space-y-4 rounded-lg border bg-card p-4" aria-label={title}>
						<div class="flex flex-wrap items-end gap-3">
							<label class="min-w-0 flex-1 basis-48 space-y-1">
								<span class="block text-xs text-muted-foreground">{t('crates.set_name')}</span>
								<Input
									class="h-8"
									maxlength={60}
									placeholder={t('crates.set', { number: index + 1 })}
									value={text(group, 'SetName')}
									{disabled}
									oninput={(event) => {
										const value = event.currentTarget.value.replace(/[,()=]/g, '');
										putSet(index, put(group, 'SetName', value ? quote(value) : ''));
									}}
								/>
							</label>
							{@render between(
								t('crates.picks'),
								title,
								group,
								'MinNumItems',
								'MaxNumItems',
								(node) => putSet(index, node)
							)}
							<Number
								class="w-24"
								label={t('crates.weight')}
								about={title}
								value={text(group, 'SetWeight')}
								{disabled}
								onchange={(value) => putSet(index, put(group, 'SetWeight', value || '1.0'))}
							/>
							{#if !disabled}
								<Button
									variant="ghost"
									size="icon"
									class="h-8 w-8"
									title={t('crates.remove_set')}
									aria-label="{t('crates.remove_set')}: {title}"
									onclick={() => putSet(index, null)}
								>
									<Trash2 />
								</Button>
							{/if}
						</div>
						<ul class="space-y-3">
							{#each entries as entry, at (at)}
								{@const names = namesOf(entry)}
								{@const weights = items(entry, 'ItemsWeights')}
								{@const what = label(find(classes.items, names[0] ?? ''))}
								<li class="space-y-3 rounded-md border border-dashed p-3">
									<Chips
										{names}
										classes={classes.items}
										add={t('crates.or')}
										{disabled}
										onadd={(value) => putEntry(at, putItems(entry, [...names, value], weights))}
										onremove={(gone) =>
											putEntry(
												at,
												names.length === 1
													? null
													: putItems(
															entry,
															names.filter((_, other) => other !== gone),
															weights.filter((_, other) => other !== gone)
														)
											)}
									/>
									<div class="flex flex-wrap items-end gap-3">
										{@render between(
											t('crates.quantity'),
											what,
											entry,
											'MinQuantity',
											'MaxQuantity',
											(node) => putEntry(at, node)
										)}
										{@render between(
											t('crates.quality'),
											what,
											entry,
											'MinQuality',
											'MaxQuality',
											(node) => putEntry(at, node),
											'any'
										)}
										<Number
											class="w-28"
											label={t('crates.blueprint')}
											about={what}
											max={100}
											value={isTrue(text(entry, 'bForceBlueprint'))
												? '100'
												: toPercent(text(entry, 'ChanceToBeBlueprintOverride'))}
											{disabled}
											onchange={(value) =>
												putEntry(
													at,
													put(
														put(entry, 'bForceBlueprint', flag(+value >= 100)),
														'ChanceToBeBlueprintOverride',
														fromPercent(value) || '0.0'
													)
												)}
										/>
										<Number
											class="w-24"
											label={t('crates.weight')}
											about={what}
											value={text(entry, 'EntryWeight')}
											{disabled}
											onchange={(value) => putEntry(at, put(entry, 'EntryWeight', value || '1.0'))}
										/>
									</div>
								</li>
							{:else}
								<li class="text-xs text-amber-600 dark:text-amber-400">{t('crates.empty')}</li>
							{/each}
						</ul>
						{#if !disabled}
							<ClassPick
								class="h-8 w-fit"
								title={t('crates.add_item')}
								classes={classes.items}
								onpick={(value) =>
									putSet(index, put(group, 'ItemEntries', list([...entries, newEntry(value)])))}
							>
								<Plus />{t('crates.add_item')}
							</ClassPick>
						{/if}
					</section>
				{/each}
				{#if !disabled}
					<div class="flex flex-wrap gap-2">
						<Button
							variant="outline"
							onclick={() => set(name, put(crate, 'ItemSets', list([...sets, newSet()])))}
						>
							<Plus />{t('crates.add_set')}
						</Button>
						<ClassPick
							class="w-fit"
							title={t('crates.copy')}
							classes={classes.crates}
							onpick={(to) => copy(name, to)}
						>
							<Copy />{t('crates.copy')}
						</ClassPick>
					</div>
				{/if}
				<ToggleRow
					label={t('crates.once')}
					help={t('crates.once_help')}
					{disabled}
					bind:checked={
						() => isTrue(text(crate, 'bSetsRandomWithoutReplacement')),
						(on) => set(name, put(crate, 'bSetsRandomWithoutReplacement', flag(on)))
					}
				/>
				<p class="text-xs text-muted-foreground">{t('crates.help')}</p>
			{/if}
		</Fold>
	{/snippet}
</ClassList>
