<script lang="ts">
	import { FolderInput, Upload as UploadIcon } from '@lucide/svelte';
	import { api, upload } from '$lib/api/client';
	import type { Server, Upload } from '$lib/api/types';
	import Field from '$lib/components/field.svelte';
	import Pick from '$lib/components/pick.svelte';
	import ToggleRow from '$lib/components/toggle-row.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Progress } from '$lib/components/ui/progress';
	import { bytes, percent } from '$lib/format';
	import { t } from '$lib/i18n';
	import { attempt, MAP_NAMES, mapName } from '$lib/live.svelte';

	let { server, onclose }: { server: Server; onclose: () => void } = $props();

	let input = $state<HTMLInputElement>();
	let name = $state('');
	let sent = $state<number | null>(null);
	let found = $state<Upload | null>(null);
	/** Position in `found.worlds`, or none to bring only the settings. */
	let chosen = $state('');
	let map = $state('');
	let settings = $state(false);
	let cancel = new AbortController();
	let started = false;

	let world = $derived(chosen === '' ? null : (found?.worlds[Number(chosen)] ?? null));
	let target = $derived(world ? (world.map ?? map) : null);
	let has_settings = $derived(!!(found?.user_ini || found?.game_ini));
	let ready = $derived(world ? !!target : settings);

	async function send(file: File) {
		name = file.name;
		sent = 0;
		const okay = await attempt(async () => {
			try {
				const path = `/servers/${server.id}/imports`;
				found = await upload<Upload>(path, file, (value) => (sent = value), cancel.signal);
			} catch (error) {
				if ((error as Error).name !== 'AbortError') throw error;
			}
		});
		sent = null;
		if (!okay || !found) return;
		chosen = found.worlds.length ? '0' : '';
		settings = found.worlds.length === 0;
		// A lone world usually keeps the name of its map.
		map =
			Object.keys(MAP_NAMES).find((id) => name.toLowerCase().startsWith(id.toLowerCase())) ?? '';
	}

	function close() {
		cancel.abort();
		if (found && !started) {
			void api.delete(`/servers/${server.id}/imports/${found.id}`).catch(() => {});
		}
		onclose();
	}

	async function start() {
		const body = { world: world?.path ?? null, map: target, settings: settings && has_settings };
		if (await attempt(() => api.post(`/servers/${server.id}/imports/${found!.id}`, body))) {
			started = true;
			close();
		}
	}

	let options = $derived([
		...(found?.worlds ?? []).map((other, index) => ({
			value: String(index),
			label: other.map ? mapName(other.map) : other.file || name
		})),
		...(has_settings ? [{ value: '', label: t('import.no_world') }] : [])
	]);
</script>

<Dialog.Root open onOpenChange={(open) => !open && close()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{t('import.title')}</Dialog.Title>
			<Dialog.Description>{found ? t('import.safe') : t('import.help')}</Dialog.Description>
		</Dialog.Header>
		{#if found}
			<Field id="world" label={t('import.found')}>
				<Pick id="world" bind:value={chosen} {options} />
				{#if world}
					<p class="text-xs text-muted-foreground">
						{t('import.people', {
							size: bytes(world.size),
							characters: world.characters,
							tribes: world.tribes
						})}
					</p>
				{/if}
			</Field>
			{#if world && !world.map}
				<Field id="map" label={t('import.which_map')} help={t('import.which_map_help')}>
					<Pick
						id="map"
						bind:value={map}
						options={[
							...(map ? [] : [{ value: '', label: t('import.pick_map') }]),
							...(server.map_mod ? [{ value: server.map, label: server.map }] : []),
							...Object.entries(MAP_NAMES).map(([value, label]) => ({ value, label }))
						]}
					/>
				</Field>
			{/if}
			{#if has_settings}
				<ToggleRow
					label={t('import.settings')}
					help={t('import.settings_help')}
					bind:checked={settings}
				/>
			{/if}
			{#if target && target !== server.map}
				<p class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm">
					{t('import.change_map', { map: mapName(target) })}
				</p>
			{/if}
			{#if server.phase !== 'stopped' && server.phase !== 'crashed'}
				<p class="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm">
					{t('backups.restore_running')}
				</p>
			{/if}
			<Dialog.Footer>
				<Button variant="outline" onclick={close}>{t('common.cancel')}</Button>
				<Button onclick={start} disabled={!ready}><FolderInput />{t('import.start')}</Button>
			</Dialog.Footer>
		{:else if sent !== null}
			<div class="space-y-2" role="status">
				<p class="flex justify-between gap-4 text-sm">
					<span class="truncate">
						{sent < 100 ? t('import.uploading', { name }) : t('import.analyzing')}
					</span>
					<span class="tabular-nums">{percent(sent)}</span>
				</p>
				<Progress value={sent} />
			</div>
			<Dialog.Footer>
				<Button variant="outline" onclick={close}>{t('common.cancel')}</Button>
			</Dialog.Footer>
		{:else}
			<p class="text-xs break-words text-muted-foreground">{t('import.where')}</p>
			<input
				bind:this={input}
				type="file"
				accept=".zip,.ark"
				class="hidden"
				aria-label={t('import.choose')}
				onchange={() => {
					const file = input?.files?.[0];
					if (file) void send(file);
				}}
			/>
			<Dialog.Footer>
				<Button variant="outline" onclick={close}>{t('common.cancel')}</Button>
				<Button onclick={() => input?.click()}><UploadIcon />{t('import.choose')}</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
