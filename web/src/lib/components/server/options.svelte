<script lang="ts">
	import { Eye, KeyRound, Power, Settings, Tag } from '@lucide/svelte';
	import { onMount } from 'svelte';
	import { api } from '$lib/api/client';
	import type { Catalog, Server } from '$lib/api/types';
	import { can } from '$lib/auth.svelte';
	import CopyButton from '$lib/components/copy-button.svelte';
	import Field from '$lib/components/field.svelte';
	import MapMod from '$lib/components/mods/map-mod.svelte';
	import Pick from '$lib/components/pick.svelte';
	import SaveBar from '$lib/components/save-bar.svelte';
	import Section from '$lib/components/section.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { t } from '$lib/i18n';
	import { attempt, live, loadCatalog } from '$lib/live.svelte';
	import { cpuOptions, memoryOptions, playerOptions, START_ARGS } from './choices';

	let { server, dirty = $bindable(false) }: { server: Server; dirty?: boolean } = $props();

	const read = (from: Server) => ({
		name: from.name,
		map: from.map,
		map_mod: from.map_mod,
		max_players: from.max_players,
		game_port: from.game_port,
		memory_mb: from.memory_mb,
		cpu_limit: from.cpu_limit,
		battleye: from.battleye,
		crossplay: from.crossplay,
		auto_start: from.auto_start,
		auto_restart: from.auto_restart,
		language: from.language,
		extra_args: [...from.extra_args].sort()
	});

	// Edited apart from the live copy, which changes every few seconds.
	// svelte-ignore state_referenced_locally
	let form = $state(read(server));
	/** Option of the list for the maps of mods. */
	const OTHER = '*';
	// svelte-ignore state_referenced_locally
	let custom = $state(server.map_mod !== null);
	$effect(() => {
		dirty = JSON.stringify(form) !== JSON.stringify(read(server));
	});
	let catalog = $state<Catalog | null>(null);
	let passwords = $state<{ admin: string; join: string } | null>(null);
	let saved = $state({ admin: '', join: '' });
	let editable = $derived(can('servers.edit', server.id));

	onMount(() => {
		void attempt(async () => (catalog = await loadCatalog()));
	});

	async function save() {
		await attempt(
			() => api.patch(`/servers/${server.id}`, $state.snapshot(form)),
			t('common.saved')
		);
	}

	async function reveal() {
		await attempt(async () => {
			saved = await api.get<{ admin: string; join: string }>(`/servers/${server.id}/passwords`);
			passwords = { ...saved };
		});
	}

	async function savePasswords(event: SubmitEvent) {
		event.preventDefault();
		const values = { ...passwords! };
		if (
			await attempt(() => api.put(`/servers/${server.id}/passwords`, values), t('common.saved'))
		) {
			// Read again: the panel makes one up when the administrator's is empty.
			if (values.admin === '') await reveal();
			else saved = values;
		}
	}

	function toggleArg(name: string, on: boolean) {
		const arg = `-${name}`;
		form.extra_args = on
			? [...form.extra_args, arg].sort()
			: form.extra_args.filter((other) => other !== arg);
	}
</script>

