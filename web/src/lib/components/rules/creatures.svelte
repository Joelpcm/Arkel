<script lang="ts">
	import Pick from '$lib/components/pick.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { find, label, type Editor } from '$lib/classes';
	import { t, type Key } from '$lib/i18n';
	import { byClass, change, flag, make, put, quote, text, type Node } from '$lib/rules';
	import ClassList from './class-list.svelte';
	import ClassPick from './class-pick.svelte';
	import Fold from './fold.svelte';
	import Number from './number.svelte';

	let { rules, classes, disabled, onrules }: Editor = $props();

	const MULTIPLIERS = [
		'DinoClassDamageMultipliers',
		'DinoClassResistanceMultipliers',
		'TamedDinoClassDamageMultipliers',
		'TamedDinoClassResistanceMultipliers',
		'TamedDinoClassSpeedMultipliers',
		'TamedDinoClassStaminaMultipliers'
	];
	const SWAP = 'NPCReplacements';
	const WILD = 'PreventDinoTameClassNames';
	const SPAWN = 'DinoSpawnWeightMultipliers';

	let multipliers = $derived(
		Object.fromEntries(MULTIPLIERS.map((key) => [key, byClass(rules[key], 'ClassName')]))
	);
	let swaps = $derived(byClass(rules[SWAP], 'FromClassName'));
	let untamable = $derived(byClass(rules[WILD], 'ClassName'));
	let spawns = $derived(byClass(rules[SPAWN], 'DinoNameTag'));
	let used = $derived(
		new Set([
			...swaps.keys(),
			...untamable.keys(),
			...Object.values(multipliers).flatMap((map) => [...map.keys()]),
			...(classes.creatures ?? [])
				.filter((item) => item.tag && spawns.has(item.tag))
				.map((item) => item.class)
		])
	);

	const presence = (name: string) => {
		const swap = swaps.get(name);
		return !swap ? 'normal' : text(swap, 'ToClassName') ? 'swap' : 'none';
	};
	function replace(name: string, to: string | null) {
		const node = to === null ? null : make({ FromClassName: quote(name), ToClassName: quote(to) });
		onrules(SWAP, change(rules[SWAP], 'FromClassName', name, node));
	}
	/** Chosen to be replaced, but not yet by what. */
	let choosing = $state<string | null>(null);
	function choose(name: string, value: string) {
		choosing = value === 'swap' ? name : null;
		if (value !== 'swap') replace(name, value === 'none' ? '' : null);
	}
	function tamable(name: string, yes: boolean) {
		onrules(WILD, change(rules[WILD], 'ClassName', name, yes ? null : quote(name)));
	}
	function multiply(key: string, name: string, value: string) {
		const node = value ? make({ ClassName: quote(name), Multiplier: value }) : null;
		onrules(key, change(rules[key], 'ClassName', name, node));
	}
	function spawn(tag: string, changes: Record<string, string>) {
		let node: Node = spawns.get(tag) ?? make({ DinoNameTag: tag });
		for (const [key, value] of Object.entries(changes)) node = put(node, key, value);
		onrules(SPAWN, change(rules[SPAWN], 'DinoNameTag', tag, node.length > 1 ? node : null));
	}
	const percent = (value: string) =>
		value && globalThis.Number.isFinite(+value) ? String(+(+value * 100).toFixed(4)) : '';

	function reset(name: string, tag?: string) {
		replace(name, null);
		tamable(name, true);
		for (const key of MULTIPLIERS) if (multipliers[key].has(name)) multiply(key, name, '');
		if (tag) onrules(SPAWN, change(rules[SPAWN], 'DinoNameTag', tag, null));
	}

	function notes(name: string, tag?: string): string[] {
		const swap = swaps.get(name);
		const to = swap && text(swap, 'ToClassName');
		const weight = tag && text(spawns.get(tag) ?? '', 'SpawnWeightMultiplier');
		return [
			swap && !to && t('creatures.none'),
			to && `→ ${label(find(classes.creatures, to))}`,
			untamable.has(name) && t('creatures.untamable'),
			weight && `${t('creatures.weight')} ×${weight}`,
			...MULTIPLIERS.filter((key) => multipliers[key].has(name)).map(
				(key) =>
					`${t(`creatures.${key}` as Key)} ×${text(multipliers[key].get(name)!, 'Multiplier')}`
			)
		].filter((note) => typeof note === 'string' && note !== '') as string[];
	}
