<script lang="ts">
	import { ArrowLeft, ArrowRight, Check, Plus, Puzzle, Shield, Swords } from '@lucide/svelte';
	import { onMount, tick } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { api } from '$lib/api/client';
	import type { Catalog, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import Field from '$lib/components/field.svelte';
	import MapArt from '$lib/components/map-art.svelte';
	import MapMod from '$lib/components/mods/map-mod.svelte';
	import Page from '$lib/components/page.svelte';
	import PageHeader from '$lib/components/page-header.svelte';
	import Pick from '$lib/components/pick.svelte';
	import SettingRow from '$lib/components/setting-row.svelte';
	import SettingsList from '$lib/components/settings-list.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import {
		backupOptions,
		cpuOptions,
		memoryOptions,
		newBackupTask,
		playerOptions,
		USUAL_BACKUPS
	} from '$lib/components/server/choices';
	import StatsTable from '$lib/components/server/stats-table.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import { Input } from '$lib/components/ui/input';
	import { bytes } from '$lib/format';
	import { language, t, type Key } from '$lib/i18n';
	import { invalid, nameOf } from '$lib/limits';
	import { attempt, live, loadCatalog, mapName } from '$lib/live.svelte';
	import { MAIN_MULTIPLIERS, presets, type Values } from '$lib/presets';

	const STEPS = ['map', 'basics', 'style', 'advanced', 'review'] as const;
	const NEEDED = 11 * 1024 ** 3;

	let step = $state(0);
	let catalog = $state<Catalog | null>(null);
	let sending = $state(false);

	let map = $state('TheIsland');
	let mapMod = $state<number | null>(null);
	/** The map comes from a mod. */
	let custom = $state(false);
	let name = $state('');
	let joinPassword = $state('');
	let cluster = $state('');
	let adminPassword = $state('');
	let players = $state('20');
	let memory = $state('0');
	let cpu = $state('0');
	let crossplay = $state(true);
	let autoStart = $state(true);
	let autoRestart = $state(true);
	let startNow = $state(true);
	/** How often the world is copied. */
	let backups = $state(can('tasks.edit') ? USUAL_BACKUPS : '');
	let preset = $state('official');
	let settings = $state<Values>({ ...presets.official, ServerPVE: 'True' });

	let pve = $derived(settings.ServerPVE === 'True');
	let main = $derived(
		MAIN_MULTIPLIERS.map((key) => catalog?.settings.find((setting) => setting.key === key)).filter(
			(setting) => setting !== undefined
		)
	);
	let changed = $derived(Object.values(settings).filter(Boolean).length);
	let wrong = $derived(catalog ? invalid(settings, catalog.settings) : []);
	let lowMemory = $derived(!!live.game && live.game.memory_free < NEEDED);

	onMount(() => {
		void attempt(async () => (catalog = await loadCatalog()));
	});

	function choosePreset(id: string) {
		// What the previous preset set goes away; what the person set stays.
		for (const [key, value] of Object.entries(presets[preset])) {
			if (settings[key] === value) delete settings[key];
		}
		preset = id;
		Object.assign(settings, presets[id]);
	}

	let steps = $state<HTMLElement>();
	async function go(to: number) {
		step = to;
		// The button is at the end of a long page.
		await tick();
		steps?.scrollIntoView({ block: 'center' });
	}

	function next(event: SubmitEvent) {
		event.preventDefault();
		if (step >= 2 && wrong.length > 0) {
			const names = wrong.map((key) => nameOf(key, catalog?.settings ?? []));
			toast.error(t('limits.fix', { names: names.join(', ') }));
			return;
		}
		if (step < STEPS.length - 1) void go(step + 1);
		else void create();
	}

	async function create() {
		sending = true;
		await attempt(async () => {
			const values = Object.fromEntries(Object.entries(settings).filter(([, value]) => value));
			const server = await api.post<Server>('/servers', {
				name,
				map,
				map_mod: custom ? mapMod : null,
				max_players: Number(players),
				join_password: joinPassword,
				admin_password: adminPassword,
				memory_mb: Number(memory),
				cpu_limit: Number(cpu),
				crossplay,
				auto_start: autoStart,
				auto_restart: autoRestart,
				language: language.current,
				cluster: cluster || null,
				settings: values
			});
			if (backups) {
				await attempt(() => api.post(`/servers/${server.id}/tasks`, newBackupTask(backups)));
			}
			if (startNow) await attempt(() => api.post(`/servers/${server.id}/start`));
			await goto(`/servers/${server.id}`);
		});
		sending = false;
	}
</script>

