<script lang="ts">
	import { ChartNoAxesColumn, Copy, SlidersHorizontal, Sparkles } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { api } from '$lib/api/client';
	import type { Catalog, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import SaveBar from '$lib/components/save-bar.svelte';
	import Section from '$lib/components/section.svelte';
	import SettingsList from '$lib/components/settings-list.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Menu from '$lib/components/ui/dropdown-menu';
	import { t, type Key } from '$lib/i18n';
	import { attempt, live, loadCatalog } from '$lib/live.svelte';
	import { presets, type Values } from '$lib/presets';
	import IniFile from './ini-file.svelte';
	import Options from './options.svelte';
	import StatsTable from './stats-table.svelte';

	let { server }: { server: Server } = $props();

	const VIEWS = ['form', 'stats', 'server', 'user', 'game'] as const;
	const NAMES = { user: 'GameUserSettings.ini', game: 'Game.ini' };

	let fileDirty = $state(false);
	// svelte-ignore state_referenced_locally
	let view = $state<(typeof VIEWS)[number]>(can('config.view', server.id) ? 'form' : 'server');
	let catalog = $state<Catalog | null>(null);
	let saved = $state<Values | null>(null);
	let values = $state<Values>({});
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
	let dirty = $derived(saved !== null && Object.keys(changes).length > 0);

	const path = $derived(`/servers/${server.id}/settings`);

	async function load() {
		[catalog, saved] = await Promise.all([loadCatalog(), api.get<Values>(path)]);
		values = { ...saved };
	}
	onMount(() => {
		if (view === 'form') void attempt(load);
	});

	async function save() {
		await attempt(async () => {
			saved = await api.patch<Values>(path, changes);
			values = { ...saved };
		}, t('common.saved'));
	}

	function change(key: string, value: string) {
		values[key] = value;
	}

	function applyPreset(id: string) {
		if (id === 'official') {
			// Official means that nothing else is multiplied.
			for (const key of Object.keys(presets.x2)) delete values[key];
		}
		Object.assign(values, presets[id]);
		toast.info(t('config.applied'));
	}

	async function copyFrom(id: string) {
		await attempt(async () => {
			values = await api.get<Values>(`/servers/${id}/settings`);
		}, t('config.applied'));
	}

	async function show(next: (typeof VIEWS)[number]) {
		if ((dirty || fileDirty) && !window.confirm(t('save.leave'))) return;
		view = next;
		fileDirty = false;
		// The files may have changed the settings, and the other way round.
		if (next === 'form' || next === 'stats') await attempt(load);
	}
</script>

<div class="space-y-6">
	<div class="flex flex-wrap items-center gap-2">
		{#each VIEWS.filter((id) => id === 'server' || can('config.view', server.id)) as id (id)}
			<Button
				variant={view === id ? 'secondary' : 'ghost'}
				size="sm"
				aria-pressed={view === id}
				class={id === 'user' || id === 'game' ? 'font-mono text-xs' : ''}
				onclick={() => show(id)}
			>
				{id === 'user' || id === 'game' ? NAMES[id] : t(`config.${id}`)}
			</Button>
		{/each}
	</div>
	{#if !editable && view !== 'server'}
		<p class="rounded-lg border p-3 text-sm text-muted-foreground">{t('config.read_only')}</p>
	{/if}

	{#if view === 'form' || view === 'stats'}
		{#if saved && catalog}
			<Section
				icon={view === 'form' ? SlidersHorizontal : ChartNoAxesColumn}
				title={t(`config.${view}`)}
				text={view === 'form' ? t('wizard.multipliers_help') : t('config.stats_text')}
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
		{/if}
		<SaveBar {dirty} onsave={save} ondiscard={() => (values = { ...saved })} />
	{:else if view === 'server'}
		<Options {server} bind:dirty={fileDirty} />
	{:else}
		{#key view}<IniFile {server} file={view} bind:dirty={fileDirty} />{/key}
	{/if}
</div>