</script>

<ClassList classes={classes.creatures} {used}>
	{#snippet row(item)}
		{@const name = item.class}
		{@const tag = item.tag}
		{@const about = label(item)}
		<Fold
			{item}
			notes={notes(name, tag)}
			changed={used.has(name)}
			{disabled}
			onreset={() => reset(name, tag)}
		>
			<div class="grid gap-4 md:grid-cols-2">
				<div class="space-y-2">
					<p class="text-sm font-medium">{t('creatures.presence')}</p>
					<Pick
						label="{t('creatures.presence')}, {about}"
						value={choosing === name ? 'swap' : presence(name)}
						{disabled}
						onchange={(value) => choose(name, value)}
						options={(['normal', 'none', 'swap'] as const).map((value) => ({
							value,
							label: t(`creatures.presence_${value}`)
						}))}
					/>
					{#if choosing === name || presence(name) === 'swap'}
						<ClassPick
							title={t('creatures.swap')}
							classes={classes.creatures}
							value={text(swaps.get(name) ?? '', 'ToClassName')}
							{disabled}
							onpick={(to) => {
								choosing = null;
								replace(name, to);
							}}
						/>
					{/if}
					<p class="text-xs text-muted-foreground">{t('creatures.presence_help')}</p>
				</div>
				<ToggleRow
					label={t('creatures.tamable')}
					help={t('creatures.tamable_help')}
					{disabled}
					bind:checked={() => !untamable.has(name), (on) => tamable(name, on)}
				/>
			</div>
			<div>
				<p class="mb-2 text-sm font-medium">{t('creatures.multipliers')}</p>
				<div class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
					{#each MULTIPLIERS as key (key)}
						<Number
							class="w-full"
							label={t(`creatures.${key}` as Key)}
							{about}
							placeholder="1"
							value={text(multipliers[key].get(name) ?? '', 'Multiplier')}
							{disabled}
							onchange={(value) => multiply(key, name, value)}
						/>
					{/each}
				</div>
				<p class="mt-2 text-xs text-muted-foreground">{t('creatures.multipliers_help')}</p>
			</div>
			<div>
				<p class="mb-2 text-sm font-medium">{t('creatures.spawn')}</p>
				{#if tag}
					{@const spawned = spawns.get(tag) ?? ''}
					<div class="flex flex-wrap gap-3">
						<Number
							label={t('creatures.weight')}
							{about}
							placeholder="1"
							value={text(spawned, 'SpawnWeightMultiplier')}
							{disabled}
							onchange={(value) => spawn(tag, { SpawnWeightMultiplier: value })}
						/>
						<Number
							class="w-40"
							label={t('creatures.limit')}
							{about}
							max={100}
							value={percent(text(spawned, 'SpawnLimitPercentage'))}
							{disabled}
							onchange={(value) =>
								spawn(tag, {
									OverrideSpawnLimitPercentage: value ? flag(true) : '',
									SpawnLimitPercentage: value ? String(+(+value / 100).toFixed(6)) : ''
								})}
						/>
					</div>
					<p class="mt-2 text-xs text-muted-foreground">
						{t('creatures.spawn_help', { tag })}
					</p>
				{:else}
					<p class="text-xs text-muted-foreground">{t('creatures.no_tag')}</p>
				{/if}
			</div>
		</Fold>
	{/snippet}
</ClassList>