{#snippet choice(
	selected: boolean,
	choose: () => void,
	title: string,
	text: string,
	Icon?: typeof Plus
)}
	<button
		type="button"
		onclick={choose}
		aria-pressed={selected}
		class="flex items-start gap-3 rounded-xl border-2 p-4 text-left transition-colors {selected
			? 'border-teal-500 bg-teal-500/10'
			: 'hover:border-teal-500/40'}"
	>
		{#if Icon}<Icon class="mt-0.5 h-5 w-5 shrink-0 text-teal-600 dark:text-teal-400" />{/if}
		<span class="min-w-0">
			<span class="block font-semibold">{title}</span>
			{#if text}<span class="block text-xs text-muted-foreground">{text}</span>{/if}
		</span>
	</button>
{/snippet}

<Page>
	<PageHeader icon={Plus} title={t('wizard.title')} subtitle={t('wizard.subtitle')} />

	<ol bind:this={steps} class="flex flex-wrap gap-x-2 gap-y-3">
		{#each STEPS as id, index (id)}
			<li class="flex items-center gap-2">
				<button
					type="button"
					class="flex items-center gap-2 text-sm disabled:cursor-default {index === step
						? 'font-semibold'
						: 'text-muted-foreground'}"
					disabled={index >= step}
					aria-current={index === step ? 'step' : undefined}
					onclick={() => go(index)}
				>
					<span
						class="flex h-7 w-7 items-center justify-center rounded-full border text-xs {index <=
						step
							? 'border-teal-500 bg-teal-500/15 text-teal-700 dark:text-teal-300'
							: ''}"
					>
						{#if index < step}<Check class="h-3.5 w-3.5" />{:else}{index + 1}{/if}
					</span>
					<span class={index === step ? '' : 'hidden sm:inline'}>{t(`wizard.${id}` as Key)}</span>
				</button>
				{#if index < STEPS.length - 1}<span class="h-px w-4 bg-border sm:w-8"></span>{/if}
			</li>
		{/each}
	</ol>

	<form onsubmit={next} class="max-w-5xl">
		<Card.Root class="shadow-lg">
			<Card.Content class="space-y-6">
				{#if step === 0}
					<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
						{#each catalog?.maps ?? [] as item (item.id)}
							<button
								type="button"
								aria-pressed={!custom && map === item.id}
								class="overflow-hidden rounded-xl border-2 text-left transition-colors {!custom &&
								map === item.id
									? 'border-teal-500 bg-teal-500/10'
									: 'hover:border-teal-500/40'}"
								onclick={() => {
									custom = false;
									map = item.id;
								}}
							>
								<span class="block h-20"><MapArt map={item.id} /></span>
								<span class="block px-4 py-2 font-semibold">{item.name}</span>
							</button>
						{/each}
						{@render choice(
							custom,
							() => {
								if (!custom) map = '';
								custom = true;
							},
							t('mods.other_map'),
							'',
							Puzzle
						)}
					</div>
					{#if custom}<MapMod bind:map bind:mod={mapMod} />{/if}
				{:else if step === 1}
					<div class="grid gap-6 md:grid-cols-2">
						<Field id="name" label={t('options.name')} help={t('options.name_help')}>
							<Input
								id="name"
								bind:value={name}
								required
								maxlength={63}
								placeholder={mapName(map)}
							/>
						</Field>
						{#if live.clusters.length > 0 && can('clusters.edit')}
							<Field id="cluster" label={t('clusters.one')} help={t('clusters.pick_help')}>
								<Pick
									id="cluster"
									bind:value={cluster}
									options={[
										{ value: '', label: t('clusters.none_picked') },
										...live.clusters.map(({ id, name }) => ({ value: id, label: name }))
									]}
								/>
							</Field>
						{/if}
						<Field id="players" label={t('options.max_players')}>
							<Pick id="players" bind:value={players} options={playerOptions(Number(players))} />
						</Field>
						<Field
							id="join"
							label={t('options.join_password')}
							help={t('options.join_password_help')}
						>
							<Input id="join" bind:value={joinPassword} maxlength={64} autocomplete="off" />
						</Field>
						<Field id="admin" label={t('options.admin_password')} help={t('wizard.admin_auto')}>
							<Input
								id="admin"
								bind:value={adminPassword}
								minlength={8}
								maxlength={64}
								autocomplete="off"
							/>
						</Field>
					</div>
					<ToggleRow
						label={t('options.crossplay')}
						help={t('options.crossplay_help')}
						bind:checked={crossplay}
					/>
				{:else if step === 2}
					<div class="grid gap-3 sm:grid-cols-2">
						{@render choice(
							pve,
							() => (settings.ServerPVE = 'True'),
							t('wizard.pve'),
							t('wizard.pve_text'),
							Shield
						)}
						{@render choice(
							!pve,
							() => (settings.ServerPVE = 'False'),
							t('wizard.pvp'),
							t('wizard.pvp_text'),
							Swords
						)}
					</div>
					<div class="space-y-3">
						<h3 class="font-semibold">{t('wizard.preset')}</h3>
						<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
							{#each Object.keys(presets) as id (id)}
								{@render choice(
									preset === id,
									() => choosePreset(id),
									t(`preset.${id}` as Key),
									t(id.startsWith('x') ? 'preset.times_text' : (`preset.${id}_text` as Key))
								)}
							{/each}
						</div>
					</div>
					<div>
						<h3 class="font-semibold">{t('wizard.multipliers')}</h3>
						<p class="text-sm text-muted-foreground">{t('wizard.multipliers_help')}</p>
						<div class="mt-2 divide-y">
							{#each main as setting (setting.key)}
								<SettingRow
									{setting}
									value={settings[setting.key] ?? ''}
									onchange={(value) => (settings[setting.key] = value)}
								/>
							{/each}
						</div>
					</div>
				{:else if step === 3}
					<p class="text-sm text-muted-foreground">{t('wizard.advanced_text')}</p>
					<div class="grid gap-4 md:grid-cols-2">
						<Field id="memory" label={t('options.memory')} help={t('options.memory_help')}>
							<Pick id="memory" bind:value={memory} options={memoryOptions(Number(memory))} />
						</Field>
						<Field id="cpu" label={t('options.cpu')} help={t('options.cpu_help')}>
							<Pick
								id="cpu"
								bind:value={cpu}
								options={cpuOptions(Number(cpu), live.game?.cpus ?? 1)}
							/>
						</Field>
						{#if can('tasks.edit')}
							<Field id="backups" label={t('backups.auto')} help={t('wizard.backups_help')}>
								<Pick id="backups" bind:value={backups} options={backupOptions(backups)} />
							</Field>
						{/if}
						<div class="space-y-3 md:col-span-2">
							<ToggleRow
								label={t('options.auto_start')}
								help={t('options.auto_start_help')}
								bind:checked={autoStart}
							/>
							<ToggleRow
								label={t('options.auto_restart')}
								help={t('options.auto_restart_help')}
								bind:checked={autoRestart}
							/>
						</div>
					</div>
					<SettingsList
						settings={catalog?.settings ?? []}
						values={settings}
						onchange={(key, value) => (settings[key] = value)}
					/>
					<div class="space-y-3 border-t pt-6">
						<div>
							<h3 class="font-semibold">{t('config.stats')}</h3>
							<p class="text-sm text-muted-foreground">{t('config.stats_text')}</p>
						</div>
						<StatsTable
							values={settings}
							disabled={false}
							onchange={(key, value) => (settings[key] = value)}
						/>
					</div>
				{:else}
					<dl class="grid gap-x-8 gap-y-4 sm:grid-cols-2">
						{#each [[t('options.name'), name], [t('server.map'), mapName(map)], [t('options.max_players'), players], ['PvE / PvP', pve ? t('wizard.pve') : t('wizard.pvp')], [t('wizard.preset'), t(`preset.${preset}` as Key)], [t('wizard.settings_count'), changed ? String(changed) : t('wizard.none')], [t('options.join_password'), joinPassword || t('wizard.none')], [t('options.admin_password'), adminPassword || t('wizard.generated')], [t('options.memory'), memoryOptions(Number(memory)).find((option) => option.value === memory)?.label ?? ''], [t('options.cpu'), cpuOptions(Number(cpu), live.game?.cpus ?? 1).find((option) => option.value === cpu)?.label ?? ''], [t('backups.auto'), backupOptions(backups).find((option) => option.value === backups)?.label ?? ''], [t('server.port'), t('wizard.auto')]] as [label, value] (label)}
							<div class="flex justify-between gap-4 border-b pb-2 text-sm">
								<dt class="text-muted-foreground">{label}</dt>
								<dd class="truncate font-medium">{value}</dd>
							</div>
						{/each}
					</dl>
					{#if live.game && !live.game.installed}
						<p class="rounded-lg border border-teal-500/30 bg-teal-500/5 p-4 text-sm">
							{t('wizard.will_download')}
						</p>
					{/if}
					{#if lowMemory && live.game}
						<p class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-4 text-sm">
							{t('wizard.low_memory', { free: bytes(live.game.memory_free) })}
						</p>
					{/if}
					<ToggleRow label={t('wizard.start_now')} bind:checked={startNow} />
				{/if}
			</Card.Content>
			<Card.Footer class="justify-between border-t pt-6">
				<Button
					type="button"
					variant="ghost"
					disabled={step === 0 || sending}
					onclick={() => go(step - 1)}
				>
					<ArrowLeft />{t('common.back')}
				</Button>
				<Button type="submit" disabled={sending || !catalog}>
					{#if step < STEPS.length - 1}
						{t('common.next')}<ArrowRight />
					{:else}
						<Check />{t('wizard.create')}
					{/if}
				</Button>
			</Card.Footer>
		</Card.Root>
	</form>
</Page>
