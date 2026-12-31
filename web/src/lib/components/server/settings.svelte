<script lang="ts">
	import {
		Bone,
		ChartNoAxesColumn,
		Copy,
		Gem,
		LayoutTemplate,
		Lightbulb,
		Package,
		PawPrint,
		SlidersHorizontal,
		Sparkles,
		TrendingUp
	} from '@lucide/svelte';
	import { onMount, setContext } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { api } from '$lib/api/client';
	import type { Catalog, GameClasses, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Areas from '$lib/components/rules/areas.svelte';
	import Crates from '$lib/components/rules/crates.svelte';
	import Creatures from '$lib/components/rules/creatures.svelte';
	import Engrams from '$lib/components/rules/engrams.svelte';
	import Items from '$lib/components/rules/items.svelte';
	import Levels from '$lib/components/rules/levels.svelte';
	import SaveBar from '$lib/components/save-bar.svelte';
	import Section from '$lib/components/section.svelte';
	import SettingsList from '$lib/components/settings-list.svelte';
	import SideMenu from '$lib/components/side-menu.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Menu from '$lib/components/ui/dropdown-menu';
	import { t, type Key } from '$lib/i18n';
	import { attempt, live, loadCatalog, mapName } from '$lib/live.svelte';
	import { invalid } from '$lib/limits';
	import { presets, RATES, type Values } from '$lib/presets';
	import { difference, type Rules } from '$lib/rules';
	import Extras from './extras.svelte';
	import IniFile from './ini-file.svelte';
	import Options from './options.svelte';
	import Versions from './versions.svelte';
	import TemplatesDialog from './templates-dialog.svelte';
	import StatsTable from './stats-table.svelte';

	let { server }: { server: Server } = $props();

	/** Lists of the game, each with its editor. */
	const EDITORS = {
		levels: { icon: TrendingUp, editor: Levels },
		engrams: { icon: Lightbulb, editor: Engrams },
		creatures: { icon: Bone, editor: Creatures },
		areas: { icon: PawPrint, editor: Areas },
		items: { icon: Gem, editor: Items },
		crates: { icon: Package, editor: Crates }
	};
	type EditorName = keyof typeof EDITORS;
	const LISTS = Object.keys(EDITORS) as EditorName[];
	const FORMS = ['form', 'stats', ...LISTS] as const;
	type View = (typeof FORMS)[number] | 'server' | 'extras' | 'versions' | 'user' | 'game';
	const GROUPS = {
		game: ['form', 'stats', 'levels'],
		creatures: ['creatures', 'areas'],
		items: ['engrams', 'items', 'crates'],
		server: ['server'],
		advanced: ['extras', 'versions', 'user', 'game']
	} satisfies Record<string, View[]>;
	const isForm = (id: View): id is (typeof FORMS)[number] =>
		(FORMS as readonly View[]).includes(id);
	const NAMES = { user: 'GameUserSettings.ini', game: 'Game.ini' };

	// The lists put first what belongs to this map.
	setContext('map', () => mapName(server.map));

	let templating = $state(false);
	let fileDirty = $state(false);
	// svelte-ignore state_referenced_locally
	let view = $state<View>(can('config.view', server.id) ? 'form' : 'server');
	let catalog = $state<Catalog | null>(null);
	let saved = $state<Values | null>(null);
	let values = $state<Values>({});
	let savedRules = $state.raw<Rules>({});
	let rules = $state.raw<Rules>({});
	let classes = $state.raw<GameClasses>({});
	let editable = $derived(can('config.edit', server.id));
	let others = $derived(
		live.servers.filter((other) => other.id !== server.id && can('config.view', other.id))
	);

	/** Only what is different from the saved values, with null to go back. */
	let changes = $derived.by(() => {
		const before = saved ?? {};
		const result: Record<string, string | null> = {};
		for (const key of new Set([...Object.keys(before), ...Object.keys(values)])) {
			const value = values[key] ?? '';
			if (value !== (before[key] ?? '')) result[key] = value || null;
		}
		return result;
	});
	let ruleChanges = $derived(difference(savedRules, rules));
	/** Only what is being changed: an old value the game took is left alone. */
	let wrong = $derived(catalog ? invalid(changes as Values, catalog.settings) : []);
	let dirty = $derived(
		saved !== null && Object.keys(changes).length + Object.keys(ruleChanges).length > 0
	);
	let groups = $derived(
		(Object.keys(GROUPS) as (keyof typeof GROUPS)[])
			.filter((group) => group === 'server' || can('config.view', server.id))
			.map((group) => ({
				name: t(`config.group.${group}`),
				views: GROUPS[group].map((id: View) => {
					const mono = id === 'user' || id === 'game';
					return { value: id, mono, label: mono ? NAMES[id] : t(`config.${id}`) };
				})
			}))
	);

	const base = $derived(`/servers/${server.id}`);

	async function load() {
		[catalog, saved, savedRules, classes] = await Promise.all([
			loadCatalog(),
			api.get<Values>(`${base}/settings`),
			api.get<Rules>(`${base}/rules`),
			api.get<GameClasses>(`${base}/classes`)
		]);
		values = { ...saved };
		rules = savedRules;
	}
	onMount(() => {
		if (view === 'form') void attempt(load);
	});

	async function save() {
		await attempt(async () => {
			// One after the other: both change the same files.
			if (Object.keys(ruleChanges).length > 0) {
				savedRules = await api.patch<Rules>(`${base}/rules`, ruleChanges);
				rules = savedRules;
			}
			if (Object.keys(changes).length > 0) {
				saved = await api.patch<Values>(`${base}/settings`, changes);
				values = { ...saved };
			}
		}, t('common.saved'));
	}

	function change(key: string, value: string) {
		values[key] = value;
	}

	function applyPreset(id: string) {
		if (id !== 'solo') {
			// Rates replace the ones there were: official means nothing else is multiplied.
			for (const key of RATES) delete values[key];
		}
		Object.assign(values, presets[id]);
		toast.info(t('config.applied'));
	}

	async function copyFrom(id: string) {
		await attempt(async () => {
			[values, rules] = await Promise.all([
				api.get<Values>(`/servers/${id}/settings`),
				api.get<Rules>(`/servers/${id}/rules`)
			]);
		}, t('config.applied'));
	}

	async function show(next: View) {
		// The forms are saved together.
		const together = isForm(view) && isForm(next);
		if (!together && (dirty || fileDirty) && !window.confirm(t('save.leave'))) return;
		view = next;
		fileDirty = false;
		// The files may have changed the settings, and the other way round.
		if (!together && isForm(next)) await attempt(load);
	}
	function discard() {
		values = { ...saved };
		rules = savedRules;
	}
</script>

{#snippet templates()}
	{#if editable}
		<Button variant="outline" size="sm" onclick={() => (templating = true)}>
			<LayoutTemplate />{t('templates.title')}
		</Button>
	{/if}
{/snippet}

<SideMenu label={t('server.settings')} {groups} {view} onchange={(next) => show(next as View)}>
	{#if !editable && view !== 'server'}
		<p class="rounded-lg border p-3 text-sm text-muted-foreground">{t('config.read_only')}</p>
	{/if}

	{#if isForm(view)}
		{#if saved && catalog && (view === 'form' || view === 'stats')}
			<Section
				icon={view === 'form' ? SlidersHorizontal : ChartNoAxesColumn}
				title={t(`config.${view}`)}
				text={view === 'form' ? t('wizard.multipliers_help') : t('config.stats_text')}
				actions={templates}
			>
				{#if view === 'form'}
					{#if editable}
						<div class="mb-4 flex flex-wrap gap-2">
							<Menu.Root>
								<Menu.Trigger>
									{#snippet child({ props })}
										<Button variant="outline" size="sm" {...props}>
											<Sparkles />{t('config.preset')}
										</Button>
									{/snippet}
								</Menu.Trigger>
								<Menu.Content align="start">
									{#each Object.keys(presets) as id (id)}
										<Menu.Item onclick={() => applyPreset(id)}>
											{t(`preset.${id}` as Key)}
										</Menu.Item>
									{/each}
								</Menu.Content>
							</Menu.Root>
							{#if others.length}
								<Menu.Root>
									<Menu.Trigger>
										{#snippet child({ props })}
											<Button variant="outline" size="sm" {...props}>
												<Copy />{t('config.copy')}
											</Button>
										{/snippet}
									</Menu.Trigger>
									<Menu.Content align="start">
										{#each others as other (other.id)}
											<Menu.Item onclick={() => copyFrom(other.id)}>{other.name}</Menu.Item>
										{/each}
									</Menu.Content>
								</Menu.Root>
							{/if}
						</div>
					{/if}
					<SettingsList
						settings={catalog.settings}
						{values}
						disabled={!editable}
						onchange={change}
					/>
				{:else}
					<StatsTable {values} disabled={!editable} onchange={change} />
				{/if}
			</Section>
		{:else if saved && view in EDITORS}
			{@const name = view as EditorName}
			{@const { icon, editor: Editor } = EDITORS[name]}
			<Section
				{icon}
				title={t(`config.${name}`)}
				text={t(`config.${name}_text`)}
				actions={templates}
			>
				{#key saved}
					<Editor
						{rules}
						{values}
						{classes}
						disabled={!editable}
						onrules={(key, lines) => (rules = { ...rules, [key]: lines })}
						onchange={change}
					/>
				{/key}
			</Section>
		{/if}
		<SaveBar
			{dirty}
			blocked={wrong.length ? t('limits.blocked') : ''}
			onsave={save}
			ondiscard={discard}
		/>
	{:else if view === 'server'}
		<Options {server} bind:dirty={fileDirty} />
	{:else if view === 'extras'}
		<Extras {server} bind:dirty={fileDirty} />
	{:else if view === 'versions'}
		<Versions {server} />
	{:else}
		{#key view}<IniFile {server} file={view} bind:dirty={fileDirty} />{/key}
	{/if}
</SideMenu>

{#if templating && isForm(view)}
	<TemplatesDialog
		current={{ values, rules }}
		part={view}
		{classes}
		onapply={(next) => {
			values = { ...next.values };
			rules = next.rules;
			templating = false;
			toast.info(t(dirty ? 'config.applied' : 'templates.same'));
		}}
		onclose={() => (templating = false)}
	/>
{/if}