<div class="space-y-6 pb-20">
	<Section icon={Tag} title={t('options.identity')}>
		<div class="grid gap-6 md:grid-cols-3">
			<Field id="name" label={t('options.name')} help={t('options.name_help')}>
				<Input id="name" bind:value={form.name} maxlength={63} disabled={!editable} />
			</Field>
			<Field id="map" label={t('server.map')} help={t('options.map_help')}>
				<Pick
					id="map"
					bind:value={
						() => (custom ? OTHER : form.map),
						(value) => {
							custom = value === OTHER;
							// Back to the one it has, or to choose.
							form.map = !custom ? value : server.map_mod ? server.map : '';
							form.map_mod = custom ? server.map_mod : null;
						}
					}
					disabled={!editable}
					options={[
						...(catalog?.maps ?? []).map((map) => ({ value: map.id, label: map.name })),
						{ value: OTHER, label: t('mods.other_map') }
					]}
				/>
			</Field>
			<Field id="players" label={t('options.max_players')}>
				<Pick
					id="players"
					bind:value={() => String(form.max_players), (value) => (form.max_players = Number(value))}
					options={playerOptions(form.max_players)}
					disabled={!editable}
				/>
			</Field>
		</div>
		{#if custom}
			<div class="mt-6">
				<MapMod bind:map={form.map} bind:mod={form.map_mod} disabled={!editable} />
			</div>
		{/if}
	</Section>
	<Section icon={Settings} title={t('options.resources')}>
		<div class="grid gap-6 md:grid-cols-2">
			<Field id="memory" label={t('options.memory')} help={t('options.memory_help')}>
				<Pick
					id="memory"
					bind:value={() => String(form.memory_mb), (value) => (form.memory_mb = Number(value))}
					options={memoryOptions(form.memory_mb)}
					disabled={!editable}
				/>
			</Field>
			<Field id="cpu" label={t('options.cpu')} help={t('options.cpu_help')}>
				<Pick
					id="cpu"
					bind:value={() => String(form.cpu_limit), (value) => (form.cpu_limit = Number(value))}
					options={cpuOptions(form.cpu_limit, live.game?.cpus ?? 1)}
					disabled={!editable}
				/>
			</Field>
			<Field id="port" label={t('server.port')} help={t('options.port_help')}>
				<Input
					id="port"
					type="number"
					min={1024}
					max={65535}
					bind:value={form.game_port}
					disabled={!editable}
				/>
			</Field>
		</div>
	</Section>
	<div class="grid gap-6 lg:grid-cols-2">
		<Section icon={Power} title={t('options.automatic')}>
			<div class="space-y-3">
				<ToggleRow
					label={t('options.auto_start')}
					help={t('options.auto_start_help')}
					bind:checked={form.auto_start}
					disabled={!editable}
				/>
				<ToggleRow
					label={t('options.auto_restart')}
					help={t('options.auto_restart_help')}
					bind:checked={form.auto_restart}
					disabled={!editable}
				/>
				<ToggleRow
					label={t('options.crossplay')}
					help={t('options.crossplay_help')}
					bind:checked={form.crossplay}
					disabled={!editable}
				/>
				<ToggleRow
					label={t('options.battleye')}
					help={t('options.battleye_help')}
					bind:checked={form.battleye}
					disabled={!editable}
				/>
			</div>
			<div class="mt-6">
				<Field id="language" label={t('options.language')} help={t('options.language_help')}>
					<Pick
						id="language"
						bind:value={
							() => form.language, (value) => (form.language = value as Server['language'])
						}
						options={(['es', 'en'] as const).map((value) => ({
							value,
							label: t(`language.${value}`)
						}))}
						disabled={!editable}
					/>
				</Field>
			</div>
		</Section>
		<div class="space-y-6">
			{#if can('config.edit', server.id)}
				<Section icon={KeyRound} title={t('options.passwords')}>
					{#if passwords}
						<form class="space-y-4" onsubmit={savePasswords}>
							<Field
								id="join"
								label={t('options.join_password')}
								help={t('options.join_password_help')}
							>
								<div class="flex gap-1">
									<Input id="join" bind:value={passwords.join} maxlength={64} autocomplete="off" />
									<CopyButton text={passwords.join} />
								</div>
							</Field>
							<Field
								id="admin"
								label={t('options.admin_password')}
								help={t('options.admin_password_help')}
							>
								<div class="flex gap-1">
									<Input
										id="admin"
										bind:value={passwords.admin}
										minlength={8}
										maxlength={64}
										autocomplete="off"
									/>
									<CopyButton text={passwords.admin} />
								</div>
							</Field>
							<Button
								type="submit"
								disabled={passwords.admin === saved.admin && passwords.join === saved.join}
							>
								{t('common.save')}
							</Button>
						</form>
					{:else}
						<Button variant="outline" onclick={reveal}><Eye />{t('options.show')}</Button>
					{/if}
				</Section>
			{/if}
			<Section title={t('options.start_args')} text={t('options.start_args_help')}>
				<div class="space-y-3">
					{#each START_ARGS as name (name)}
						<ToggleRow
							label={t(`arg.${name}`)}
							checked={form.extra_args.includes(`-${name}`)}
							disabled={!editable}
							onchange={(on) => toggleArg(name, on)}
						/>
					{/each}
				</div>
			</Section>
		</div>
	</div>
	<SaveBar
		{dirty}
		onsave={save}
		ondiscard={() => {
			form = read(server);
			custom = server.map_mod !== null;
		}}
	/>
</div>
