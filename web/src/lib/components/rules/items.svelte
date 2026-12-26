<script lang="ts">
	import { Plus, Trash2 } from '@lucide/svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { label, type Editor } from '$lib/classes';
	import { t } from '$lib/i18n';
	import {
		byClass,
		change,
		flag,
		get,
		isTrue,
		items,
		list,
		make,
		put,
		quote,
		text,
		type Node
	} from '$lib/rules';
	import ClassList from './class-list.svelte';
	import ClassPick from './class-pick.svelte';
	import Fold from './fold.svelte';
	import Number from './number.svelte';

	let { rules, classes, disabled, onrules }: Editor = $props();

	const HARVEST = 'HarvestResourceItemAmountClassMultipliers';
	const STACK = 'ConfigOverrideItemMaxQuantity';
	const RECIPE = 'ConfigOverrideItemCraftingCosts';
	const PARTS = 'BaseCraftingResourceRequirements';
	const PART = 'ResourceItemTypeString';

	let harvests = $derived(byClass(rules[HARVEST], 'ClassName'));
	let stacks = $derived(byClass(rules[STACK], 'ItemClassString'));
	let recipes = $derived(byClass(rules[RECIPE], 'ItemClassString'));
	let used = $derived(new Set([...harvests.keys(), ...stacks.keys(), ...recipes.keys()]));

	function harvest(name: string, value: string) {
		const node = value ? make({ ClassName: quote(name), Multiplier: value }) : null;
		onrules(HARVEST, change(rules[HARVEST], 'ClassName', name, node));
	}
	const stackOf = (name: string) => get(stacks.get(name) ?? '', 'Quantity') ?? '';
	function stack(name: string, key: string, value: string) {
		// Who writes 1000 wants 1000, whatever the general setting says.
		const old = stacks.has(name) ? stackOf(name) : make({ bIgnoreMultiplier: 'True' });
		const quantity = put(old, key, value);
		const node = text(quantity, 'MaxItemQuantity')
			? put(make({ ItemClassString: quote(name) }), 'Quantity', quantity)
			: null;
		onrules(STACK, change(rules[STACK], 'ItemClassString', name, node));
	}
	const partsOf = (name: string) => items(recipes.get(name) ?? '', PARTS);
	function recipe(name: string, parts: Node[] | null) {
		const old = recipes.get(name) ?? make({ ItemClassString: quote(name) });
		const node = parts ? put(old, PARTS, list(parts)) : null;
		onrules(RECIPE, change(rules[RECIPE], 'ItemClassString', name, node));
	}
	const part = (name: string) =>
		make({
			[PART]: quote(name),
			BaseResourceRequirement: '1',
			bCraftingRequireExactResourceType: 'False'
		});

	function reset(name: string) {
		harvest(name, '');
		onrules(STACK, change(rules[STACK], 'ItemClassString', name, null));
		recipe(name, null);
	}
	function notes(name: string): string[] {
		const found = [];
		if (harvests.has(name)) {
			found.push(`${t('items.harvest')} ×${text(harvests.get(name)!, 'Multiplier')}`);
		}
		if (stacks.has(name)) {
			found.push(`${t('items.stack')}: ${text(stackOf(name), 'MaxItemQuantity')}`);
		}
		if (recipes.has(name)) found.push(t('items.recipe'));
		return found;
	}
</script>

<ClassList kind="items" classes={classes.items} {used} by="group" start="Resource">
	{#snippet row(item)}
		{@const name = item.class}
		{@const about = label(item)}
		<Fold
			{item}
			notes={notes(name)}
			changed={used.has(name)}
			{disabled}
			onreset={() => reset(name)}
		>
			<div class="grid gap-4 md:grid-cols-2">
				<div class="space-y-2">
					<Number
						class="w-full"
						label={t('items.harvest_long')}
						{about}
						placeholder="1"
						value={text(harvests.get(name) ?? '', 'Multiplier')}
						{disabled}
						onchange={(value) => harvest(name, value)}
					/>
					<p class="text-xs text-muted-foreground">{t('items.harvest_help')}</p>
				</div>
				<div class="space-y-2">
					<Number
						class="w-full"
						label={t('items.stack_long')}
						{about}
						step="1"
						min={1}
						value={text(stackOf(name), 'MaxItemQuantity')}
						{disabled}
						onchange={(value) => stack(name, 'MaxItemQuantity', value)}
					/>
					<p class="text-xs text-muted-foreground">{t('items.stack_help')}</p>
				</div>
			</div>
			{#if stacks.has(name)}
				<ToggleRow
					label={t('items.exact_stack')}
					help={t('items.exact_stack_help')}
					{disabled}
					bind:checked={
						() => isTrue(text(stackOf(name), 'bIgnoreMultiplier')),
						(on) => stack(name, 'bIgnoreMultiplier', flag(on))
					}
				/>
			{/if}
			<div class="space-y-3">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<p class="text-sm font-medium">{t('items.recipe_long')}</p>
					{#if recipes.has(name) && !disabled}
						<Button variant="ghost" size="sm" onclick={() => recipe(name, null)}>
							{t('items.recipe_reset')}
						</Button>
					{/if}
				</div>
				{#if recipes.has(name)}
					<ul class="space-y-2">
						{#each partsOf(name) as ingredient, index (index)}
							{@const update = (key: string, value: string) =>
								recipe(
									name,
									partsOf(name).map((old, at) => (at === index ? put(old, key, value) : old))
								)}
							<li class="flex flex-wrap items-end gap-2">
								<div class="min-w-0 flex-1 basis-52">
									<ClassPick
										title={t('items.ingredient')}
										classes={classes.items}
										value={text(ingredient, PART)}
										{disabled}
										onpick={(value) => update(PART, quote(value))}
									/>
								</div>
								<Number
									class="w-24"
									label={t('items.amount')}
									{about}
									value={text(ingredient, 'BaseResourceRequirement')}
									{disabled}
									onchange={(value) => update('BaseResourceRequirement', value || '1')}
								/>
								<Button
									variant="ghost"
									size="icon"
									{disabled}
									title={t('items.remove')}
									aria-label={t('items.remove')}
									onclick={() =>
										recipe(
											name,
											partsOf(name).filter((_, at) => at !== index)
										)}
								>
									<Trash2 />
								</Button>
							</li>
						{:else}
							<li class="text-xs text-amber-600 dark:text-amber-400">{t('items.free')}</li>
						{/each}
					</ul>
				{:else}
					<p class="text-xs text-muted-foreground">{t('items.recipe_help')}</p>
				{/if}
				{#if !disabled}
					<ClassPick
						class="w-fit"
						title={t('items.add')}
						classes={classes.items}
						onpick={(value) => recipe(name, [...partsOf(name), part(value)])}
					>
						<Plus />{t('items.add')}
					</ClassPick>
				{/if}
			</div>
		</Fold>
	{/snippet}
</ClassList>
